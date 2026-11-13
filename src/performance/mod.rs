pub mod benchmark;
use crate::{
    Result,
    core::storage,
    fastflags,
    json::{self, Value, obj},
};
use std::{
    fs,
    path::{Path, PathBuf},
};

pub fn flags(profile: &str, quality: u64, texture: u64, msaa: u64) -> Result<Value> {
    let v = match profile {
        "Balanced" => obj([]),
        "Performance" => fastflags::performance(3, 1, 0),
        "Custom" => fastflags::performance(quality, texture, msaa),
        _ => return Err("Unknown performance profile".into()),
    };
    fastflags::validate(&v)?;
    Ok(v)
}
fn backup(path: &Path) -> PathBuf {
    path.with_extension("json.xylar-backup")
}
fn valid_target(path: &Path) -> Result<()> {
    if !path.is_absolute()
        || !matches!(
            path.file_name().and_then(|s| s.to_str()),
            Some("ClientAppSettings.json")
        )
    {
        return Err("Choose an absolute ClientAppSettings.json target".into());
    }
    if path
        .symlink_metadata()
        .is_ok_and(|m| m.file_type().is_symlink())
    {
        return Err("Refusing symbolic-link target".into());
    }
    Ok(())
}
/// Preserve the first original snapshot over repeated applies. Existing unknown
/// keys are preserved, but only our allowlisted keys are changed.
pub fn apply(path: &Path, flags: &Value) -> Result<()> {
    valid_target(path)?;
    fastflags::validate(flags)?;
    let old = if path.exists() {
        Some(storage::read_limited(path, 1024 * 1024)?)
    } else {
        None
    };
    let mut merged = match &old {
        Some(s) => json::parse(s)?,
        None => obj([]),
    };
    if merged.object().is_none() {
        return Err("Existing settings must be a JSON object".into());
    }
    let b = backup(path);
    if !b.exists() {
        storage::atomic_write(
            &b,
            obj([
                ("existed", old.is_some().into()),
                ("original", old.clone().unwrap_or_default().into()),
                ("target", path.to_string_lossy().into_owned().into()),
            ])
            .stringify()
            .as_bytes(),
        )?;
    } else {
        validate_backup(&b, path)?;
    }
    // Remove all keys XylarBlox manages before replacing them so Balanced also
    // removes the previous preset, while unrelated user settings survive.
    for f in fastflags::catalog().array() {
        merged.remove(f.get("name").str());
    }
    for (k, v) in flags.object().unwrap() {
        merged.set(k, v.clone());
    }
    storage::atomic_write(path, merged.stringify().as_bytes())
}
fn validate_backup(backup: &Path, target: &Path) -> Result<Value> {
    let v = json::parse(&storage::read_limited(backup, 2 * 1024 * 1024)?)?;
    if v.get("target").str() != target.to_string_lossy()
        || v.get("existed").boolean().is_none()
        || !matches!(v.get("original"), Value::String(_))
    {
        return Err("Backup does not match this target".into());
    }
    if v.get("existed").boolean() == Some(true) {
        json::parse(v.get("original").str())?;
    }
    Ok(v)
}
/// Moves applied client settings and their original-file backup into a newly
/// installed client version, so updates keep the user's configuration.
pub fn carry_over(old: &Path, new: &Path) -> Result<()> {
    valid_target(old)?;
    valid_target(new)?;
    if old.is_file() {
        let text = storage::read_limited(old, 1024 * 1024)?;
        json::parse(&text)?;
        storage::atomic_write(new, text.as_bytes())?;
    }
    let b = backup(old);
    if b.is_file() {
        let mut v = validate_backup(&b, old)?;
        v.set("target", new.to_string_lossy().into_owned());
        storage::atomic_write(&backup(new), v.stringify().as_bytes())?;
    }
    Ok(())
}
pub fn rollback(path: &Path) -> Result<()> {
    valid_target(path)?;
    let b = backup(path);
    let v = validate_backup(&b, path)?;
    if v.get("existed").boolean() == Some(true) {
        storage::atomic_write(path, v.get("original").str().as_bytes())?;
    } else if path.exists() {
        fs::remove_file(path).map_err(|e| e.to_string())?;
    }
    fs::remove_file(b).map_err(|e| e.to_string())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn repeated_apply_preserves_original_and_balanced_removes_preset() {
        let dir = std::env::temp_dir().join(format!("xylar-perf-{}", crate::core::unique()));
        fs::create_dir_all(&dir).unwrap();
        let p = dir.join("ClientAppSettings.json");
        let original = "{\n  \"UserSetting\": true\n}\n";
        fs::write(&p, original).unwrap();
        apply(&p, &fastflags::performance(3, 1, 0)).unwrap();
        apply(&p, &obj([])).unwrap();
        let v = json::parse(&fs::read_to_string(&p).unwrap()).unwrap();
        assert_eq!(v, obj([("UserSetting", true.into())]));
        rollback(&p).unwrap();
        assert_eq!(fs::read_to_string(&p).unwrap(), original);
        fs::remove_file(&p).unwrap();
        apply(&p, &obj([])).unwrap();
        rollback(&p).unwrap();
        assert!(!p.exists());
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn invalid_change_never_writes() {
        let p = std::env::temp_dir().join("RobloxPlayerBeta.exe");
        assert!(apply(&p, &obj([])).is_err());
    }
}
