use super::*;
use crate::{Result, platform};
use std::path::Path;

pub const APP_ID: &str = "xyz.narez.MacOBlox";
const BRIDGE: &str = include_str!("macoblox_bridge.py");
/// Darling compatibility library loaded next to the upstream shim; built from
/// compat/xylar_compat.c by tools/build-compat-dylib.sh.
const COMPAT: &[u8] = include_bytes!("../../assets/runtime/libXylarCompat.dylib");

/// Only XylarBlox's private deployment may be used. Never launch the GTK app.
pub struct MacOBlox {
    data: PathBuf,
}
impl MacOBlox {
    pub fn managed(data: &Path) -> Self {
        Self { data: data.into() }
    }
}
pub fn base(data: &Path) -> PathBuf {
    managed::root(data)
}
pub fn environment(data: &Path) -> Vec<(String, String)> {
    vec![(
        "FLATPAK_USER_DIR".into(),
        base(data).join("flatpak").to_string_lossy().into_owned(),
    )]
}
pub fn user_data(data: &Path) -> PathBuf {
    // Kept outside the package directory so runtime removal preserves sign-ins.
    data.join("runtime-data/macoblox")
}
pub fn client_bundle(data: &Path) -> PathBuf {
    user_data(data).join("client/macoblox/RobloxPlayer.app")
}
pub fn client_installed(data: &Path) -> bool {
    let app = client_bundle(data);
    app.join("Contents/Info.plist").is_file()
        && platform::executable(&app.join("Contents/MacOS/RobloxPlayer"))
}
fn client_record(data: &Path) -> crate::json::Value {
    crate::core::storage::read_limited(&user_data(data).join("client/macoblox/client.json"), 4096)
        .and_then(|s| crate::json::parse(&s))
        .unwrap_or(crate::json::Value::Null)
}
/// Roblox version written by our bridge after a verified activation.
pub fn client_version(data: &Path) -> String {
    if !client_installed(data) {
        return String::new();
    }
    let v = client_record(data);
    let version = v.get("version").str();
    if version.len() <= 40 && version.bytes().all(|b| b.is_ascii_digit() || b == b'.') {
        version.into()
    } else {
        String::new()
    }
}
/// Roblox deployment identifier (`version-…`) used to detect updates.
pub fn client_build(data: &Path) -> String {
    if !client_installed(data) {
        return String::new();
    }
    let v = client_record(data);
    let build = v.get("build").str();
    if crate::client::valid_upload(build) {
        build.into()
    } else {
        String::new()
    }
}
pub fn prefix_path(data: &Path, profile: &str) -> Result<PathBuf> {
    if !valid_profile(profile) {
        return Err("Invalid private profile".into());
    }
    let mut hash = crate::net::digest::Sha256::default();
    hash.update(profile.as_bytes());
    let path = data
        .join("prefixes")
        .join(format!("m-{}", &hash.finish()[..16]));
    if path
        .join("var/run/shellspawn.sock")
        .as_os_str()
        .as_encoded_bytes()
        .len()
        >= 108
    {
        return Err("XylarBlox's data path is too long for Darling's Unix sockets. Choose a shorter XYLARBLOX_DATA_DIR.".into());
    }
    Ok(path)
}
/// Darling writes `private/etc/passwd` while setting up a new prefix. Older
/// XylarBlox versions created the prefix directory in advance, which made
/// Darling skip that setup; launchd then never starts shellspawn. Such a prefix
/// never ran Roblox, so it holds no sign-in and is removed. If it unexpectedly
/// holds user files, it is kept beside the new one instead.
fn set_aside_incomplete_prefix(prefix: &Path) -> Result<()> {
    let Ok(meta) = prefix.symlink_metadata() else {
        return Ok(());
    };
    if !meta.is_dir() {
        return Err(
            "The private Darling prefix is not a directory. Remove it and try again.".into(),
        );
    }
    if prefix.join("private/etc/passwd").is_file() {
        return Ok(());
    }
    let mut aside = prefix.as_os_str().to_owned();
    aside.push(format!(".incomplete-{}", crate::core::unique()));
    let result = std::fs::rename(prefix, aside);
    result.map_err(|e| format!("Could not reset the incomplete private Darling prefix: {e}"))
}
/// Writes the compatibility library where the sandbox can read it, replacing
/// it atomically only when its content differs from this build's copy.
fn install_compat(root: &Path) -> Result<PathBuf> {
    let dir = root.join("compat");
    platform::private_dir(&dir)?;
    let path = dir.join("libXylarCompat.dylib");
    if std::fs::read(&path).is_ok_and(|bytes| bytes == COMPAT) {
        return Ok(path);
    }
    let staged = dir.join(format!(".libXylarCompat-{}.tmp", crate::core::unique()));
    std::fs::write(&staged, COMPAT)
        .and_then(|()| std::fs::rename(&staged, &path))
        .map_err(|e| {
            let _ = std::fs::remove_file(&staged);
            format!("Could not prepare the Darling compatibility library: {e}")
        })?;
    Ok(path)
}
pub fn location(data: &Path) -> Option<String> {
    let flatpak = platform::find("flatpak")?;
    let p = process::query_env(
        &flatpak,
        &["info", "--user", "--show-location", APP_ID],
        &environment(data),
    )
    .ok()?;
    let path = Path::new(&p);
    // Do not let a configured Flatpak redirect this adapter to an external app.
    path.starts_with(base(data).join("flatpak/app"))
        .then_some(p)
}
pub fn bridge_plan(
    data: &Path,
    profile: &str,
    operation: &str,
    stage: &Path,
) -> Result<LaunchPlan> {
    if !valid_profile(profile) || !["install", "launch"].contains(&operation) {
        return Err("Invalid private MacOBlox operation or profile".into());
    }
    let root = user_data(data);
    platform::private_dir(&root)?;
    let prefix = prefix_path(data, profile)?;
    let prefixes = prefix.parent().ok_or("Invalid prefix directory")?;
    platform::private_dir(prefixes)?;
    let previous = root.join("profiles").join(profile).join("darling");
    if operation == "launch" && previous.is_dir() && !prefix.exists() {
        std::fs::rename(&previous, &prefix)
            .map_err(|e| format!("Could not migrate the private Darling prefix: {e}"))?;
    }
    // Darling initialises a prefix only when it creates the directory itself,
    // so the prefix is never pre-created here.
    if operation == "launch" {
        set_aside_incomplete_prefix(&prefix)?;
        install_compat(&root)?;
    }
    let program = platform::find("flatpak")
        .ok_or("Flatpak is missing. Select Install Roblox to set it up.")?;
    Ok(LaunchPlan {
        program,
        args: vec![
            "run".into(),
            "--user".into(),
            "--die-with-parent".into(),
            format!("--filesystem={}:rw", root.display()),
            // The parent is shared, not the prefix: Darling creates the prefix
            // on first start and its overlay `<prefix>.workdir` beside it.
            format!("--filesystem={}:rw", prefixes.display()),
            "--command=python3".into(),
            APP_ID.into(),
            "-B".into(),
            "-c".into(),
            BRIDGE.into(),
            root.to_string_lossy().into_owned(),
            profile.into(),
            operation.into(),
            stage.to_string_lossy().into_owned(),
            prefix.to_string_lossy().into_owned(),
        ],
        env: environment(data),
        cwd: None,
        tracked: true,
    })
}
impl MacOBlox {
    /// Opens Roblox's home screen. Upstream exposes no verified direct
    /// experience-link interface, so joins happen inside the client.
    pub fn plan(&self, profile: &str) -> Result<LaunchPlan> {
        if location(&self.data).is_none() {
            return Err("Install MacOBlox inside XylarBlox first. External MacOBlox launchers are not used.".into());
        }
        if !client_installed(&self.data) {
            return Err("The private engine is ready, but Roblox is missing. Install Roblox from the Roblox page in Settings.".into());
        }
        bridge_plan(&self.data, profile, "launch", Path::new(""))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn private_plan_never_opens_the_upstream_launcher() {
        let dir = std::env::temp_dir().join(format!("xylar-private-{}", crate::core::unique()));
        if platform::find("flatpak").is_some() {
            let p = bridge_plan(&dir, "xylar-main", "launch", Path::new("")).unwrap();
            assert!(p.args.iter().any(|s| s == "--command=python3"));
            assert!(!p.args.iter().any(|s| s == "macoblox"));
            assert_eq!(
                p.env[0].1,
                dir.join("runtimes/macoblox/flatpak").to_string_lossy()
            );
            assert!(p.args.iter().any(|s| s == "--die-with-parent"));
            // Darling must create the prefix itself, inside a shared parent.
            let prefix = prefix_path(&dir, "xylar-main").unwrap();
            assert!(!prefix.exists());
            assert!(p.args.contains(&format!(
                "--filesystem={}:rw",
                prefix.parent().unwrap().display()
            )));
            assert!(p.tracked);
            assert!(bridge_plan(&dir, "../escape", "launch", Path::new("")).is_err());
        }
        let m = MacOBlox::managed(&dir);
        assert!(m.plan("xylar-main").is_err());
        assert_eq!(client_version(&dir), "");
        assert!(!client_installed(&dir));
        let _ = std::fs::remove_dir_all(dir);
    }
    #[test]
    fn incomplete_prefixes_are_moved_aside_and_complete_ones_kept() {
        let dir = std::env::temp_dir().join(format!("xylar-prefix-{}", crate::core::unique()));
        // Created in advance by an older version: never initialised by
        // Darling. It is moved aside, never deleted.
        let used = dir.join("m-used");
        std::fs::create_dir_all(used.join("Users/me/Library")).unwrap();
        set_aside_incomplete_prefix(&used).unwrap();
        assert!(!used.exists());
        assert!(std::fs::read_dir(&dir).unwrap().flatten().any(|e| {
            e.file_name()
                .to_string_lossy()
                .starts_with("m-used.incomplete-")
        }));
        // Initialised by Darling: untouched.
        let good = dir.join("m-good");
        std::fs::create_dir_all(good.join("private/etc")).unwrap();
        std::fs::write(good.join("private/etc/passwd"), "root:*:0:0").unwrap();
        set_aside_incomplete_prefix(&good).unwrap();
        assert!(good.join("private/etc/passwd").is_file());
        // Missing: nothing to do, and the directory is not created.
        set_aside_incomplete_prefix(&dir.join("m-new")).unwrap();
        assert!(!dir.join("m-new").exists());
        let _ = std::fs::remove_dir_all(dir);
    }
    #[test]
    fn compat_library_is_a_mach_o_dylib_and_is_restored_when_changed() {
        // MH_MAGIC_64, CPU_TYPE_X86_64, MH_DYLIB.
        assert_eq!(
            &COMPAT[..8],
            &[0xcf, 0xfa, 0xed, 0xfe, 0x07, 0x00, 0x00, 0x01]
        );
        assert_eq!(&COMPAT[12..16], &[0x06, 0, 0, 0]);
        assert!(COMPAT.windows(13).any(|w| w == b"__interpose\0\0"));
        let dir = std::env::temp_dir().join(format!("xylar-compat-{}", crate::core::unique()));
        let path = install_compat(&dir).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), COMPAT);
        std::fs::write(&path, b"changed").unwrap();
        install_compat(&dir).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), COMPAT);
        assert_eq!(std::fs::read_dir(dir.join("compat")).unwrap().count(), 1);
        let _ = std::fs::remove_dir_all(dir);
    }
    #[test]
    fn prefix_socket_fits_even_with_the_longest_profile() {
        let data = Path::new("/home/mrmariix/.local/share/xylarblox");
        let a = prefix_path(data, &"p".repeat(64)).unwrap();
        let b = prefix_path(data, "another-profile").unwrap();
        assert_ne!(a, b);
        assert!(
            a.join("var/run/shellspawn.sock")
                .as_os_str()
                .as_encoded_bytes()
                .len()
                < 108
        );
        assert!(prefix_path(&PathBuf::from(format!("/{}", "long".repeat(40))), "main").is_err());
    }
}
