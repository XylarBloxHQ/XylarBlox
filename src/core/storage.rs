use crate::{Result, json};

/// Held by the executable throughout the UI loop. OS locks are released on
/// normal exit or a crash; no stale PID lockfile needs deleting.
pub fn lock_directory(dir: &Path) -> Result<fs::File> {
    crate::platform::private_dir(dir)?;
    let mut options = OpenOptions::new();
    options.read(true).write(true).create(true).truncate(false);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let file = options
        .open(dir.join("launcher.lock"))
        .map_err(|e| e.to_string())?;
    file.try_lock().map_err(|e| {
        format!("Another XylarBlox instance is using this data directory, or locking failed: {e}")
    })?;
    Ok(file)
}
use std::{
    fs::{self, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
};

pub fn read_limited(path: &Path, limit: u64) -> Result<String> {
    let f = fs::File::open(path).map_err(|e| format!("Read {}: {e}", path.display()))?;
    if f.metadata().map_err(|e| e.to_string())?.len() > limit {
        return Err(format!("File exceeds {limit} bytes"));
    }
    let mut s = String::new();
    f.take(limit + 1)
        .read_to_string(&mut s)
        .map_err(|e| e.to_string())?;
    if s.len() as u64 > limit {
        return Err("File grew beyond size limit".into());
    }
    Ok(s)
}
pub fn atomic_write(path: &Path, bytes: &[u8]) -> Result<()> {
    let parent = path.parent().ok_or("Missing parent directory")?;
    fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    if path
        .symlink_metadata()
        .is_ok_and(|m| m.file_type().is_symlink())
    {
        return Err("Refusing to replace a symbolic link".into());
    }
    let temp = parent.join(format!(
        ".xylar-{}-{}.tmp",
        std::process::id(),
        crate::core::unique()
    ));
    let result = (|| {
        let mut opts = OpenOptions::new();
        opts.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        let mut f = opts.open(&temp).map_err(|e| e.to_string())?;
        f.write_all(bytes)
            .and_then(|_| f.sync_all())
            .map_err(|e| e.to_string())?;
        drop(f);
        replace(&temp, path)?;
        #[cfg(unix)]
        {
            fs::File::open(parent)
                .and_then(|f| f.sync_all())
                .map_err(|e| e.to_string())?;
        }
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(temp);
    }
    result
}
#[cfg(not(windows))]
fn replace(from: &Path, to: &Path) -> Result<()> {
    fs::rename(from, to).map_err(|e| e.to_string())
}
#[cfg(windows)]
fn replace(from: &Path, to: &Path) -> Result<()> {
    use std::os::windows::ffi::OsStrExt;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn MoveFileExW(a: *const u16, b: *const u16, flags: u32) -> i32;
    }
    let a: Vec<u16> = from.as_os_str().encode_wide().chain(Some(0)).collect();
    let b: Vec<u16> = to.as_os_str().encode_wide().chain(Some(0)).collect();
    // SAFETY: Both paths are valid NUL-terminated UTF-16 and remain alive through the call.
    if unsafe { MoveFileExW(a.as_ptr(), b.as_ptr(), 0x1 | 0x8) } == 0 {
        Err(std::io::Error::last_os_error().to_string())
    } else {
        Ok(())
    }
}
pub fn backup_path(path: &Path) -> PathBuf {
    path.with_extension("json.bak")
}
pub fn save_config(path: &Path, v: &json::Value) -> Result<()> {
    if path.exists() {
        let current = read_limited(path, 8 * 1024 * 1024)?;
        json::parse(&current)?;
        atomic_write(&backup_path(path), current.as_bytes())?;
    }
    atomic_write(path, v.stringify().as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn directory_lock_prevents_simultaneous_writers_and_releases_on_drop() {
        let dir = std::env::temp_dir().join(format!("xylar-lock-{}", crate::core::unique()));
        let lock = lock_directory(&dir).unwrap();
        assert!(lock_directory(&dir).is_err());
        drop(lock);
        // A concurrent process-spawn test can briefly inherit a Unix lock fd
        // between fork and exec (the descriptor has CLOEXEC). Allow that bounded
        // transition instead of making this a scheduler-dependent assertion.
        let mut acquired = None;
        for _ in 0..50 {
            if let Ok(file) = lock_directory(&dir) {
                acquired = Some(file);
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let next = acquired.expect("Lock did not release after its owner was dropped");
        drop(next);
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn atomic_write_and_backup() {
        let dir = std::env::temp_dir().join(format!("xylar-storage-{}", crate::core::unique()));
        fs::create_dir_all(&dir).unwrap();
        let p = dir.join("config.json");
        save_config(&p, &json::obj([("v", 1u64.into())])).unwrap();
        save_config(&p, &json::obj([("v", 2u64.into())])).unwrap();
        assert_eq!(
            json::parse(&read_limited(&backup_path(&p), 1024).unwrap())
                .unwrap()
                .get("v")
                .u64(),
            Some(1)
        );
        fs::write(&p, "broken").unwrap();
        assert!(save_config(&p, &json::Value::Null).is_err());
        assert_eq!(fs::read_to_string(&p).unwrap(), "broken");
        fs::remove_dir_all(dir).unwrap();
    }
}
