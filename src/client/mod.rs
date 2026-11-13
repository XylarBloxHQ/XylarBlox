//! The official Roblox player, deployed and kept up to date inside XylarBlox's
//! data directory on Windows and macOS. Linux uses the same macOS build through
//! the private MacOBlox engine (see `runtime`).
//!
//! Contract: Roblox's version service names the current deployment; Windows
//! packages are listed with MD5 checksums in `rbxPkgManifest.txt`; macOS ships
//! one archive. TLS, sizes, checksums, archive paths and the operating system's
//! publisher signature are all checked before a version becomes active.
pub mod archive;
pub mod manifest;
pub mod verify;

use crate::{
    Result,
    core::storage,
    json::{self, Value, obj},
    net, platform,
    runtime::LaunchPlan,
};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Windows,
    Mac,
}
impl Target {
    pub fn current() -> Option<Self> {
        if cfg!(windows) {
            Some(Self::Windows)
        } else if cfg!(target_os = "macos") {
            Some(Self::Mac)
        } else {
            None
        }
    }
    fn binary(self) -> &'static str {
        match self {
            Self::Windows => "WindowsPlayer",
            Self::Mac => "MacPlayer",
        }
    }
    pub fn id(self) -> &'static str {
        match self {
            Self::Windows => "windows",
            Self::Mac => "macos",
        }
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Version {
    pub version: String,
    pub upload: String,
}
impl Version {
    pub fn value(&self) -> Value {
        obj([
            ("version", self.version.clone().into()),
            ("upload", self.upload.clone().into()),
            ("checkedAt", crate::core::now().into()),
        ])
    }
}
pub fn valid_upload(s: &str) -> bool {
    s.strip_prefix("version-")
        .is_some_and(|h| (8..=64).contains(&h.len()) && h.bytes().all(|b| b.is_ascii_hexdigit()))
}
fn valid_version(s: &str) -> bool {
    !s.is_empty() && s.len() <= 40 && s.bytes().all(|b| b.is_ascii_digit() || b == b'.')
}
pub fn parse_version(v: &Value) -> Result<Version> {
    let version = v.get("version").str();
    let upload = v.get("clientVersionUpload").str();
    if !valid_version(version) || !valid_upload(upload) {
        return Err("Roblox's version service returned an unexpected response".into());
    }
    Ok(Version {
        version: version.into(),
        upload: upload.into(),
    })
}
/// Current live deployment. `Target::Mac` is also what MacOBlox runs on Linux.
pub fn latest(target: Target) -> Result<Version> {
    parse_version(&net::json_request(
        &format!(
            "https://clientsettingscdn.roblox.com/v2/client-version/{}",
            target.binary()
        ),
        None,
    )?)
}

pub fn root(data: &Path) -> PathBuf {
    data.join("roblox")
}
fn receipt(data: &Path) -> PathBuf {
    root(data).join("installed.json")
}
#[derive(Clone, Debug)]
pub struct Installed {
    pub version: String,
    pub upload: String,
    pub dir: PathBuf,
}
pub fn executable(dir: &Path, target: Target) -> PathBuf {
    match target {
        Target::Windows => dir.join("RobloxPlayerBeta.exe"),
        Target::Mac => dir.join("RobloxPlayer.app/Contents/MacOS/RobloxPlayer"),
    }
}
pub fn settings_file(dir: &Path, target: Target) -> PathBuf {
    match target {
        Target::Windows => dir.join("ClientSettings/ClientAppSettings.json"),
        Target::Mac => {
            dir.join("RobloxPlayer.app/Contents/MacOS/ClientSettings/ClientAppSettings.json")
        }
    }
}
pub fn installed(data: &Path, target: Target) -> Option<Installed> {
    let r = json::parse(&storage::read_limited(&receipt(data), 8192).ok()?).ok()?;
    let upload = r.get("upload").str();
    if r.get("target").str() != target.id()
        || !valid_upload(upload)
        || !valid_version(r.get("version").str())
    {
        return None;
    }
    let dir = root(data).join("versions").join(upload);
    executable(&dir, target).is_file().then(|| Installed {
        version: r.get("version").str().into(),
        upload: upload.into(),
        dir,
    })
}
pub fn status(data: &Path) -> Value {
    let Some(target) = Target::current() else {
        return Value::Null;
    };
    let i = installed(data, target);
    obj([
        ("target", target.id().into()),
        ("clientInstalled", i.is_some().into()),
        (
            "clientVersion",
            i.as_ref()
                .map(|i| i.version.clone())
                .unwrap_or_default()
                .into(),
        ),
        (
            "clientBuild",
            i.as_ref()
                .map(|i| i.upload.clone())
                .unwrap_or_default()
                .into(),
        ),
        (
            "clientDirectory",
            i.map(|i| i.dir.to_string_lossy().into_owned())
                .unwrap_or_default()
                .into(),
        ),
    ])
}

/// Deep link documented by Roblox for joining an experience or a server.
pub fn deep_link(place: u64, server: Option<&str>) -> Result<String> {
    if place == 0 {
        return Err("Invalid place ID".into());
    }
    let mut s = format!("roblox://experiences/start?placeId={place}");
    if let Some(id) = server {
        crate::roblox::validate_server_id(id)?;
        s.push_str(&format!("&gameInstanceId={id}"));
    }
    Ok(s)
}
pub fn launch_plan(
    data: &Path,
    target: Target,
    place: Option<u64>,
    server: Option<&str>,
) -> Result<LaunchPlan> {
    let i = installed(data, target).ok_or("Roblox isn't installed yet. Select Install Roblox.")?;
    let link = place.map(|id| deep_link(id, server)).transpose()?;
    Ok(match target {
        Target::Windows => {
            let mut args = vec!["--app".into()];
            if let Some(link) = link {
                args.extend(["--deeplink".into(), link]);
            }
            LaunchPlan {
                program: executable(&i.dir, target),
                args,
                env: vec![],
                cwd: Some(i.dir),
                tracked: true,
            }
        }
        Target::Mac => {
            let mut args = vec![
                "-a".into(),
                i.dir
                    .join("RobloxPlayer.app")
                    .to_string_lossy()
                    .into_owned(),
            ];
            args.extend(link);
            LaunchPlan {
                program: PathBuf::from("/usr/bin/open"),
                args,
                env: vec![],
                cwd: None,
                tracked: false,
            }
        }
    })
}

struct Stage(PathBuf);
impl Drop for Stage {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
pub type Fetch<'a> =
    dyn Fn(&str, &Path, Option<u64>, u64, &AtomicBool, &mut dyn FnMut(u64, u64)) -> Result<()> + 'a;
pub struct Sources<'a> {
    pub manifest: &'a dyn Fn(&str) -> Result<String>,
    pub fetch: &'a Fetch<'a>,
    pub verify: &'a dyn Fn(Target, &Path) -> Result<()>,
}
fn system_verify(target: Target, dir: &Path) -> Result<()> {
    match target {
        #[cfg(windows)]
        Target::Windows => verify::windows_player(&executable(dir, target)),
        #[cfg(target_os = "macos")]
        Target::Mac => verify::mac_bundle(&dir.join("RobloxPlayer.app")),
        #[allow(unreachable_patterns)]
        _ => {
            let _ = dir;
            Err("This platform's signature verifier is unavailable".into())
        }
    }
}
/// Installs or updates to `version`. Returns false when it was already active.
pub fn install(
    data: &Path,
    target: Target,
    version: &Version,
    cancel: &AtomicBool,
    progress: impl FnMut(Value),
) -> Result<bool> {
    install_with(
        data,
        target,
        version,
        cancel,
        progress,
        &Sources {
            manifest: &|upload| {
                net::text_request(
                    &format!("https://setup.rbxcdn.com/{upload}-rbxPkgManifest.txt"),
                    64 * 1024,
                )
            },
            fetch: &|url, path, expected, limit, cancel, progress| {
                net::download::file(url, path, expected, limit, cancel, progress)
            },
            verify: &system_verify,
        },
    )
}
pub fn install_with(
    data: &Path,
    target: Target,
    version: &Version,
    cancel: &AtomicBool,
    mut progress: impl FnMut(Value),
    src: &Sources,
) -> Result<bool> {
    if !valid_upload(&version.upload) || !valid_version(&version.version) {
        return Err("Invalid Roblox version".into());
    }
    let base = root(data);
    platform::private_dir(&base)?;
    let _lock = storage::lock_directory(&base)?;
    let previous = installed(data, target);
    if previous
        .as_ref()
        .is_some_and(|p| p.upload == version.upload)
    {
        return Ok(false);
    }
    let stage = Stage(base.join(format!("staging-{}", crate::core::unique())));
    let app = stage.0.join("app");
    platform::private_dir(&app)?;
    match target {
        Target::Windows => windows_packages(version, &stage.0, &app, cancel, &mut progress, src)?,
        Target::Mac => {
            let zip = stage.0.join("RobloxPlayer.zip");
            let url = format!(
                "https://setup.rbxcdn.com/mac/{}-RobloxPlayer.zip",
                version.upload
            );
            (src.fetch)(
                &url,
                &zip,
                None,
                2 * manifest::LIMIT,
                cancel,
                &mut |r, t| {
                    progress(obj([
                        ("stage", "Downloading".into()),
                        ("detail", format!("Roblox {}", version.version).into()),
                        ("received", r.into()),
                        ("total", t.into()),
                    ]))
                },
            )?;
            progress(obj([("stage", "Unpacking Roblox".into())]));
            archive::extract(&zip, &app, Some("RobloxPlayer.app"), cancel, |_| {})?;
            let _ = fs::remove_file(zip);
        }
    }
    if cancel.load(Ordering::Relaxed) {
        return Err("Update cancelled; the installed Roblox version was kept".into());
    }
    if !executable(&app, target).is_file() {
        return Err("The Roblox download did not contain the player executable".into());
    }
    #[cfg(unix)]
    if target == Target::Mac {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(executable(&app, target), fs::Permissions::from_mode(0o755))
            .map_err(|e| e.to_string())?;
    }
    progress(obj([
        ("stage", "Checking Roblox's signature".into()),
        (
            "detail",
            "Verifying the publisher with the operating system".into(),
        ),
    ]));
    (src.verify)(target, &app)?;
    let versions = base.join("versions");
    platform::private_dir(&versions)?;
    let dest = versions.join(&version.upload);
    if dest.exists() {
        // An inactive leftover from an interrupted earlier attempt.
        fs::remove_dir_all(&dest).map_err(|e| e.to_string())?;
    }
    fs::rename(&app, &dest).map_err(|e| format!("Could not activate Roblox: {e}"))?;
    // The backup records its final path, so settings move after the rename.
    if let Some(p) = &previous
        && let Err(e) = crate::performance::carry_over(
            &settings_file(&p.dir, target),
            &settings_file(&dest, target),
        )
    {
        let _ = fs::remove_dir_all(&dest);
        return Err(format!("Could not keep your Roblox settings: {e}"));
    }
    let record = obj([
        ("target", target.id().into()),
        ("version", version.version.clone().into()),
        ("upload", version.upload.clone().into()),
        ("installedAt", crate::core::now().into()),
    ]);
    if let Err(e) = storage::atomic_write(&receipt(data), record.stringify().as_bytes()) {
        let _ = fs::remove_dir_all(&dest);
        return Err(e);
    }
    // Keep the new version and the one before it; older builds are removed.
    // A file still in use by a running client is retried on the next update.
    let keep = [
        Some(version.upload.as_str()),
        previous.as_ref().map(|p| p.upload.as_str()),
    ];
    for entry in fs::read_dir(&versions).into_iter().flatten().flatten() {
        let name = entry.file_name();
        if !keep.contains(&name.to_str()) {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
    progress(obj([
        ("stage", "Roblox is ready".into()),
        ("detail", format!("Version {}", version.version).into()),
    ]));
    Ok(true)
}
fn windows_packages(
    version: &Version,
    stage: &Path,
    app: &Path,
    cancel: &AtomicBool,
    progress: &mut impl FnMut(Value),
    src: &Sources,
) -> Result<()> {
    progress(obj([("stage", "Reading Roblox's package list".into())]));
    let packages = manifest::parse(&(src.manifest)(&version.upload)?)?;
    let total: u64 = packages.iter().map(|p| p.compressed).sum();
    let mut done = 0u64;
    for p in &packages {
        let file = stage.join(&p.name);
        let url = format!("https://setup.rbxcdn.com/{}-{}", version.upload, p.name);
        (src.fetch)(
            &url,
            &file,
            Some(p.compressed),
            p.compressed,
            cancel,
            &mut |r, _| {
                progress(obj([
                    ("stage", "Downloading".into()),
                    (
                        "detail",
                        format!("Roblox {} · {}", version.version, p.name).into(),
                    ),
                    ("received", (done + r).into()),
                    ("total", total.into()),
                ]))
            },
        )?;
        if net::md5::file(&file)? != p.md5 {
            return Err(format!(
                "{} failed its checksum. Nothing was changed; try again.",
                p.name
            ));
        }
        let dest = app.join(p.folder);
        platform::private_dir(&dest)?;
        archive::extract(&file, &dest, None, cancel, |_| {})?;
        fs::remove_file(&file).map_err(|e| e.to_string())?;
        done += p.compressed;
    }
    storage::atomic_write(
        &app.join("AppSettings.xml"),
        b"<?xml version=\"1.0\" encoding=\"UTF-8\"?>\r\n<Settings>\r\n\t<ContentFolder>content</ContentFolder>\r\n\t<BaseUrl>http://www.roblox.com</BaseUrl>\r\n</Settings>\r\n",
    )
}

#[cfg(test)]
mod tests;
