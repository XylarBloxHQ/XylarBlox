use super::*;
impl App {
    pub(super) fn handle_settings(&mut self, action: &str, p: &Value) -> Result<String> {
        match action {
            "setup" => {
                let mut n = self.config.clone();
                n.set("setup", true);
                self.commit(n)?;
                Ok("Welcome to XylarBlox.".into())
            }
            "settings" => {
                let mut n = self.config.clone();
                for key in [
                    "settingsTarget",
                    "releaseRepo",
                    "quiet",
                    "animations",
                    "navLabels",
                    "theme",
                    "autoUpdate",
                ] {
                    if let Some(v) = p.object().and_then(|o| o.get(key)) {
                        n.set(key, v.clone());
                    }
                }
                self.commit(n)?;
                Ok("Settings saved.".into())
            }
            "restoreSettings" => {
                if self.sessions.active() > 0 {
                    return Err("Close managed sessions before restoring settings".into());
                }
                let path = self.dir.join("settings.json");
                let b = storage::backup_path(&path);
                let mut n = json::parse(&storage::read_limited(&b, 8 * 1024 * 1024)?)?;
                migrate(&mut n);
                validate(&n)?;
                storage::atomic_write(&path, n.stringify().as_bytes())?;
                self.config = n;
                Ok("Settings restored from the last-good backup.".into())
            }
            _ => Err(format!("Unknown settings command: {action}")),
        }
    }
}
