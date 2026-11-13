use super::*;
impl App {
    pub(super) fn handle_tuning(&mut self, action: &str, p: &Value) -> Result<String> {
        match action {
            "performance" => {
                let mut n = self.config.clone();
                for key in ["profile", "quality", "texture", "msaa"] {
                    n.set(key, p.get(key).clone());
                }
                let flags = performance::flags(
                    n.get("profile").str(),
                    n.get("quality").u64().ok_or("Invalid quality")?,
                    n.get("texture").u64().ok_or("Invalid texture")?,
                    n.get("msaa").u64().ok_or("Invalid MSAA")?,
                )?;
                n.set("flags", flags);
                self.commit(n)?;
                Ok("Profile saved. Select Apply to write it to Roblox.".into())
            }
            "saveFlags" => {
                let flags = json::parse(p.get("text").str())?;
                fastflags::validate(&flags)?;
                let mut n = self.config.clone();
                n.set("flags", flags);
                n.set("profile", "Custom");
                self.commit(n)?;
                Ok("FastFlags validated and saved to XylarBlox. Apply to write client configuration.".into())
            }
            "importFlags" => {
                let path = local_path(p)?;
                let text = storage::read_limited(&path, 1024 * 1024)?;
                let flags = json::parse(&text)?;
                fastflags::validate(&flags)?;
                let mut n = self.config.clone();
                n.set("flags", flags);
                n.set("profile", "Custom");
                self.commit(n)?;
                Ok("FastFlags imported and validated.".into())
            }
            "exportFlags" => {
                let path = local_path(p)?;
                storage::atomic_write(&path, self.config.get("flags").stringify().as_bytes())?;
                Ok(format!("Flags exported to {}", path.display()))
            }
            "applyFlags" => {
                if self.sessions.active() > 0 {
                    return Err("Close Roblox before changing its settings".into());
                }
                let path = self.target()?;
                performance::apply(&path, self.config.get("flags"))?;
                Ok(
                    "Settings applied. The original file was backed up; start Roblox to use them."
                        .into(),
                )
            }
            "rollbackFlags" => {
                if self.sessions.active() > 0 {
                    return Err("Close Roblox before restoring its settings".into());
                }
                let path = self.target()?;
                performance::rollback(&path)?;
                Ok("Original client settings restored.".into())
            }
            "importBenchmark" => {
                let path = local_path(p)?;
                let conditions = p.get("conditions").str().trim();
                let name = p.get("name").str().trim();
                if conditions.len() < 10
                    || conditions.len() > 1024
                    || name.is_empty()
                    || name.len() > 100
                {
                    return Err("Give the capture a name and describe hardware, driver, runtime/client, scene, resolution and test conditions".into());
                }
                let text = storage::read_limited(&path, 16 * 1024 * 1024)?;
                let stats =
                    performance::benchmark::stats(&performance::benchmark::parse_csv(&text)?)?;
                let mut b = stats.value();
                b.set("name", name);
                b.set("conditions", conditions);
                b.set("id", unique().to_string());
                b.set("timestamp", now());
                let mut n = self.config.clone();
                let mut all = n.get("benchmarks").array().to_vec();
                all.push(b);
                n.set("benchmarks", all);
                self.commit(n)?;
                Ok("Benchmark imported from actual frame times.".into())
            }
            "compareBenchmarks" => {
                let all = self.config.get("benchmarks").array();
                let get = |k: &str| {
                    all.iter()
                        .find(|b| b.get("id") == p.get(k))
                        .ok_or("Select two saved benchmarks")
                };
                let a = get("baseline")?;
                let b = get("candidate")?;
                if a.get("id") == b.get("id") {
                    return Err("Choose two different captures".into());
                }
                self.comparison = performance::benchmark::compare(a, b)?;
                Ok("Equivalent-condition comparison calculated.".into())
            }
            _ => Err(format!("Unknown tuning command: {action}")),
        }
    }
}
