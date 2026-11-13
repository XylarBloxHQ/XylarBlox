//! Cleanup for files left by earlier XylarBlox releases that managed a Cordial
//! AppImage. Cordial is no longer supported. Only a directory with our own
//! receipt is removed; Cordial's profiles and sign-ins live outside XylarBlox
//! and are never touched.
use crate::{Result, core::storage, json};
use std::{
    fs,
    path::{Path, PathBuf},
};

fn root(data: &Path) -> PathBuf {
    data.join("runtimes/cordial")
}
fn owned(data: &Path) -> bool {
    storage::read_limited(&root(data).join("installed.json"), 8192)
        .and_then(|s| json::parse(&s))
        .is_ok_and(|r| {
            r.get("backend").str() == "cordial"
                && r.get("sha256").str().len() == 64
                && !r.get("version").str().is_empty()
        })
}
fn size(path: &Path) -> u64 {
    match path.symlink_metadata() {
        Ok(m) if m.is_dir() => fs::read_dir(path)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| size(&e.path()))
            .sum(),
        Ok(m) => m.len(),
        Err(_) => 0,
    }
}
/// Bytes held by an owned leftover Cordial deployment, or 0.
pub fn cordial_bytes(data: &Path) -> u64 {
    if owned(data) { size(&root(data)) } else { 0 }
}
pub fn remove_cordial(data: &Path) -> Result<u64> {
    let _lock = storage::lock_directory(&data.join("runtimes"))?;
    let path = root(data);
    if path
        .symlink_metadata()
        .map_err(|_| "No previous Cordial files were found")?
        .file_type()
        .is_symlink()
        || !owned(data)
    {
        return Err(
            "No XylarBlox-owned Cordial installation receipt was found. Nothing was removed."
                .into(),
        );
    }
    let bytes = size(&path);
    fs::remove_dir_all(&path).map_err(|e| e.to_string())?;
    Ok(bytes)
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::digest;
    #[test]
    fn removes_only_receipt_owned_cordial_files() {
        let dir = std::env::temp_dir().join(format!("xylar-legacy-{}", crate::core::unique()));
        fs::create_dir_all(root(&dir).join("v1")).unwrap();
        fs::write(root(&dir).join("v1/runtime.AppImage"), b"old").unwrap();
        assert_eq!(cordial_bytes(&dir), 0);
        assert!(remove_cordial(&dir).is_err());
        assert!(root(&dir).exists());
        let mut sha = digest::Sha256::default();
        sha.update(b"old");
        fs::write(
            root(&dir).join("installed.json"),
            format!(
                r#"{{"backend":"cordial","version":"v1","sha256":"{}"}}"#,
                sha.finish()
            ),
        )
        .unwrap();
        assert!(cordial_bytes(&dir) > 3);
        assert!(remove_cordial(&dir).unwrap() > 3);
        assert!(!root(&dir).exists());
        fs::remove_dir_all(dir).unwrap();
    }
}
