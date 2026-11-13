use super::*;
impl App {
    pub fn snapshot(&self) -> Value {
        obj([
            ("config", self.config.clone()),
            ("themes", themes::catalog().clone()),
            (
                "theme",
                themes::find(self.config.get("theme").str())
                    .cloned()
                    .unwrap_or(Value::Null),
            ),
            ("message", self.message.clone().into()),
            ("error", self.error.into()),
            ("os", platform::os().into()),
            ("version", env!("CARGO_PKG_VERSION").into()),
            (
                "busy",
                Value::Array(self.busy.iter().cloned().map(Value::from).collect()),
            ),
            ("runtime", self.runtime_info.clone()),
            ("engineRelease", self.engine_release.clone()),
            ("clientLatest", self.client_latest.clone()),
            ("clientReady", self.client_ready().into()),
            ("updateAvailable", self.update_available().into()),
            ("runtimeProgress", self.runtime_progress.clone()),
            (
                "runtimeDependencies",
                if cfg!(target_os = "linux") {
                    runtime::dependencies::value()
                } else {
                    Value::Null
                },
            ),
            ("instances", self.sessions.value()),
            ("activeCount", self.sessions.active().into()),
            ("selectedGame", self.selected_game.clone()),
            ("servers", self.servers.clone()),
            ("update", self.update.clone()),
            ("comparison", self.comparison.clone()),
            ("catalog", self.catalog.clone()),
            ("recommendations", self.recommendations.clone()),
            ("diagnostics", diagnostics::report(&self.dir)),
            ("flagCatalog", fastflags::catalog()),
            (
                "target",
                self.target()
                    .ok()
                    .map(|p| p.to_string_lossy().into_owned())
                    .unwrap_or_default()
                    .into(),
            ),
            ("profile", self.profile().into()),
        ])
    }
}
