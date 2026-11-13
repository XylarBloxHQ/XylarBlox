use super::*;
impl App {
    pub(super) fn handle_library(&mut self, action: &str, p: &Value) -> Result<String> {
        match action {
            "catalog" => {
                let keyword = p.get("keyword").str().to_owned();
                let sort = p.get("sort").u64().unwrap_or(0);
                let category = p.get("category").u64().unwrap_or(0);
                let cursor = p.get("cursor").str().to_owned();
                self.job("catalog".into(), move || {
                    roblox::catalog::search(&keyword, sort, category, &cursor)
                })?;
                Ok("Searching the public Roblox catalog…".into())
            }
            "openItem" => {
                let id = roblox::place_id(p.get("id").str())?;
                let section = match p.get("kind").str() {
                    "Asset" => "catalog",
                    "Bundle" => "bundles",
                    _ => return Err("Unknown catalog item type".into()),
                };
                self.open(
                    format!("https://www.roblox.com/{section}/{id}"),
                    "Opening the official Roblox item page…",
                )
            }
            "recommendations" => {
                let universe = roblox::place_id(self.selected_game.get("universeId").str())?;
                self.job("recommendations".into(), move || {
                    roblox::recommendations(universe)
                })?;
                Ok("Fetching related experiences…".into())
            }
            "saveRecommended" => {
                let id = p.get("id").str();
                let game = self
                    .recommendations
                    .array()
                    .iter()
                    .find(|g| g.get("placeId").str() == id)
                    .cloned()
                    .ok_or("Experience is not in related results")?;
                self.complete("game:recommended", game)
            }
            "lookupGame" => {
                let id = roblox::place_id(p.get("place").str())?;
                self.job(format!("game:{id}"), move || roblox::lookup(id))?;
                Ok("Looking up this experience…".into())
            }
            "selectGame" => {
                let id = p.get("id").str();
                self.selected_game = self
                    .config
                    .get("games")
                    .array()
                    .iter()
                    .find(|g| g.get("placeId").str() == id)
                    .cloned()
                    .ok_or("Experience is not saved")?;
                self.servers = Value::Array(vec![]);
                Ok("Experience selected.".into())
            }
            "favorite" => {
                let id = roblox::place_id(p.get("id").str())?.to_string();
                let mut n = self.config.clone();
                let mut all = n.get("favorites").array().to_vec();
                if all.iter().any(|v| v.str() == id) {
                    all.retain(|v| v.str() != id);
                } else {
                    all.push(id.into());
                }
                n.set("favorites", all);
                self.commit(n)?;
                Ok("Local favorites updated.".into())
            }
            "servers" => {
                let id = roblox::place_id(self.selected_game.get("placeId").str())?;
                self.job(format!("servers:{id}"), move || roblox::servers(id))?;
                Ok("Fetching up to 100 available public servers…".into())
            }
            "launch" => {
                let id = roblox::place_id(p.get("place").str())?;
                let server = p.get("server").str();
                if !server.is_empty() {
                    roblox::validate_server_id(server)?;
                }
                self.request_launch(
                    Some(id),
                    if server.is_empty() {
                        None
                    } else {
                        Some(server)
                    },
                )
            }
            "openRuntime" => self.request_launch(None, None),
            "unsaveGame" => {
                let id = roblox::place_id(p.get("id").str())?.to_string();
                let mut n = self.config.clone();
                let games: Vec<_> = n
                    .get("games")
                    .array()
                    .iter()
                    .filter(|g| g.get("placeId").str() != id)
                    .cloned()
                    .collect();
                let favorites: Vec<_> = n
                    .get("favorites")
                    .array()
                    .iter()
                    .filter(|g| g.str() != id)
                    .cloned()
                    .collect();
                n.set("games", games);
                n.set("favorites", favorites);
                self.commit(n)?;
                if self.selected_game.get("placeId").str() == id {
                    self.selected_game = Value::Null;
                }
                Ok("Removed from your library.".into())
            }
            "stop" => {
                let id = p.get("pid").u64().ok_or("Invalid process ID")?;
                self.sessions.stop(id)?;
                Ok("Roblox was stopped.".into())
            }
            _ => Err(format!("Unknown library command: {action}")),
        }
    }
}
