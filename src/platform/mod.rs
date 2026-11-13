use crate::Result;
use std::{
    env,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

pub fn os() -> &'static str {
    env::consts::OS
}
pub fn home() -> PathBuf {
    env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}
pub fn data_dir() -> PathBuf {
    if let Some(p) = env::var_os("XYLARBLOX_DATA_DIR") {
        return PathBuf::from(p);
    }
    if cfg!(windows) {
        env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(home)
            .join("XylarBlox")
    } else if cfg!(target_os = "macos") {
        home().join("Library/Application Support/XylarBlox")
    } else {
        env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| home().join(".local/share"))
            .join("xylarblox")
    }
}
pub fn executable(path: &Path) -> bool {
    if !path.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        path.metadata()
            .is_ok_and(|m| m.permissions().mode() & 0o111 != 0)
    }
    #[cfg(not(unix))]
    {
        true
    }
}
pub fn find(name: &str) -> Option<PathBuf> {
    env::split_paths(&env::var_os("PATH")?)
        .map(|p| p.join(name))
        .find(|p| executable(p))
        .or({
            #[cfg(windows)]
            {
                env::split_paths(&env::var_os("PATH")?)
                    .map(|p| p.join(format!("{name}.exe")))
                    .find(|p| executable(p))
            }
            #[cfg(not(windows))]
            {
                None
            }
        })
}
/// Fixed command and one URL argument, never a shell-interpolated command.
pub fn open_url(url: &str) -> Result<()> {
    if url.len() > 4096
        || url.chars().any(char::is_control)
        || !(url.starts_with("https://") || url.starts_with("roblox://"))
    {
        return Err("Refused unsupported URL".into());
    }
    #[cfg(target_os = "linux")]
    let mut c = Command::new("xdg-open");
    #[cfg(target_os = "macos")]
    let mut c = Command::new("open");
    #[cfg(windows)]
    let mut c = {
        let mut c = Command::new("rundll32.exe");
        c.arg("url.dll,FileProtocolHandler");
        c
    };
    #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
    return Err("Unsupported platform".into());
    let mut child = c
        .arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("Could not open URL: {e}"))?;
    for _ in 0..20 {
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            return if status.success() {
                Ok(())
            } else {
                Err(format!("URL handler exited: {status}"))
            };
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    // Some desktop handlers stay alive for the browser's entire lifetime. Reap
    // that process independently rather than holding an application job open.
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}
pub fn private_dir(path: &Path) -> Result<()> {
    std::fs::create_dir_all(path).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o700))
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}
