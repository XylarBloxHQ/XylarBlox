use super::*;
pub const SCHEMA: u64 = 2;
pub fn defaults() -> Value {
    obj([
        ("schema", SCHEMA.into()),
        ("setup", false.into()),
        ("autoUpdate", true.into()),
        ("settingsTarget", "".into()),
        ("releaseRepo", "".into()),
        ("quiet", true.into()),
        ("animations", true.into()),
        ("navLabels", false.into()),
        ("theme", "dark".into()),
        ("profile", "Balanced".into()),
        ("quality", 7u64.into()),
        ("texture", 2u64.into()),
        ("msaa", 2u64.into()),
        ("flags", obj([])),
        ("accounts", Value::Array(vec![])),
        ("activeAccount", "".into()),
        ("games", Value::Array(vec![])),
        ("favorites", Value::Array(vec![])),
        ("recent", Value::Array(vec![])),
        ("benchmarks", Value::Array(vec![])),
    ])
}
/// Upgrades schema 1 (selectable Cordial/MacOBlox runtimes) to schema 2, where
/// each platform has exactly one Roblox client. Returns true when changed.
pub fn migrate(v: &mut Value) -> bool {
    if v.object().is_none() || v.get("schema").u64() != Some(1) {
        return false;
    }
    for key in ["runtime", "cordialPath", "macobloxPath", "fps"] {
        v.remove(key);
    }
    let mut flags = v.get("flags").clone();
    if flags.object().is_some() {
        flags.remove("CordialFrameRateLimit");
        v.set("flags", flags);
    }
    v.set("autoUpdate", true);
    v.set("schema", SCHEMA);
    true
}
pub fn validate(v: &Value) -> Result<()> {
    if v.object().is_none() || v.get("schema").u64() != Some(SCHEMA) {
        return Err("Unsupported settings schema".into());
    }
    if !["Balanced", "Performance", "Custom"].contains(&v.get("profile").str()) {
        return Err("Unknown performance profile".into());
    }
    if super::themes::find(v.get("theme").str()).is_none() {
        return Err("Unknown theme".into());
    }
    for (key, min, max) in [("quality", 1, 21), ("texture", 0, 3), ("msaa", 0, 8)] {
        let n = v
            .get(key)
            .u64()
            .ok_or_else(|| format!("{key} must be an integer"))?;
        if n < min || n > max {
            return Err(format!("{key} is outside {min}–{max}"));
        }
        if key == "msaa" && ![0, 1, 2, 4, 8].contains(&n) {
            return Err("Unsupported MSAA sample count".into());
        }
    }
    for k in ["setup", "quiet", "animations", "autoUpdate"] {
        if v.get(k).boolean().is_none() {
            return Err(format!("{k} must be boolean"));
        }
    }
    // Added after schema 2 shipped: optional, icon-only sidebar when absent.
    if *v.get("navLabels") != Value::Null && v.get("navLabels").boolean().is_none() {
        return Err("navLabels must be boolean".into());
    }
    for k in ["settingsTarget", "releaseRepo", "activeAccount"] {
        let x = v.get(k);
        if !matches!(x, Value::String(_))
            || x.str().len() > 4096
            || x.str().chars().any(char::is_control)
        {
            return Err(format!("Invalid {k}"));
        }
    }
    let target = v.get("settingsTarget").str();
    if !target.is_empty() && !Path::new(target).is_absolute() {
        return Err("The client settings file must be an absolute path".into());
    }
    if !v.get("releaseRepo").str().is_empty() && !updater::valid_repo(v.get("releaseRepo").str()) {
        return Err("Release repository must be owner/name".into());
    }
    fastflags::validate(v.get("flags"))?;
    for (key, max) in [
        ("accounts", 32),
        ("games", 200),
        ("favorites", 200),
        ("recent", 20),
        ("benchmarks", 100),
    ] {
        if !matches!(v.get(key), Value::Array(_)) || v.get(key).array().len() > max {
            return Err(format!("Invalid {key} collection"));
        }
    }
    let mut ids = HashSet::new();
    for a in v.get("accounts").array() {
        let id = a.get("id").str();
        if id.parse::<u64>().ok().filter(|n| *n > 0).is_none()
            || !runtime::valid_profile(a.get("profile").str())
            || a.get("username").str().is_empty()
            || !ids.insert(id)
        {
            return Err("Invalid or duplicate saved account".into());
        }
    }
    if !v.get("activeAccount").str().is_empty() && !ids.contains(v.get("activeAccount").str()) {
        return Err("Selected account is not saved".into());
    }
    for g in v.get("games").array() {
        roblox::place_id(g.get("placeId").str())?;
        if g.get("name").str().len() > 512 {
            return Err("Game title is too long".into());
        }
    }
    for g in v
        .get("favorites")
        .array()
        .iter()
        .chain(v.get("recent").array().iter())
    {
        roblox::place_id(g.str())?;
    }
    Ok(())
}
