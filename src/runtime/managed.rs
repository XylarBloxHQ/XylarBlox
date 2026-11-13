//! Private deployment of the MacOBlox engine below XylarBlox's data directory.
use super::{
    macoblox, process,
    releases::{self, Release},
};
use crate::{
    Result,
    core::storage,
    json::{self, Value, obj},
    net, platform,
};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};

pub fn root(data: &Path) -> PathBuf {
    data.join("runtimes").join(releases::ID)
}
pub(super) fn receipt(data: &Path) -> PathBuf {
    root(data).join("installed.json")
}
pub fn read_receipt(data: &Path) -> Result<Value> {
    let v = json::parse(&storage::read_limited(&receipt(data), 8192)?)?;
    if v.get("backend").str() != releases::ID
        || !releases::valid_digest(v.get("sha256").str())
        || v.get("version").str().is_empty()
    {
        return Err("Invalid managed-runtime receipt".into());
    }
    Ok(v)
}
struct Stage(PathBuf);
impl Drop for Stage {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
pub fn install(
    data: &Path,
    release: &Release,
    cancel: &AtomicBool,
    progress: impl FnMut(Value),
) -> Result<()> {
    install_with(data, release, cancel, progress, &|a, p, c, progress| {
        net::download::artifact(a, p, c, progress)
    })
}
type Transfer =
    dyn Fn(&releases::Artifact, &Path, &AtomicBool, &mut dyn FnMut(u64, u64)) -> Result<()>;
pub fn install_with(
    data: &Path,
    release: &Release,
    cancel: &AtomicBool,
    mut progress: impl FnMut(Value),
    transfer: &Transfer,
) -> Result<()> {
    if !cfg!(target_os = "linux") {
        return Err("The MacOBlox engine targets Linux only".into());
    }
    let flatpak = platform::find("flatpak")
        .ok_or("Flatpak is required. Install it with the separate dependency action.")?;
    let base = root(data);
    platform::private_dir(&base)?;
    let _lock = storage::lock_directory(&data.join("runtimes"))?;
    let stage = Stage(base.join(format!("staging-{}", crate::core::unique())));
    platform::private_dir(&stage.0)?;
    let payload = stage.0.join(&release.artifact.name);
    progress(obj([
        ("stage", "Downloading".into()),
        ("detail", release.artifact.name.clone().into()),
        ("received", 0u64.into()),
        ("total", release.artifact.bytes.into()),
    ]));
    transfer(&release.artifact, &payload, cancel, &mut |bytes, total| {
        progress(obj([
            ("stage", "Downloading".into()),
            ("received", bytes.into()),
            ("total", total.into()),
        ]))
    })?;
    progress(obj([
        ("stage", "Verifying SHA-256".into()),
        ("detail", release.artifact.sha256.clone().into()),
    ]));
    net::download::verify(&payload, &release.artifact)?;
    if cancel.load(Ordering::Relaxed) {
        return Err("Installation cancelled before activation".into());
    }
    let env = macoblox::environment(data);
    // This remote and all its dependencies belong to our private Flatpak
    // repository. Keep Flathub's published signature policy intact.
    process::run_env(
        &flatpak,
        &[
            "remote-add".into(),
            "--user".into(),
            "--if-not-exists".into(),
            "flathub".into(),
            "https://dl.flathub.org/repo/flathub.flatpakrepo".into(),
        ],
        &env,
        &stage.0.join("remote.log"),
        cancel,
        &mut progress,
    )?;
    process::run_env(
        &flatpak,
        &[
            "install".into(),
            "--user".into(),
            "--noninteractive".into(),
            "--assumeyes".into(),
            payload.to_string_lossy().into_owned(),
        ],
        &env,
        &stage.0.join("flatpak.log"),
        cancel,
        &mut progress,
    )?;
    process::query_env(
        &flatpak,
        &["info", "--user", "--show-location", macoblox::APP_ID],
        &env,
    )?;
    let manifest = obj([
        ("backend", releases::ID.into()),
        ("version", release.version.clone().into()),
        ("directory", "flatpak".into()),
        ("bytes", release.artifact.bytes.into()),
        ("sha256", release.artifact.sha256.clone().into()),
        ("source", release.page.clone().into()),
        ("installedAt", crate::core::now().into()),
    ]);
    // Receipt activation is the final commit; the prior deployment remains in
    // place if download, hash checking, flatpak or this write fails.
    let record = receipt(data);
    if let Ok(previous) = read_receipt(data)
        && previous.get("directory").str().is_empty()
    {
        storage::atomic_write(
            &base.join("legacy-install.json"),
            previous.stringify().as_bytes(),
        )?;
    }
    if record.exists()
        && storage::read_limited(&record, 8192)
            .and_then(|s| json::parse(&s))
            .is_err()
    {
        let original = fs::read(&record).map_err(|e| e.to_string())?;
        storage::atomic_write(
            &record.with_file_name(format!("installed.corrupt-{}.json", crate::core::unique())),
            &original,
        )?;
        storage::atomic_write(&record, manifest.stringify().as_bytes())?;
    } else {
        storage::save_config(&record, &manifest)?;
    }
    Ok(())
}
pub fn remove(data: &Path, cancel: &AtomicBool, progress: impl FnMut(Value)) -> Result<()> {
    let _lock = storage::lock_directory(&data.join("runtimes"))?;
    let path = root(data);
    if path
        .symlink_metadata()
        .map_err(|e| e.to_string())?
        .file_type()
        .is_symlink()
    {
        return Err("Refusing to remove a symlinked runtime directory".into());
    }
    if read_receipt(data)?.get("directory").str() != "flatpak" {
        return Err("This receipt belongs to the previous external installation. Install the private runtime first; the legacy package will not be removed by a private uninstall.".into());
    }
    let flatpak =
        platform::find("flatpak").ok_or("Flatpak is required to uninstall this package")?;
    let log = data
        .join("runtimes")
        .join(format!("uninstall-{}.log", crate::core::unique()));
    process::run_env(
        &flatpak,
        &[
            "uninstall".into(),
            "--user".into(),
            "--noninteractive".into(),
            "--assumeyes".into(),
            macoblox::APP_ID.into(),
        ],
        &macoblox::environment(data),
        &log,
        cancel,
        progress,
    )?;
    fs::remove_dir_all(path).map_err(|e| e.to_string())
}
pub use super::inventory::scan as inventory;
