use super::*;
impl App {
    pub(super) fn handle_utilities(&mut self, action: &str, p: &Value) -> Result<String> {
        match action {
            "diagnostics" => {
                let path = local_path(p)?;
                diagnostics::export(&self.dir, &path)?;
                Ok(format!("System report exported to {}", path.display()))
            }
            "checkUpdates" => {
                let repo = self.config.get("releaseRepo").str().to_owned();
                if !updater::valid_repo(&repo) {
                    return Err(
                        "Set the project's actual GitHub release repository in Settings first"
                            .into(),
                    );
                }
                self.job("update".into(), move || updater::check(&repo))?;
                Ok("Checking published releases…".into())
            }
            "openRelease" => {
                let url = self.update.get("url").str().to_owned();
                if url.is_empty() {
                    return Err("Check for a release first".into());
                }
                self.open(url, "Opening release page…")
            }
            "open" => {
                let url = match p.get("destination").str() {
                    "discover" => "https://www.roblox.com/discover",
                    "catalog" => "https://www.roblox.com/catalog",
                    "avatar" => "https://www.roblox.com/my/avatar",
                    "trades" => "https://www.roblox.com/trades",
                    "login" => "https://www.roblox.com/login",
                    "download" => "https://www.roblox.com/download",
                    "status" => "https://status.roblox.com/",
                    "policy" => fastflags::POLICY_URL,
                    "macoblox" => "https://github.com/narezy/MacOBlox",
                    _ => return Err("Unknown destination".into()),
                };
                self.open(
                    url.into(),
                    "Opening the official destination in your browser…",
                )
            }
            _ => Err(format!("Unknown utilities command: {action}")),
        }
    }
}
