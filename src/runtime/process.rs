use crate::{
    Result,
    json::{Value, obj},
};
use std::{
    fs::{self, OpenOptions},
    io::{Read, Seek, SeekFrom},
    path::Path,
    process::{Command, Stdio},
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::{Duration, Instant},
};
pub fn run(
    program: &Path,
    args: &[String],
    log: &Path,
    cancel: &AtomicBool,
    progress: impl FnMut(Value),
) -> Result<()> {
    run_env(program, args, &[], log, cancel, progress)
}
pub fn run_env(
    program: &Path,
    args: &[String],
    env: &[(String, String)],
    log: &Path,
    cancel: &AtomicBool,
    mut progress: impl FnMut(Value),
) -> Result<()> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let file = options.open(log).map_err(|e| e.to_string())?;
    let mut child = Command::new(program)
        .args(args)
        .envs(env.iter().cloned())
        .stdin(Stdio::null())
        .stdout(Stdio::from(file.try_clone().map_err(|e| e.to_string())?))
        .stderr(Stdio::from(file))
        .spawn()
        .map_err(|e| format!("Could not start {}: {e}", program.display()))?;
    let start = Instant::now();
    loop {
        if cancel.load(Ordering::Relaxed) || start.elapsed() > Duration::from_secs(1800) {
            let _ = child.kill();
            let _ = child.wait();
            return Err("Package operation cancelled or timed out. Recheck installation status before retrying.".into());
        }
        let output = tail(log);
        let event = output.lines().rev().find_map(|line| {
            line.strip_prefix("XYLAR_EVENT ")
                .and_then(|s| crate::json::parse(s).ok())
        });
        progress(event.unwrap_or_else(|| {
            obj([
                ("stage", "Installing package".into()),
                ("detail", output.clone().into()),
            ])
        }));
        if fs::metadata(log).is_ok_and(|m| m.len() > 8 * 1024 * 1024) {
            let _ = child.kill();
            let _ = child.wait();
            return Err("Package operation produced more than 8 MiB of output".into());
        }
        match child.try_wait() {
            Ok(Some(s)) => {
                return if s.success() {
                    Ok(())
                } else {
                    Err(format!(
                        "Package manager exited with code {}. {}",
                        s.code().unwrap_or(-1),
                        tail(log)
                    ))
                };
            }
            Ok(None) => thread::sleep(Duration::from_millis(300)),
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(e.to_string());
            }
        }
    }
}
pub fn tail(path: &Path) -> String {
    let read = || -> std::io::Result<String> {
        let mut f = fs::File::open(path)?;
        let size = f.metadata()?.len();
        f.seek(SeekFrom::Start(size.saturating_sub(4096)))?;
        let mut b = vec![];
        f.take(4096).read_to_end(&mut b)?;
        Ok(String::from_utf8_lossy(&b)
            .chars()
            .filter(|c| !c.is_control() || *c == '\n' || *c == '\t')
            .collect())
    };
    read().unwrap_or_default()
}
pub fn query(program: &Path, args: &[&str]) -> Result<String> {
    query_env(program, args, &[])
}
pub fn query_env(program: &Path, args: &[&str], env: &[(String, String)]) -> Result<String> {
    let mut child = Command::new(program)
        .args(args)
        .envs(env.iter().cloned())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    let start = Instant::now();
    loop {
        if child.try_wait().map_err(|e| e.to_string())?.is_some() {
            break;
        }
        if start.elapsed() > Duration::from_secs(5) {
            let _ = child.kill();
            let _ = child.wait();
            return Err("Installation query timed out".into());
        }
        thread::sleep(Duration::from_millis(30));
    }
    let output = child.wait_with_output().map_err(|e| e.to_string())?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_owned());
    }
    String::from_utf8(output.stdout)
        .map(|s| s.trim().to_owned())
        .map_err(|e| e.to_string())
}
