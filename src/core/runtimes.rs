//! Roblox client and engine operations: setup, automatic updates and repair.
//! Linux runs the macOS client in the private MacOBlox engine; Windows and
//! macOS run the official client deployed inside XylarBlox.
use super::*;
use runtime::releases;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

/// Version-service check results are reused for this long before a launch
/// asks Roblox again.
const FRESH_SECONDS: u64 = 10 * 60;

fn linux() -> bool {
    cfg!(target_os = "linux")
}
/// Roblox build that this platform runs (MacOBlox runs the macOS player).
fn client_target() -> client::Target {
    client::Target::current().unwrap_or(client::Target::Mac)
}
pub(super) fn status(dir: &Path) -> Value {
    if linux() {
        runtime::managed::inventory(dir)
    } else {
        client::status(dir)
    }
}
impl App {
    fn installed_build(&self) -> String {
        if linux() {
            runtime::macoblox::client_build(&self.dir)
        } else {
            client::Target::current()
                .and_then(|t| client::installed(&self.dir, t))
                .map(|i| i.upload)
                .unwrap_or_default()
        }
    }
    pub(super) fn client_ready(&self) -> bool {
        if linux() {
            runtime::macoblox::location(&self.dir).is_some()
                && runtime::macoblox::client_installed(&self.dir)
        } else {
            !self.installed_build().is_empty()
        }
    }
    pub(super) fn update_available(&self) -> bool {
        let latest = self.client_latest.get("upload").str();
        let installed = self.installed_build();
        !latest.is_empty() && !installed.is_empty() && latest != installed
    }
    fn progress_sender(&self) -> impl FnMut(Value) + Send + 'static {
        let tx = self.tx.clone();
        move |v: Value| {
            let _ = tx.send(Completion {
                key: "runtimeProgress".into(),
                result: Ok(v),
            });
        }
    }
    fn begin_operation(&mut self) -> Result<Arc<AtomicBool>> {
        if self.busy.contains("runtimeAction") {
            return Err("Roblox is already being installed or updated".into());
        }
        let cancel = Arc::new(AtomicBool::new(false));
        self.runtime_cancel = cancel.clone();
        self.runtime_progress = obj([("stage", "Preparing".into())]);
        Ok(cancel)
    }
    /// Checks Roblox's live version, installs it when needed, then optionally
    /// launches. An offline check never blocks an installed client.
    pub(super) fn start_client_update(&mut self, launch: Option<Value>) -> Result<String> {
        if self.sessions.active() > 0 && launch.is_none() {
            return Ok("A Roblox update is available. It installs after you close Roblox.".into());
        }
        let cancel = self.begin_operation()?;
        let dir = self.dir.clone();
        let profile = self.profile();
        let installed = self.installed_build();
        let mut progress = self.progress_sender();
        let starting = launch.is_some();
        self.job("runtimeAction".into(), move || {
            progress(obj([("stage", "Checking for Roblox updates".into())]));
            let mut result = obj([]);
            if let Some(l) = launch {
                result.set("launch", l);
            }
            match client::latest(client_target()) {
                Err(e) if !installed.is_empty() => {
                    result.set(
                        "note",
                        format!(
                            "Couldn't check for Roblox updates ({e}). Using the installed version."
                        ),
                    );
                }
                Err(e) => return Err(e),
                Ok(latest) => {
                    if latest.upload != installed {
                        if linux() {
                            runtime::macoblox_client::install(
                                &dir,
                                &profile,
                                &cancel,
                                &mut progress,
                            )?;
                        } else {
                            client::install(
                                &dir,
                                client_target(),
                                &latest,
                                &cancel,
                                &mut progress,
                            )?;
                        }
                        result.set("updated", latest.version.clone());
                    }
                    result.set("latest", latest.value());
                }
            }
            result.set("inventory", status(&dir));
            Ok(result)
        })?;
        Ok(if starting {
            "Checking for Roblox updates before starting…".into()
        } else {
            "Updating Roblox…".into()
        })
    }
    pub(super) fn finish_runtime_action(&mut self, v: Value) -> Result<String> {
        if *v.get("inventory") != Value::Null {
            self.runtime_info = v.get("inventory").clone();
        }
        if *v.get("latest") != Value::Null {
            self.client_latest = v.get("latest").clone();
        }
        self.runtime_progress = obj([("stage", "Completed".into())]);
        let mut message = match v.get("updated").str() {
            "" => v.get("done").str().to_owned(),
            version => format!("Roblox updated to {version}."),
        };
        if !v.get("note").str().is_empty() {
            message = v.get("note").str().to_owned();
        }
        if let Value::Object(_) = v.get("launch") {
            let l = v.get("launch");
            let place = l.get("place").u64();
            let server = l.get("server").str().to_owned();
            let started =
                self.launch_now(place, (!server.is_empty()).then_some(server.as_str()))?;
            return Ok(if message.is_empty() {
                started
            } else {
                format!("{message} {started}")
            });
        }
        Ok(if message.is_empty() {
            "Done.".into()
        } else {
            message
        })
    }
    /// Entry point for every Play button.
    pub(super) fn request_launch(
        &mut self,
        place: Option<u64>,
        server: Option<&str>,
    ) -> Result<String> {
        if self.busy.contains("runtimeAction") {
            return Err(
                "Roblox is being installed or updated. It starts once that finishes.".into(),
            );
        }
        if !self.client_ready() {
            return Err("Roblox isn't installed yet. Select Install Roblox.".into());
        }
        let fresh = self
            .client_latest
            .get("checkedAt")
            .u64()
            .is_some_and(|t| now().saturating_sub(t) < FRESH_SECONDS);
        if self.config.get("autoUpdate").boolean() == Some(true)
            && self.sessions.active() == 0
            && (!fresh || self.update_available())
        {
            let mut l = obj([]);
            if let Some(p) = place {
                l.set("place", p);
            }
            if let Some(s) = server {
                l.set("server", s);
            }
            return self.start_client_update(Some(l));
        }
        self.launch_now(place, server)
    }
    pub(super) fn runtime_action(&mut self, action: &str, p: &Value) -> Result<String> {
        match action {
            "runtimeRefresh" => {
                if !self.busy.contains("runtimeInventory") {
                    let dir = self.dir.clone();
                    self.job("runtimeInventory".into(), move || Ok(status(&dir)))?;
                }
                if !self.busy.contains("clientCheck") {
                    self.job("clientCheck".into(), || {
                        Ok(client::latest(client_target())?.value())
                    })?;
                }
                if linux() && !self.busy.contains("engineCheck") {
                    self.job("engineCheck".into(), || Ok(releases::latest()?.value()))?;
                }
                Ok("Checking Roblox…".into())
            }
            "runtimeReleasePage" => {
                let release = releases::select(&self.engine_release, std::env::consts::ARCH)?;
                self.open(release.page, "Opening the MacOBlox release page…")
            }
            "runtimeCancel" => {
                self.runtime_cancel.store(true, Ordering::Relaxed);
                Ok("Cancelling… The installed version stays as it was.".into())
            }
            "runtimeClientInstall" => {
                if self.sessions.active() > 0 {
                    return Err("Close Roblox before installing or updating it".into());
                }
                if linux() && runtime::macoblox::location(&self.dir).is_none() {
                    return Err("Install the MacOBlox engine first".into());
                }
                let cancel = self.begin_operation()?;
                let dir = self.dir.clone();
                let profile = self.profile();
                let mut progress = self.progress_sender();
                let repair = p.get("repair").boolean() == Some(true);
                self.job("runtimeAction".into(), move || {
                    let mut result = obj([]);
                    if linux() {
                        runtime::macoblox_client::install(&dir, &profile, &cancel, &mut progress)?;
                        result.set("done", "Roblox is installed and ready.");
                    } else {
                        let target = client_target();
                        progress(obj([("stage", "Checking Roblox's latest version".into())]));
                        let latest = client::latest(target)?;
                        if repair {
                            // Reinstall the same version from scratch.
                            let _ = std::fs::remove_file(client::root(&dir).join("installed.json"));
                        }
                        client::install(&dir, target, &latest, &cancel, &mut progress)?;
                        result.set(
                            "done",
                            format!("Roblox {} is installed and ready.", latest.version),
                        );
                        result.set("latest", latest.value());
                    }
                    result.set("inventory", status(&dir));
                    Ok(result)
                })?;
                Ok("Installing Roblox…".into())
            }
            "runtimeSetup"
            | "runtimeInstall"
            | "runtimeRemove"
            | "runtimeDependencies"
            | "runtimeClientImport"
            | "runtimeLegacyRemove"
            | "runtimeCordialCleanup" => {
                if p.get("confirmed").boolean() != Some(true) {
                    return Err("Review and confirm this operation first".into());
                }
                if self.sessions.active() > 0 {
                    return Err("Close Roblox before changing its installation".into());
                }
                if !linux() && action != "runtimeCordialCleanup" {
                    return Err("This operation is only used on Linux".into());
                }
                let release = if matches!(action, "runtimeSetup" | "runtimeInstall") {
                    let r = releases::select(&self.engine_release, std::env::consts::ARCH)?;
                    if p.get("version").str() != r.version {
                        return Err(
                            "The MacOBlox release changed. Review the current version and confirm again."
                                .into(),
                        );
                    }
                    Some(r)
                } else {
                    None
                };
                let dependencies = if action == "runtimeDependencies" {
                    Some(runtime::dependencies::plan()?)
                } else {
                    None
                };
                let cancel = self.begin_operation()?;
                let dir = self.dir.clone();
                let profile = self.profile();
                let mut progress = self.progress_sender();
                let action = action.to_owned();
                self.job("runtimeAction".into(), move || {
                    let done = match action.as_str() {
                        "runtimeSetup" | "runtimeInstall" => {
                            let r = release.ok_or("Missing release")?;
                            let current = runtime::managed::read_receipt(&dir)
                                .ok()
                                .filter(|_| runtime::macoblox::location(&dir).is_some())
                                .map(|r| r.get("version").str().to_owned());
                            if action == "runtimeInstall"
                                || current.as_deref() != Some(r.version.as_str())
                            {
                                runtime::managed::install(&dir, &r, &cancel, &mut progress)?;
                            }
                            if action == "runtimeSetup"
                                && !runtime::macoblox::client_installed(&dir)
                            {
                                runtime::macoblox_client::install(
                                    &dir,
                                    &profile,
                                    &cancel,
                                    &mut progress,
                                )?;
                            }
                            if action == "runtimeSetup" {
                                "Roblox is installed and ready to play.".to_string()
                            } else {
                                format!("MacOBlox {} is installed.", r.version)
                            }
                        }
                        "runtimeRemove" => {
                            runtime::managed::remove(&dir, &cancel, &mut progress)?;
                            "MacOBlox was removed. Roblox files and sign-ins were kept.".into()
                        }
                        "runtimeDependencies" => {
                            let (program, args) = dependencies.ok_or("Missing command")?;
                            runtime::process::run(
                                &program,
                                &args,
                                &dir.join(format!("dependencies-{}.log", unique())),
                                &cancel,
                                &mut progress,
                            )?;
                            "Flatpak is installed.".into()
                        }
                        "runtimeClientImport" => {
                            runtime::macoblox_client::import(&dir, &cancel, &mut progress)?;
                            "Roblox was copied from your previous MacOBlox installation.".into()
                        }
                        "runtimeLegacyRemove" => {
                            runtime::macoblox_client::remove_legacy(&dir, &cancel, &mut progress)?;
                            "The previous MacOBlox app was removed.".into()
                        }
                        _ => {
                            let bytes = runtime::legacy::remove_cordial(&dir)?;
                            format!("Removed {} MB of old Cordial files.", bytes / 1_000_000)
                        }
                    };
                    Ok(obj([("done", done.into()), ("inventory", status(&dir))]))
                })?;
                Ok("Working…".into())
            }
            _ => Err(format!("Unknown runtime action: {action}")),
        }
    }
}
