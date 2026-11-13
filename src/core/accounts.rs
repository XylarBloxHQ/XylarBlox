use super::*;
impl App {
    pub(super) fn handle_accounts(&mut self, action: &str, p: &Value) -> Result<String> {
        match action {
            "addAccount" => {
                let name = p.get("username").str().to_owned();
                let key = format!("account:{}", name.to_lowercase());
                self.job(key, move || account_api::lookup(&name))?;
                Ok("Looking up the public Roblox identity…".into())
            }
            "selectAccount" => {
                let id = p.get("id").str();
                if !self
                    .config
                    .get("accounts")
                    .array()
                    .iter()
                    .any(|a| a.get("id").str() == id)
                {
                    return Err("Unknown account".into());
                }
                let mut n = self.config.clone();
                n.set("activeAccount", id);
                self.commit(n)?;
                Ok(if cfg!(target_os = "linux") {
                    "Profile selected. Roblox opens with this profile's own sign-in."
                } else {
                    "Profile selected. Roblox keeps the account you last signed in with."
                }
                .into())
            }
            "removeAccount" => {
                let id = p.get("id").str();
                let mut n = self.config.clone();
                let all: Vec<_> = n
                    .get("accounts")
                    .array()
                    .iter()
                    .filter(|a| a.get("id").str() != id)
                    .cloned()
                    .collect();
                if n.get("activeAccount").str() == id {
                    n.set(
                        "activeAccount",
                        all.first().map(|a| a.get("id").str()).unwrap_or(""),
                    );
                }
                n.set("accounts", all);
                self.commit(n)?;
                Ok("Profile removed from XylarBlox.".into())
            }
            _ => Err(format!("Unknown accounts command: {action}")),
        }
    }
}
