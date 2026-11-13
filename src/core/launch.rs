use super::*;
impl App {
    pub(super) fn open(&mut self, url: String, message: &str) -> Result<String> {
        self.job("browser".into(), move || {
            platform::open_url(&url)?;
            Ok("Browser destination opened.".into())
        })?;
        Ok(message.into())
    }
    pub fn profile(&self) -> String {
        self.config
            .get("accounts")
            .array()
            .iter()
            .find(|a| a.get("id") == self.config.get("activeAccount"))
            .map(|a| a.get("profile").str())
            .unwrap_or("xylar-main")
            .into()
    }
    /// ClientAppSettings.json of the installed client, or an explicit override.
    pub(super) fn target(&self) -> Result<PathBuf> {
        let explicit = self.config.get("settingsTarget").str();
        if !explicit.is_empty() {
            return Ok(PathBuf::from(explicit));
        }
        if cfg!(target_os = "linux") {
            if !runtime::macoblox::client_installed(&self.dir) {
                return Err("Install Roblox before applying client settings".into());
            }
            return Ok(runtime::macoblox::client_bundle(&self.dir)
                .join("Contents/MacOS/ClientSettings/ClientAppSettings.json"));
        }
        let target = client::Target::current().ok_or("Unsupported platform")?;
        client::installed(&self.dir, target)
            .map(|i| client::settings_file(&i.dir, target))
            .ok_or_else(|| "Install Roblox before applying client settings".into())
    }
    /// Starts the client now; update checks happen in `request_launch`.
    pub(super) fn launch_now(
        &mut self,
        place: Option<u64>,
        server: Option<&str>,
    ) -> Result<String> {
        let label = place
            .map(|n| n.to_string())
            .unwrap_or_else(|| "Home".into());
        if cfg!(target_os = "linux") {
            let profile = self.profile();
            let plan = runtime::MacOBlox::managed(&self.dir).plan(&profile)?;
            self.sessions.launch(&plan, &profile, &label, "macoblox")?;
            if let Some(id) = place {
                self.record_recent(&id.to_string())?;
                return Ok("Roblox is starting. MacOBlox can't open a specific experience, so find it on Roblox's home screen.".into());
            }
            return Ok("Roblox is starting. Sign in inside Roblox if it asks.".into());
        }
        let target = client::Target::current().ok_or("Unsupported platform")?;
        let plan = client::launch_plan(&self.dir, target, place, server)?;
        self.sessions.launch(&plan, "roblox", &label, "roblox")?;
        if let Some(id) = place {
            self.record_recent(&id.to_string())?;
        }
        Ok("Roblox is starting.".into())
    }
    pub(super) fn record_recent(&mut self, id: &str) -> Result<()> {
        let mut n = self.config.clone();
        let mut all = n.get("recent").array().to_vec();
        all.retain(|v| v.str() != id);
        all.insert(0, id.into());
        all.truncate(20);
        n.set("recent", all);
        self.commit(n)
    }
}
