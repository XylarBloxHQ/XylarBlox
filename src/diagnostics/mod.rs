use crate::{
    Result,
    json::{Value, obj},
    platform,
};
use std::{
    fs::{self, OpenOptions},
    io::Write,
    path::Path,
};
/// Bounded stderr for launch errors. Raw Roblox logs and sign-in URLs are not
/// persisted by the launcher; omit credential-bearing lines entirely.
pub fn safe_runtime_text(text: &str) -> String {
    text.lines()
        .filter(|line| {
            let lower = line.to_ascii_lowercase();
            ![
                "cookie",
                "ticket",
                "token",
                "authorization",
                "password",
                "keychain",
                "roblosecurity",
                "roblox://",
                "roblox-player:",
            ]
            .iter()
            .any(|s| lower.contains(s))
                && !(lower.contains("http") && lower.contains('?'))
        })
        .map(|line| line.chars().filter(|c| !c.is_control()).collect::<String>())
        .collect::<Vec<_>>()
        .join("\n")
        .chars()
        .take(4096)
        .collect()
}
pub fn event(dir: &Path, level: &str, action: &str, message: &str) {
    let p = dir.join("launcher.jsonl");
    if fs::metadata(&p).is_ok_and(|m| m.len() > 2 * 1024 * 1024) {
        let _ = fs::rename(&p, dir.join("launcher.previous.jsonl"));
    }
    let mut opts = OpenOptions::new();
    opts.create(true).append(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    if let Ok(mut f) = opts.open(p) {
        let v = obj([
            ("timestamp", crate::core::now().into()),
            ("level", level.into()),
            ("action", action.into()),
            ("message", message.into()),
        ]);
        let _ = writeln!(f, "{}", v.stringify());
    }
}
pub fn resources() -> Value {
    #[cfg(not(target_os = "linux"))]
    let rss = Value::Null;
    #[cfg(target_os = "linux")]
    let rss = fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| {
            s.lines()
                .find(|l| l.starts_with("VmRSS:"))
                .and_then(|line| {
                    line.split_whitespace()
                        .nth(1)
                        .and_then(|s| s.parse::<u64>().ok())
                })
        })
        .map(Value::from)
        .unwrap_or(Value::Null);
    obj([("rssKiB", rss), ("pid", std::process::id().into())])
}
pub fn report(dir: &Path) -> Value {
    obj([
        ("application", "XylarBlox".into()),
        ("version", env!("CARGO_PKG_VERSION").into()),
        ("os", platform::os().into()),
        ("architecture", std::env::consts::ARCH.into()),
        (
            "logicalCpus",
            std::thread::available_parallelism()
                .map(|n| n.get())
                .unwrap_or(1)
                .into(),
        ),
        (
            "display",
            std::env::var("XDG_SESSION_TYPE").unwrap_or_default().into(),
        ),
        ("curl", platform::find("curl").is_some().into()),
        ("flatpak", platform::find("flatpak").is_some().into()),
        ("darling", platform::find("darling").is_some().into()),
        ("resources", resources()),
        ("dataDirectory", dir.to_string_lossy().into_owned().into()),
        (
            "macobloxDataDirectory",
            crate::runtime::macoblox::user_data(dir)
                .to_string_lossy()
                .into_owned()
                .into(),
        ),
        ("macobloxLastFailure", macoblox_failure(dir)),
        (
            "robloxDirectory",
            crate::client::root(dir)
                .to_string_lossy()
                .into_owned()
                .into(),
        ),
        ("credentialsCollected", false.into()),
    ])
}
fn macoblox_failure(dir: &Path) -> Value {
    let private = crate::runtime::macoblox::user_data(dir).join("client/macoblox/logs");
    let legacy = platform::home().join(".var/app/xyz.narez.MacOBlox/data/macoblox/logs");
    let mut directories = vec![private, legacy];
    if let Ok(profiles) = fs::read_dir(crate::runtime::macoblox::user_data(dir).join("profiles")) {
        directories.extend(profiles.flatten().take(64).map(|p| p.path().join("logs")));
    }
    // Old logs remain available during migration. Read only bounded error
    // signatures and return fixed descriptions, never the game's raw output.
    let latest = directories
        .iter()
        .flat_map(|dir| {
            fs::read_dir(dir)
                .into_iter()
                .flatten()
                .flatten()
                .map(|entry| entry.path())
        })
        .filter(|p| p.extension().is_some_and(|e| e == "log"))
        .filter_map(|p| Some((p.metadata().ok()?.modified().ok()?, p)))
        .max_by_key(|(modified, _)| *modified)
        .map(|(_, p)| p);
    if let Some(path) = latest {
        let text = crate::runtime::process::tail(&path);
        let message = if text.contains("eglCreateWindowSurface failed") {
            "MacOBlox failed to create the Roblox EGL surface (0x300b). This is an upstream graphics/runtime failure. Check X11/XWayland and Flatpak graphics drivers, or review a newer MacOBlox release."
        } else if text.contains("Failed to initialize crash reporter") {
            "Roblox failed to initialize its crash reporter inside Darling. Review runtime compatibility and updates."
        } else {
            return Value::Null;
        };
        return obj([
            ("message", message.into()),
            ("engineLog", path.to_string_lossy().into_owned().into()),
        ]);
    }
    Value::Null
}
pub fn export(dir: &Path, path: &Path) -> Result<()> {
    crate::core::storage::atomic_write(path, report(dir).stringify().as_bytes())
}
