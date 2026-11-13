use crate::{
    Result,
    json::{Value, obj},
    runtime::LaunchPlan,
};
use std::{
    collections::VecDeque,
    io::Read,
    process::{Child, Stdio},
    sync::{Arc, Mutex},
    thread::{self, JoinHandle},
    time::Instant,
};
pub struct Session {
    pub id: u64,
    pub profile: String,
    pub place: String,
    pub backend: String,
    pub child: Child,
    pub start: Instant,
    pub status: String,
    pub active: bool,
    pub error: String,
    live: Arc<Mutex<Live>>,
    reader: Option<JoinHandle<()>>,
    failed: bool,
}
/// What the runtime reported on stderr: start-up steps from `XYLAR_EVENT`
/// lines, engine log lines from `XYLAR_LOG`, and other text as error detail.
#[derive(Default)]
struct Live {
    output: String,
    label: String,
    step: u64,
    steps: u64,
    attempt: u64,
    log: VecDeque<String>,
    changed: bool,
}
const LOG_LINES: usize = 200;
impl Live {
    fn line(&mut self, line: &str) {
        if let Some(event) = line.strip_prefix("XYLAR_EVENT ") {
            let Ok(event) = crate::json::parse(event) else {
                return;
            };
            if event.get("stage").str() == "launch" {
                self.label = crate::diagnostics::safe_runtime_text(event.get("label").str());
                self.step = event.get("step").u64().unwrap_or(0);
                self.steps = event.get("steps").u64().unwrap_or(0).max(self.step);
                self.attempt = event.get("attempt").u64().unwrap_or(self.attempt);
                self.changed = true;
            }
        } else if let Some(text) = line.strip_prefix("XYLAR_LOG ") {
            let safe = crate::diagnostics::safe_runtime_text(text);
            if !safe.is_empty() {
                if self.log.len() == LOG_LINES {
                    self.log.pop_front();
                }
                self.log.push_back(safe.chars().take(400).collect());
                self.changed = true;
            }
        } else {
            let safe = crate::diagnostics::safe_runtime_text(line);
            if !safe.is_empty() {
                self.output.push_str(&safe);
                self.output.push('\n');
                let extra = self.output.chars().count().saturating_sub(4096);
                if extra > 0 {
                    self.output = self.output.chars().skip(extra).collect();
                }
            }
        }
    }
}
#[derive(Default)]
pub struct Manager {
    sessions: Vec<Session>,
    failure: Option<String>,
}
impl Manager {
    pub fn launch(
        &mut self,
        plan: &LaunchPlan,
        profile: &str,
        place: &str,
        backend: &str,
    ) -> Result<u64> {
        if self
            .sessions
            .iter()
            .any(|s| s.active && s.profile == profile)
        {
            return Err("This profile already has a running process; use another profile".into());
        }
        if self.sessions.iter().filter(|s| s.active).count() >= 8 {
            return Err("Maximum of 8 managed processes reached".into());
        }
        let mut cmd = plan.command();
        cmd.stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped());
        let mut child = cmd
            .spawn()
            .map_err(|e| format!("Could not launch runtime: {e}"))?;
        let id = u64::from(child.id());
        let live = Arc::new(Mutex::new(Live::default()));
        let captured = live.clone();
        let mut stderr = child
            .stderr
            .take()
            .ok_or("Runtime stderr pipe is missing")?;
        let reader = thread::spawn(move || {
            let mut bytes = [0u8; 4096];
            let mut pending = Vec::new();
            while let Ok(n) = stderr.read(&mut bytes) {
                if n == 0 {
                    break;
                }
                pending.extend_from_slice(&bytes[..n]);
                while let Some(end) = pending.iter().position(|&b| b == b'\n') {
                    let line = String::from_utf8_lossy(&pending[..end]).into_owned();
                    pending.drain(..=end);
                    if let Ok(mut live) = captured.lock() {
                        live.line(&line);
                    }
                }
                if pending.len() > 8192 {
                    pending.clear();
                }
            }
            if let Ok(mut live) = captured.lock() {
                live.line(&String::from_utf8_lossy(&pending));
            }
        });
        self.sessions.push(Session {
            id,
            profile: profile.into(),
            place: place.into(),
            backend: backend.into(),
            child,
            start: Instant::now(),
            status: if plan.tracked {
                "Running".into()
            } else {
                "Launcher handoff".into()
            },
            active: true,
            error: String::new(),
            live,
            reader: Some(reader),
            failed: false,
        });
        Ok(id)
    }
    pub fn poll(&mut self) -> bool {
        let mut changed = false;
        for s in &mut self.sessions {
            if let Ok(mut live) = s.live.lock() {
                changed |= std::mem::take(&mut live.changed);
            }
            if s.active {
                match s.child.try_wait() {
                    Ok(Some(status)) => {
                        s.active = false;
                        s.failed = !status.success();
                        s.status = if status.success() {
                            "Exited".into()
                        } else {
                            format!("Exited ({})", status.code().unwrap_or(-1))
                        };
                        changed = true;
                    }
                    Err(e) => {
                        s.status = format!("Monitor error: {e}");
                        changed = true;
                    }
                    Ok(None) => {}
                }
            }
            if !s.active && s.reader.as_ref().is_some_and(|r| r.is_finished()) {
                if let Some(reader) = s.reader.take() {
                    let _ = reader.join();
                }
                if s.failed {
                    let output = s
                        .live
                        .lock()
                        .map(|l| l.output.trim().to_owned())
                        .unwrap_or_default();
                    s.error = if output.is_empty() {
                        "The runtime produced no error detail. Check its engine log in Diagnostics."
                            .into()
                    } else {
                        output
                    };
                    self.failure = Some(format!("{}: {}. {}", s.backend, s.status, s.error));
                }
                changed = true;
            }
        }
        changed
    }
    pub fn take_failure(&mut self) -> Option<String> {
        self.failure.take()
    }
    pub fn stop(&mut self, id: u64) -> Result<()> {
        let s = self
            .sessions
            .iter_mut()
            .find(|s| s.id == id && s.active)
            .ok_or("No owned running process with that ID")?;
        // Child handle prevents arbitrary process termination / stale PID reuse.
        s.child.kill().map_err(|e| e.to_string())?;
        let status = s.child.wait().map_err(|e| e.to_string())?;
        s.active = false;
        s.status = format!("Stopped ({status})");
        Ok(())
    }
    pub fn active(&self) -> usize {
        self.sessions.iter().filter(|s| s.active).count()
    }
    pub fn value(&self) -> Value {
        Value::Array(
            self.sessions
                .iter()
                .rev()
                .take(40)
                .enumerate()
                .map(|(index, s)| {
                    let live = s.live.lock();
                    let live = live.as_deref().ok();
                    obj([
                        ("pid", s.id.into()),
                        ("profile", s.profile.clone().into()),
                        ("place", s.place.clone().into()),
                        ("backend", s.backend.clone().into()),
                        ("status", s.status.clone().into()),
                        ("error", s.error.clone().into()),
                        ("active", s.active.into()),
                        ("elapsed", s.start.elapsed().as_secs().into()),
                        (
                            "label",
                            live.map(|l| l.label.clone()).unwrap_or_default().into(),
                        ),
                        ("step", live.map_or(0, |l| l.step).into()),
                        ("steps", live.map_or(0, |l| l.steps).into()),
                        ("attempt", live.map_or(0, |l| l.attempt).into()),
                        (
                            "log",
                            Value::Array(
                                // Logs only for running and the latest session keep the state small.
                                live.filter(|_| s.active || index == 0)
                                    .map(|l| l.log.iter().map(|x| x.clone().into()).collect())
                                    .unwrap_or_default(),
                            ),
                        ),
                    ])
                })
                .collect(),
        )
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(unix)]
    #[test]
    fn only_stops_owned_children() {
        let plan = LaunchPlan {
            program: "/bin/sleep".into(),
            args: vec!["30".into()],
            env: vec![],
            cwd: None,
            tracked: true,
        };
        let mut m = Manager::default();
        let id = m.launch(&plan, "test", "", "macoblox").unwrap();
        assert!(m.stop(id + 100_000).is_err());
        assert!(m.launch(&plan, "test", "", "macoblox").is_err());
        m.stop(id).unwrap();
        assert_eq!(m.active(), 0);
        assert!(m.stop(id).is_err());
    }
    #[test]
    fn launch_events_and_logs_are_parsed_and_redacted() {
        let mut live = Live::default();
        live.line(r#"XYLAR_EVENT {"stage":"launch","step":2,"steps":5,"label":"Starting Roblox","attempt":2}"#);
        live.line("XYLAR_EVENT not json");
        live.line("XYLAR_LOG [MacOBlox] libMacOBloxShims loaded.");
        live.line("XYLAR_LOG Authentication token is missing");
        live.line("XYLAR_ERROR Darling failed");
        assert_eq!((live.step, live.steps, live.attempt), (2, 5, 2));
        assert_eq!(live.label, "Starting Roblox");
        assert_eq!(live.log, ["[MacOBlox] libMacOBloxShims loaded."]);
        assert_eq!(live.output, "XYLAR_ERROR Darling failed\n");
        for n in 0..LOG_LINES + 5 {
            live.line(&format!("XYLAR_LOG line {n}"));
        }
        assert_eq!(live.log.len(), LOG_LINES);
        assert_eq!(live.log.back().unwrap(), &format!("line {}", LOG_LINES + 4));
    }
    #[cfg(unix)]
    #[test]
    fn failed_launch_surfaces_diagnostics_and_omits_credentials() {
        let plan = LaunchPlan {
            program: "/bin/sh".into(),
            args: vec!["-c".into(), "printf '%s\n' 'cookie=test-secret' '.ROBLOSECURITY=other-secret' 'Unable to open X11 display' >&2; exit 1".into()],
            env: vec![], cwd: None, tracked: true,
        };
        let mut manager = Manager::default();
        manager.launch(&plan, "test", "", "macoblox").unwrap();
        let deadline = Instant::now() + std::time::Duration::from_secs(2);
        let failure = loop {
            manager.poll();
            if let Some(error) = manager.take_failure() {
                break error;
            }
            assert!(
                Instant::now() < deadline,
                "runtime failure was never collected"
            );
            std::thread::sleep(std::time::Duration::from_millis(5));
        };
        assert!(failure.contains("Unable to open X11 display"));
        assert!(failure.contains("Exited (1)"));
        assert!(!failure.contains("secret"));
        assert!(!manager.value().stringify().contains("secret"));
        assert_eq!(manager.active(), 0);
    }
}
