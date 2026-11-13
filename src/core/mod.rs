mod accounts;
mod launch;
mod library;
mod settings;
pub mod storage;
pub mod themes;
mod tuning;
mod utilities;
mod view;
use crate::{
    Result, accounts as account_api, client, diagnostics, fastflags, instances,
    json::{self, Value, obj},
    performance, platform, roblox, runtime, updater,
};
use std::{
    collections::HashSet,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicU64, Ordering},
        mpsc::{self, Receiver, Sender},
    },
    time::{SystemTime, UNIX_EPOCH},
};

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
pub fn unique() -> u64 {
    static N: AtomicU64 = AtomicU64::new(0);
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos() as u64
        ^ N.fetch_add(1, Ordering::Relaxed)
}
mod config;
pub use config::{defaults, migrate, validate};

struct Completion {
    key: String,
    result: Result<Value>,
}
pub struct App {
    pub dir: PathBuf,
    pub config: Value,
    pub sessions: instances::Manager,
    pub message: String,
    pub error: bool,
    pub selected_game: Value,
    pub servers: Value,
    pub update: Value,
    pub comparison: Value,
    /// Latest MacOBlox engine release (Linux only).
    pub engine_release: Value,
    /// Roblox's current live client deployment for this platform.
    pub client_latest: Value,
    pub runtime_progress: Value,
    runtime_cancel: std::sync::Arc<std::sync::atomic::AtomicBool>,
    pub catalog: Value,
    pub recommendations: Value,
    busy: HashSet<String>,
    tx: Sender<Completion>,
    rx: Receiver<Completion>,
    runtime_info: Value,
}
mod runtimes;

impl App {
    pub fn new(dir: PathBuf) -> Result<Self> {
        platform::private_dir(&dir)?;
        let path = dir.join("settings.json");
        let mut error = false;
        let mut message = "Ready.".to_string();
        let mut migrated = false;
        let config = if path.exists() {
            match storage::read_limited(&path, 8 * 1024 * 1024)
                .and_then(|s| json::parse(&s))
                .and_then(|mut v| {
                    migrated = migrate(&mut v);
                    validate(&v)?;
                    Ok(v)
                }) {
                Ok(v) => v,
                Err(e) => {
                    error = true;
                    message = format!(
                        "Settings could not be loaded: {e}. Original file preserved. Use Restore settings backup in Settings."
                    );
                    defaults()
                }
            }
        } else {
            defaults()
        };
        if migrated {
            // The previous file stays as settings.json.bak.
            storage::save_config(&path, &config)?;
            message = "Settings updated for this version. Cordial is no longer used.".into();
        }
        let (tx, rx) = mpsc::channel();
        let runtime_info = obj([]);
        diagnostics::event(&dir, "info", "startup", "Application started");
        Ok(Self {
            dir,
            config,
            sessions: instances::Manager::default(),
            message,
            error,
            selected_game: Value::Null,
            servers: Value::Array(vec![]),
            update: Value::Null,
            comparison: Value::Null,
            engine_release: Value::Null,
            client_latest: Value::Null,
            runtime_progress: obj([]),
            runtime_cancel: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
            catalog: obj([("items", Value::Array(vec![])), ("next", "".into())]),
            recommendations: Value::Array(vec![]),
            busy: HashSet::new(),
            tx,
            rx,
            runtime_info,
        })
    }
    fn commit(&mut self, next: Value) -> Result<()> {
        validate(&next)?;
        storage::save_config(&self.dir.join("settings.json"), &next)?;
        self.config = next;
        Ok(())
    }
    fn job(
        &mut self,
        key: String,
        work: impl FnOnce() -> Result<Value> + Send + 'static,
    ) -> Result<()> {
        if self.busy.contains(&key) {
            return Err("This request is already running".into());
        }
        if self.busy.len() >= 4 {
            return Err("Four operations are already running. Wait for one to finish.".into());
        }
        self.busy.insert(key.clone());
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(work))
                .unwrap_or_else(|_| Err("Background operation failed unexpectedly".into()));
            let _ = tx.send(Completion { key, result });
        });
        Ok(())
    }
    pub fn tick(&mut self) -> bool {
        let mut changed = self.sessions.poll();
        if let Some(error) = self.sessions.take_failure() {
            self.message = error;
            self.error = true;
            diagnostics::event(&self.dir, "error", "runtimeExit", &self.message);
        }
        while let Ok(c) = self.rx.try_recv() {
            changed = true;
            self.busy.remove(&c.key);
            match c.result.and_then(|v| self.complete(&c.key, v)) {
                Ok(msg) => {
                    self.message = msg;
                    self.error = false;
                }
                Err(e) => {
                    if c.key == "runtimeAction" {
                        self.runtime_progress =
                            obj([("stage", "Failed".into()), ("detail", e.clone().into())]);
                    }
                    self.message = e;
                    self.error = true;
                }
            }
            diagnostics::event(
                &self.dir,
                if self.error { "error" } else { "info" },
                &c.key,
                &self.message,
            );
        }
        changed
    }
    fn complete(&mut self, key: &str, v: Value) -> Result<String> {
        if key == "runtimeProgress" {
            self.runtime_progress = v;
            Ok(self.message.clone())
        } else if key == "runtimeInventory" {
            self.runtime_info = v;
            Ok(self.message.clone())
        } else if key == "engineCheck" {
            self.engine_release = v;
            Ok(self.message.clone())
        } else if key == "clientCheck" {
            self.client_latest = v;
            if self.client_ready()
                && self.update_available()
                && self.config.get("autoUpdate").boolean() == Some(true)
            {
                return self.start_client_update(None);
            }
            Ok(if self.update_available() {
                "A Roblox update is available.".into()
            } else {
                self.message.clone()
            })
        } else if key == "runtimeAction" {
            self.finish_runtime_action(v)
        } else if key.starts_with("game:") {
            let mut next = self.config.clone();
            let mut games = next.get("games").array().to_vec();
            games.retain(|g| g.get("placeId") != v.get("placeId"));
            games.insert(0, v.clone());
            games.truncate(200);
            next.set("games", games);
            self.commit(next)?;
            self.selected_game = v;
            self.servers = Value::Array(vec![]);
            Ok("Experience loaded from Roblox.".into())
        } else if key.starts_with("account:") {
            let mut next = self.config.clone();
            let mut all = next.get("accounts").array().to_vec();
            if all.iter().any(|a| a.get("id") == v.get("id")) {
                return Err("This identity is already saved".into());
            }
            next.set("activeAccount", v.get("id").clone());
            all.push(v);
            next.set("accounts", all);
            self.commit(next)?;
            Ok("Profile added. Sign in inside Roblox to use it.".into())
        } else if let Some(id) = key.strip_prefix("servers:") {
            if self.selected_game.get("placeId").str() == id {
                self.servers = v;
            }
            Ok("Public servers received; latency values are reported by Roblox.".into())
        } else if key == "catalog" {
            self.catalog = v;
            Ok("Catalog page received from Roblox. Prices are snapshots; review the item on Roblox before purchasing.".into())
        } else if key == "recommendations" {
            self.recommendations = v;
            Ok("Related experiences received from Roblox.".into())
        } else if key == "update" {
            self.update = v;
            Ok("Release check completed. Review the release before installing.".into())
        } else {
            Ok(v.str().to_owned())
        }
    }
    pub fn dispatch(&mut self, action: &str, p: Value) {
        let result = if action.starts_with("runtime") {
            self.runtime_action(action, &p)
        } else {
            self.action(action, &p)
        };
        match result {
            Ok(message) => {
                self.message = message;
                self.error = false;
            }
            Err(e) => {
                self.message = e;
                self.error = true;
            }
        }
        diagnostics::event(
            &self.dir,
            if self.error { "error" } else { "info" },
            action,
            &self.message,
        );
    }
    fn action(&mut self, action: &str, p: &Value) -> Result<String> {
        match action {
            "setup" | "settings" | "restoreSettings" => self.handle_settings(action, p),
            "catalog" | "openItem" | "recommendations" | "saveRecommended" | "lookupGame"
            | "selectGame" | "unsaveGame" | "favorite" | "servers" | "launch" | "openRuntime"
            | "stop" => self.handle_library(action, p),
            "addAccount" | "selectAccount" | "removeAccount" => self.handle_accounts(action, p),
            "performance" | "saveFlags" | "importFlags" | "exportFlags" | "applyFlags"
            | "rollbackFlags" | "importBenchmark" | "compareBenchmarks" => {
                self.handle_tuning(action, p)
            }
            "diagnostics" | "checkUpdates" | "openRelease" | "open" => {
                self.handle_utilities(action, p)
            }
            _ => Err(format!("Unknown command: {action}")),
        }
    }
}
fn local_path(p: &Value) -> Result<PathBuf> {
    let raw = p.get("path").str();
    if raw.is_empty() || raw.chars().any(char::is_control) {
        return Err("Enter a valid absolute local file path".into());
    }
    let path = PathBuf::from(raw);
    if !path.is_absolute() {
        return Err("File path must be absolute".into());
    }
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn validates_schema_and_types() {
        assert!(validate(&defaults()).is_ok());
        let mut v = defaults();
        v.set("quiet", "false");
        assert!(validate(&v).is_err());
        // navLabels is optional for files written before it existed.
        let mut v = defaults();
        v.remove("navLabels");
        assert!(validate(&v).is_ok());
        v.set("navLabels", "yes");
        assert!(validate(&v).is_err());
    }
    #[test]
    fn cordial_era_settings_migrate_and_keep_user_data() {
        let dir = std::env::temp_dir().join(format!("xylar-migrate-{}", unique()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut old = defaults();
        old.set("schema", 1u64);
        old.remove("autoUpdate");
        old.set("runtime", "cordial");
        old.set("cordialPath", "/opt/cordial");
        old.set("macobloxPath", "");
        old.set("fps", 120u64);
        old.set(
            "flags",
            obj([
                ("CordialFrameRateLimit", 120u64.into()),
                ("DFIntTextureQualityOverride", 1u64.into()),
            ]),
        );
        old.set("theme", "light");
        std::fs::write(dir.join("settings.json"), old.stringify()).unwrap();
        let app = App::new(dir.clone()).unwrap();
        assert!(!app.error, "{}", app.message);
        assert_eq!(app.config.get("schema").u64(), Some(2));
        assert_eq!(app.config.get("theme").str(), "light");
        assert_eq!(app.config.get("runtime"), &Value::Null);
        assert_eq!(app.config.get("cordialPath"), &Value::Null);
        assert_eq!(
            app.config.get("flags"),
            &obj([("DFIntTextureQualityOverride", 1u64.into())])
        );
        // Reloading the migrated file is stable.
        assert_eq!(App::new(dir.clone()).unwrap().config, app.config);
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn failed_settings_changes_do_not_mutate_state() {
        let dir = std::env::temp_dir().join(format!("xylar-app-{}", unique()));
        let mut app = App::new(dir.clone()).unwrap();
        let initial = app.config.clone();
        app.dispatch("settings", obj([("theme", "invented".into())]));
        assert!(app.error);
        assert_eq!(app.config, initial);
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn persists_and_rolls_back_settings() {
        let dir = std::env::temp_dir().join(format!("xylar-roundtrip-{}", unique()));
        let mut app = App::new(dir.clone()).unwrap();
        app.dispatch("settings", obj([("theme", "light".into())]));
        assert!(!app.error);
        app.dispatch("settings", obj([("theme", "dark".into())]));
        assert!(!app.error);
        app.dispatch("restoreSettings", obj([]));
        assert!(!app.error);
        assert_eq!(app.config.get("theme").str(), "light");
        let again = App::new(dir.clone()).unwrap();
        assert_eq!(again.config.get("theme").str(), "light");
        std::fs::remove_dir_all(dir).unwrap();
    }
}
