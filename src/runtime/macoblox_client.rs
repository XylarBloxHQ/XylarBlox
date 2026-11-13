//! Private client operations. Never run the upstream GTK application.
use super::{macoblox as mac, process};
use crate::{Result, core::storage, json::Value, platform};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};

pub fn install(
    data: &Path,
    profile: &str,
    cancel: &AtomicBool,
    progress: impl FnMut(Value),
) -> Result<()> {
    if mac::location(data).is_none() {
        return Err("Install the MacOBlox engine first".into());
    }
    let _lock = storage::lock_directory(&data.join("runtimes"))?;
    let stage = Stage(mac::user_data(data).join(format!("transfer-{}", crate::core::unique())));
    let plan = mac::bridge_plan(data, profile, "install", &stage.0)?;
    let log = mac::user_data(data).join(format!("client-install-{}.log", crate::core::unique()));
    process::run_env(&plan.program, &plan.args, &plan.env, &log, cancel, progress)?;
    if !mac::client_installed(data) {
        return Err(
            "The private engine exited successfully, but a complete Roblox client was not detected"
                .into(),
        );
    }
    Ok(())
}
struct Stage(PathBuf);
impl Drop for Stage {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
pub fn legacy_bundle() -> PathBuf {
    platform::home().join(".var/app/xyz.narez.MacOBlox/data/macoblox/RobloxPlayer.app")
}
pub fn remove_legacy(data: &Path, cancel: &AtomicBool, progress: impl FnMut(Value)) -> Result<()> {
    if mac::location(data).is_none() {
        return Err("Activate the private runtime before removing the previous app".into());
    }
    let _lock = storage::lock_directory(&data.join("runtimes"))?;
    let path = mac::base(data).join("legacy-install.json");
    let r = crate::json::parse(&storage::read_limited(&path, 8192)?)?;
    if r.get("backend").str() != "macoblox"
        || !r.get("directory").str().is_empty()
        || !super::releases::valid_digest(r.get("sha256").str())
    {
        return Err(
            "No owned previous installation receipt. External apps will not be removed.".into(),
        );
    }
    let flatpak = platform::find("flatpak").ok_or("Flatpak is missing")?;
    let env = vec![(
        "FLATPAK_USER_DIR".into(),
        platform::home()
            .join(".local/share/flatpak")
            .to_string_lossy()
            .into_owned(),
    )];
    let version = process::query_env(
        &flatpak,
        &["info", "--user", "--show-version", mac::APP_ID],
        &env,
    )?;
    if version.trim_start_matches('v') != r.get("version").str().trim_start_matches('v') {
        return Err("The previous MacOBlox package changed outside XylarBlox; remove it manually if desired.".into());
    }
    platform::private_dir(&mac::user_data(data))?;
    process::run_env(
        &flatpak,
        &[
            "uninstall".into(),
            "--user".into(),
            "--noninteractive".into(),
            "--assumeyes".into(),
            mac::APP_ID.into(),
        ],
        &env,
        &mac::user_data(data).join(format!("legacy-remove-{}.log", crate::core::unique())),
        cancel,
        progress,
    )?;
    fs::remove_file(path).map_err(|e| e.to_string())
}
pub fn import(data: &Path, cancel: &AtomicBool, mut progress: impl FnMut(Value)) -> Result<()> {
    if mac::location(data).is_none() {
        return Err("Install the MacOBlox engine first".into());
    }
    let _lock = storage::lock_directory(&data.join("runtimes"))?;
    let source = legacy_bundle();
    if !platform::executable(&source.join("Contents/MacOS/RobloxPlayer"))
        || !source.join("Contents/Info.plist").is_file()
    {
        return Err("No complete previous MacOBlox client was found".into());
    }
    let target = mac::client_bundle(data);
    if target.exists() {
        return Err("A private client already exists. Use Update Roblox to replace it with an official download.".into());
    }
    let stage = Stage(mac::user_data(data).join(format!("import-{}", crate::core::unique())));
    platform::private_dir(&stage.0)?;
    let mut copied = 0u64;
    let mut last_progress = std::time::Instant::now() - std::time::Duration::from_secs(1);
    copy_tree(
        &source,
        &stage.0.join("RobloxPlayer.app"),
        &source,
        cancel,
        &mut copied,
        &mut |n| {
            if last_progress.elapsed() < std::time::Duration::from_millis(250) {
                return;
            }
            last_progress = std::time::Instant::now();
            progress(crate::json::obj([
                ("stage", "Importing previous Roblox client".into()),
                ("received", n.into()),
                ("total", 0u64.into()),
            ]));
        },
    )?;
    if cancel.load(Ordering::Relaxed) {
        return Err("Client import cancelled".into());
    }
    fs::create_dir_all(target.parent().ok_or("Invalid private client path")?)
        .map_err(|e| e.to_string())?;
    fs::rename(stage.0.join("RobloxPlayer.app"), target).map_err(|e| e.to_string())?;
    Ok(())
}
fn copy_tree(
    source: &Path,
    target: &Path,
    root: &Path,
    cancel: &AtomicBool,
    copied: &mut u64,
    progress: &mut impl FnMut(u64),
) -> Result<()> {
    if cancel.load(Ordering::Relaxed) {
        return Err("Client import cancelled".into());
    }
    let metadata = source.symlink_metadata().map_err(|e| e.to_string())?;
    if metadata.is_symlink() {
        let link = fs::read_link(source).map_err(|e| e.to_string())?;
        let resolved = source.canonicalize().map_err(|e| e.to_string())?;
        if link.is_absolute() || !resolved.starts_with(root) {
            return Err("Cannot import a client symlink outside the app bundle".into());
        }
        #[cfg(unix)]
        std::os::unix::fs::symlink(link, target).map_err(|e| e.to_string())?;
        #[cfg(not(unix))]
        return Err("MacOBlox client imports are supported only on Linux".into());
    } else if metadata.is_dir() {
        fs::create_dir(target).map_err(|e| e.to_string())?;
        for entry in fs::read_dir(source).map_err(|e| e.to_string())? {
            let entry = entry.map_err(|e| e.to_string())?;
            copy_tree(
                &entry.path(),
                &target.join(entry.file_name()),
                root,
                cancel,
                copied,
                progress,
            )?;
        }
    } else if metadata.is_file() {
        *copied += metadata.len();
        if *copied > 2 * 1024 * 1024 * 1024 {
            return Err("Client import exceeds 2 GiB".into());
        }
        fs::copy(source, target).map_err(|e| e.to_string())?;
        fs::set_permissions(target, metadata.permissions()).map_err(|e| e.to_string())?;
        progress(*copied);
    } else {
        return Err("Unsupported file in the previous client bundle".into());
    }
    Ok(())
}
#[cfg(all(test, unix))]
mod tests {
    use super::*;
    #[test]
    fn import_rejects_external_links_and_cancellation() {
        let dir = std::env::temp_dir().join(format!("xylar-import-{}", crate::core::unique()));
        fs::create_dir_all(dir.join("source")).unwrap();
        fs::write(dir.join("source/player"), b"fixture").unwrap();
        fs::create_dir(dir.join("dest")).unwrap();
        std::os::unix::fs::symlink("/etc/passwd", dir.join("source/outside")).unwrap();
        let mut n = 0;
        assert!(
            copy_tree(
                &dir.join("source/outside"),
                &dir.join("dest/outside"),
                &dir.join("source"),
                &AtomicBool::new(false),
                &mut n,
                &mut |_| {}
            )
            .is_err()
        );
        assert!(!dir.join("dest/outside").exists());
        assert!(
            copy_tree(
                &dir.join("source/player"),
                &dir.join("dest/player"),
                &dir.join("source"),
                &AtomicBool::new(true),
                &mut n,
                &mut |_| {}
            )
            .is_err()
        );
        fs::remove_file(dir.join("source/outside")).unwrap();
        copy_tree(
            &dir.join("source"),
            &dir.join("dest/copy"),
            &dir.join("source"),
            &AtomicBool::new(false),
            &mut n,
            &mut |_| {},
        )
        .unwrap();
        assert_eq!(fs::read(dir.join("dest/copy/player")).unwrap(), b"fixture");
        fs::remove_dir_all(dir).unwrap();
    }
}
