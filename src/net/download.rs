use crate::{Result, runtime::releases::Artifact};
use std::{
    fs,
    io::Read,
    path::Path,
    process::{Command, Stdio},
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::Duration,
};

/// Publishers XylarBlox downloads executable content from. Redirects must
/// stay on HTTPS; integrity is checked by the caller after the transfer.
const ORIGINS: &[&str] = &[
    "https://github.com/narezy/MacOBlox/releases/download/",
    "https://setup.rbxcdn.com/",
];
pub fn artifact(
    a: &Artifact,
    path: &Path,
    cancel: &AtomicBool,
    progress: impl FnMut(u64, u64),
) -> Result<()> {
    file(&a.url, path, Some(a.bytes), a.bytes, cancel, progress)?;
    if fs::metadata(path).map_err(|e| e.to_string())?.len() != a.bytes {
        return Err("Download size differs from the published artifact size".into());
    }
    Ok(())
}
/// Cancellable transfer with real byte progress. `expected` is the published
/// size when known; `limit` is a hard upper bound in every case.
pub fn file(
    url: &str,
    path: &Path,
    expected: Option<u64>,
    limit: u64,
    cancel: &AtomicBool,
    mut progress: impl FnMut(u64, u64),
) -> Result<()> {
    if cancel.load(Ordering::Relaxed) {
        return Err("Download cancelled before transfer".into());
    }
    if !ORIGINS.iter().any(|p| url.starts_with(p)) || url.chars().any(char::is_control) {
        return Err("Download origin is not a configured publisher".into());
    }
    if path.exists() {
        return Err("Download staging file already exists".into());
    }
    let total = expected.unwrap_or(0);
    let mut child = Command::new("curl")
        .args([
            "--disable",
            "--fail",
            "--location",
            "--silent",
            "--show-error",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "--connect-timeout",
            "15",
            "--speed-limit",
            "1024",
            "--speed-time",
            "60",
            "--max-filesize",
        ])
        .arg(limit.to_string())
        .arg("--output")
        .arg(path)
        .arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("curl is required for downloads: {e}"))?;
    let err = child
        .stderr
        .take()
        .ok_or("Download error pipe is unavailable")?;
    let errors = thread::spawn(move || {
        let mut s = String::new();
        let _ = err.take(16384).read_to_string(&mut s);
        s
    });
    let result = loop {
        if cancel.load(Ordering::Relaxed) {
            let _ = child.kill();
            let _ = child.wait();
            break Err("Download cancelled; the installed version was preserved".into());
        }
        let received = fs::metadata(path).map(|m| m.len()).unwrap_or(0);
        progress(received, total);
        if received > limit || (expected.is_some() && received > total) {
            let _ = child.kill();
            let _ = child.wait();
            break Err("Download exceeded its published size".into());
        }
        match child.try_wait() {
            Ok(Some(s)) => {
                break if s.success() {
                    Ok(())
                } else {
                    Err(format!(
                        "Download failed with exit code {}",
                        s.code().unwrap_or(-1)
                    ))
                };
            }
            Ok(None) => thread::sleep(Duration::from_millis(200)),
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                break Err(e.to_string());
            }
        }
    };
    let stderr = errors.join().map_err(|_| "Download error reader failed")?;
    if let Err(e) = result {
        let _ = fs::remove_file(path);
        return Err(format!("{e}. {}", stderr.trim())
            .trim_end_matches(". ")
            .into());
    }
    let received = fs::metadata(path).map_err(|e| e.to_string())?.len();
    if expected.is_some_and(|n| n != received) {
        let _ = fs::remove_file(path);
        return Err(format!(
            "Truncated download: expected {total} bytes, received {received}"
        ));
    }
    progress(received, total.max(received));
    Ok(())
}
pub fn verify(path: &Path, a: &Artifact) -> Result<()> {
    let size = fs::metadata(path).map_err(|e| e.to_string())?.len();
    if size != a.bytes {
        return Err(format!(
            "Truncated artifact: expected {} bytes, received {size}",
            a.bytes
        ));
    }
    let digest = super::digest::file(path)?;
    if digest != a.sha256 {
        return Err(
            "SHA-256 verification failed; downloaded artifact will not be activated".into(),
        );
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn size_hash_origin_and_pretransfer_cancellation_are_enforced() {
        let dir = std::env::temp_dir().join(format!("xylar-download-{}", crate::core::unique()));
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("data");
        fs::write(&file, b"abc").unwrap();
        let mut a = Artifact {
            name: "fixture".into(),
            url: "https://github.com/narezy/MacOBlox/releases/download/v1/fixture".into(),
            bytes: 3,
            sha256: "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad".into(),
        };
        verify(&file, &a).unwrap();
        a.bytes = 4;
        assert!(verify(&file, &a).is_err());
        a.bytes = 3;
        a.sha256 = "0".repeat(64);
        assert!(verify(&file, &a).is_err());
        let target = dir.join("new");
        assert!(artifact(&a, &target, &AtomicBool::new(true), |_, _| {}).is_err());
        assert!(!target.exists());
        a.url = "https://example.com/fixture".into();
        assert!(artifact(&a, &target, &AtomicBool::new(false), |_, _| {}).is_err());
        assert!(!target.exists());
        fs::remove_dir_all(dir).unwrap();
    }
}
