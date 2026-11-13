//! Bounded ZIP extraction for official Roblox packages. Every entry name is
//! normalized and confined below the destination; sizes and CRC-32 are checked.
use crate::{Result, net::inflate};
use std::{
    fs::{self, File, OpenOptions},
    io::{BufReader, BufWriter, Read, Seek, SeekFrom, Write},
    path::{Component, Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};

pub const MAX_ENTRIES: usize = 40_000;
pub const MAX_EXPANDED: u64 = 4 * 1024 * 1024 * 1024;

struct Entry {
    name: String,
    method: u16,
    flags: u16,
    crc: u32,
    compressed: u64,
    size: u64,
    unix_mode: Option<u32>,
    offset: u64,
}
fn u16_at(b: &[u8], i: usize) -> u16 {
    u16::from_le_bytes([b[i], b[i + 1]])
}
fn u32_at(b: &[u8], i: usize) -> u32 {
    u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]])
}
fn entries(f: &mut File) -> Result<Vec<Entry>> {
    let len = f.metadata().map_err(|e| e.to_string())?.len();
    let tail = len.min(65_557);
    let mut end = vec![0; tail as usize];
    f.seek(SeekFrom::Start(len - tail))
        .and_then(|_| f.read_exact(&mut end))
        .map_err(|e| format!("Could not read archive directory: {e}"))?;
    let at = (0..end.len().saturating_sub(21))
        .rev()
        .find(|&i| end[i..i + 4] == [0x50, 0x4b, 0x05, 0x06])
        .ok_or("Package is not a ZIP archive")?;
    let count = usize::from(u16_at(&end, at + 10));
    let size = u64::from(u32_at(&end, at + 12));
    let offset = u64::from(u32_at(&end, at + 16));
    if count == 0xffff || size == 0xffff_ffff || offset == 0xffff_ffff {
        return Err("ZIP64 packages are not supported".into());
    }
    if count > MAX_ENTRIES || size > 64 * 1024 * 1024 || offset + size > len {
        return Err("Package directory is outside its limits".into());
    }
    let mut dir = vec![0; size as usize];
    f.seek(SeekFrom::Start(offset))
        .and_then(|_| f.read_exact(&mut dir))
        .map_err(|e| format!("Could not read archive directory: {e}"))?;
    let mut out = Vec::with_capacity(count);
    let mut p = 0;
    for _ in 0..count {
        if p + 46 > dir.len() || u32_at(&dir, p) != 0x0201_4b50 {
            return Err("Corrupt package directory".into());
        }
        let (n, x, c) = (
            usize::from(u16_at(&dir, p + 28)),
            usize::from(u16_at(&dir, p + 30)),
            usize::from(u16_at(&dir, p + 32)),
        );
        if p + 46 + n + x + c > dir.len() {
            return Err("Corrupt package directory".into());
        }
        let name = String::from_utf8(dir[p + 46..p + 46 + n].to_vec())
            .map_err(|_| "Package entry name is not UTF-8")?;
        let made_by_unix = u16_at(&dir, p + 4) >> 8 == 3;
        out.push(Entry {
            name,
            method: u16_at(&dir, p + 10),
            flags: u16_at(&dir, p + 8),
            crc: u32_at(&dir, p + 16),
            compressed: u64::from(u32_at(&dir, p + 20)),
            size: u64::from(u32_at(&dir, p + 24)),
            unix_mode: made_by_unix.then(|| u32_at(&dir, p + 38) >> 16),
            offset: u64::from(u32_at(&dir, p + 42)),
        });
        p += 46 + n + x + c;
    }
    Ok(out)
}
/// Normalizes `\\a\\b/c` to a relative path below the package folder. Roblox
/// names entries relative to the package root, often with a leading `\\`.
/// Traversal, drive letters and NUL bytes are rejected.
pub fn entry_path(name: &str) -> Result<Option<PathBuf>> {
    if name.contains('\0') || name.contains(':') {
        return Err(format!("Unsafe package entry: {name:?}"));
    }
    let unified = name.replace('\\', "/");
    let mut path = PathBuf::new();
    for part in unified.split('/').filter(|s| !s.is_empty() && *s != ".") {
        if part == ".." {
            return Err(format!("Package entry escapes its folder: {name:?}"));
        }
        path.push(part);
    }
    if path
        .components()
        .any(|c| !matches!(c, Component::Normal(_)))
    {
        return Err(format!("Unsafe package entry: {name:?}"));
    }
    Ok((!path.as_os_str().is_empty()).then_some(path))
}
/// Extracts `archive` below `dest`. `root` optionally requires every entry to
/// live under one top-level folder (e.g. `RobloxPlayer.app`).
pub fn extract(
    archive: &Path,
    dest: &Path,
    root: Option<&str>,
    cancel: &AtomicBool,
    mut progress: impl FnMut(u64),
) -> Result<u64> {
    let mut f = File::open(archive).map_err(|e| e.to_string())?;
    let all = entries(&mut f)?;
    if all.iter().map(|e| e.size).sum::<u64>() > MAX_EXPANDED {
        return Err("Package expands beyond the 4 GiB limit".into());
    }
    let mut written = 0u64;
    for e in all {
        if cancel.load(Ordering::Relaxed) {
            return Err("Extraction cancelled".into());
        }
        let Some(rel) = entry_path(&e.name)? else {
            continue;
        };
        if root.is_some_and(|r| rel.components().next() != Some(Component::Normal(r.as_ref())))
            && rel.components().next() != Some(Component::Normal("__MACOSX".as_ref()))
        {
            return Err(format!("Unexpected top-level package entry: {}", e.name));
        }
        if rel.starts_with("__MACOSX") {
            continue;
        }
        if e.flags & 1 != 0 {
            return Err("Encrypted package entries are not supported".into());
        }
        let kind = e.unix_mode.map(|m| m & 0o170000).unwrap_or(0);
        if kind == 0o120000 {
            return Err(format!(
                "Package contains a symbolic link ({}); refusing to extract it",
                e.name
            ));
        }
        let target = dest.join(&rel);
        if e.name.ends_with('/') || e.name.ends_with('\\') || kind == 0o040000 {
            fs::create_dir_all(&target).map_err(|e| e.to_string())?;
            continue;
        }
        let parent = target.parent().ok_or("Invalid package entry")?;
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        // Never write through a link planted by an earlier entry or stage.
        let mut check = parent.to_path_buf();
        while check.starts_with(dest) && check != dest {
            if check.symlink_metadata().is_ok_and(|m| m.is_symlink()) {
                return Err("Package path traverses a symbolic link".into());
            }
            check.pop();
        }
        f.seek(SeekFrom::Start(e.offset))
            .map_err(|e| e.to_string())?;
        let mut local = [0u8; 30];
        f.read_exact(&mut local).map_err(|e| e.to_string())?;
        if u32_at(&local, 0) != 0x0403_4b50 {
            return Err("Corrupt package entry header".into());
        }
        let skip = u64::from(u16_at(&local, 26)) + u64::from(u16_at(&local, 28));
        f.seek(SeekFrom::Current(skip as i64))
            .map_err(|e| e.to_string())?;
        let out = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&target)
            .map_err(|err| format!("Could not create {}: {err}", rel.display()))?;
        let mut sink = BufWriter::new(out);
        let input = BufReader::new((&mut f).take(e.compressed));
        let (size, crc) = match e.method {
            0 => {
                let mut crc = 0;
                let mut n = 0u64;
                let mut reader = input;
                let mut buf = vec![0; 1 << 16];
                loop {
                    let k = reader.read(&mut buf).map_err(|e| e.to_string())?;
                    if k == 0 {
                        break;
                    }
                    crc = inflate::crc32_update(crc, &buf[..k]);
                    sink.write_all(&buf[..k]).map_err(|e| e.to_string())?;
                    n += k as u64;
                }
                (n, crc)
            }
            8 => inflate::inflate(input, &mut sink, e.size)?,
            m => return Err(format!("Unsupported compression method {m} in package")),
        };
        sink.flush().map_err(|e| e.to_string())?;
        if size != e.size || crc != e.crc {
            return Err(format!("Package entry failed its CRC check: {}", e.name));
        }
        #[cfg(unix)]
        if let Some(mode) = e.unix_mode.filter(|m| m & 0o777 != 0) {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&target, fs::Permissions::from_mode(mode & 0o755))
                .map_err(|e| e.to_string())?;
        }
        written += size;
        progress(written);
    }
    Ok(written)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn entry_names_are_confined() {
        assert_eq!(
            entry_path("content\\fonts\\a.ttf").unwrap(),
            Some(PathBuf::from("content/fonts/a.ttf"))
        );
        assert_eq!(
            entry_path("\\abilities\\x.lua").unwrap(),
            Some(PathBuf::from("abilities/x.lua"))
        );
        assert_eq!(entry_path("\\").unwrap(), None);
        // A leading separator is package-relative, never the filesystem root.
        assert_eq!(
            entry_path("/etc/passwd").unwrap(),
            Some(PathBuf::from("etc/passwd"))
        );
        for bad in ["../x", "a/../../x", "\\..\\x", "C:\\x", "a\0b"] {
            assert!(entry_path(bad).is_err(), "{bad}");
        }
    }
}
#[cfg(test)]
mod fixture_tests {
    use super::*;
    struct Temp(PathBuf);
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    fn temp() -> Temp {
        let p = std::env::temp_dir().join(format!("xylar-zip-{}", crate::core::unique()));
        fs::create_dir_all(&p).unwrap();
        Temp(p)
    }
    fn fixture(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures")
            .join(name)
    }
    #[test]
    fn extracts_deflate_stored_and_backslash_names() {
        let t = temp();
        let n = extract(
            &fixture("package.zip"),
            &t.0,
            None,
            &AtomicBool::new(false),
            |_| {},
        )
        .unwrap();
        assert_eq!(n, 30_000 + 1024);
        assert_eq!(
            crate::net::md5::file(&t.0.join("content/fonts/notes.txt")).unwrap(),
            "b2cabe51b6655c2fae23cc09ee0649ca"
        );
        assert_eq!(fs::read(t.0.join("stored.bin")).unwrap().len(), 1024);
        // Extracting again never overwrites existing files.
        assert!(
            extract(
                &fixture("package.zip"),
                &t.0,
                None,
                &AtomicBool::new(false),
                |_| {}
            )
            .is_err()
        );
    }
    #[test]
    fn rejects_traversal_corruption_wrong_root_and_cancellation() {
        let t = temp();
        let never = AtomicBool::new(false);
        assert!(extract(&fixture("traversal.zip"), &t.0, None, &never, |_| {}).is_err());
        assert!(!t.0.parent().unwrap().join("escape.txt").exists());
        assert!(
            extract(
                &fixture("corrupt.zip"),
                &t.0.join("c"),
                None,
                &never,
                |_| {}
            )
            .is_err()
        );
        assert!(
            extract(
                &fixture("package.zip"),
                &t.0.join("r"),
                Some("RobloxPlayer.app"),
                &never,
                |_| {}
            )
            .is_err()
        );
        assert!(
            extract(
                &fixture("package.zip"),
                &t.0.join("x"),
                None,
                &AtomicBool::new(true),
                |_| {}
            )
            .is_err()
        );
    }
}
