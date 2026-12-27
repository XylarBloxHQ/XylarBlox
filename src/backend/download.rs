use super::background::Progress;
use super::req_agent::download_agent;
use anyhow::{Context, bail};
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::{Duration, Instant};

const CHUNK_SIZE: usize = 64 * 1024;
const MOST_CHUNKS_WAITING: usize = 32;
const CHECK_FOR_CANCELLING_EVERY: Duration = Duration::from_millis(200);
const LONGEST_SILENCE: Duration = Duration::from_secs(60);
const UNFINISHED_EXTENSION: &str = "partial";
// Smaller chunk for hashing to reduce memory pressure
const HASH_CHUNK_SIZE: usize = 64 * 1024;

pub fn download_file(url: &str, destination: &Path, progress: &Progress) -> anyhow::Result<()> {
    download(url, destination, progress, |_| {})
}

pub fn download_file_and_hash(
    url: &str,
    destination: &Path,
    progress: &Progress,
) -> anyhow::Result<String> {
    let mut hasher = Sha256::new();
    download(url, destination, progress, |chunk| hasher.update(chunk))?;
    Ok(hexadecimal(&hasher.finalize()))
}

fn download(
    url: &str,
    destination: &Path,
    progress: &Progress,
    mut inspect: impl FnMut(&[u8]),
) -> anyhow::Result<()> {
    if let Some(directory) = destination.parent() {
        fs::create_dir_all(directory)?;
    }

    let unfinished_path = destination.with_extension(UNFINISHED_EXTENSION);
    let downloaded = progress.while_cancellable(|| {
        let response = download_agent()
            .get(url)
            .call()
            .with_context(|| format!("Downloading {url} failed"))?;
        let total_size = response
            .headers()
            .get("content-length")
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.parse::<u64>().ok())
            .filter(|&size| size > 0);

        let mut file = File::create(&unfinished_path)?;
        let mut downloaded_size: u64 = 0;
        receive(
            response.into_body().into_reader(),
            LONGEST_SILENCE,
            || progress.ensure_not_cancelled(),
            |chunk| {
                file.write_all(chunk)?;
                inspect(chunk);
                downloaded_size += chunk.len() as u64;
                if let Some(total_size) = total_size {
                    progress.fraction(downloaded_size as f64 / total_size as f64);
                }
                Ok(())
            },
        )
        .with_context(|| format!("{url} stopped downloading partway"))?;
        file.sync_all()?;
        Ok(fs::rename(&unfinished_path, destination)?)
    });

    if downloaded.is_err() {
        let _ = fs::remove_file(&unfinished_path);
    }
    downloaded
}

fn receive(
    body: impl Read + Send + 'static,
    longest_silence: Duration,
    ensure_wanted: impl Fn() -> anyhow::Result<()>,
    mut take: impl FnMut(&[u8]) -> anyhow::Result<()>,
) -> anyhow::Result<()> {
    let (sender, chunks) = mpsc::sync_channel(MOST_CHUNKS_WAITING);
    std::thread::spawn(move || send_chunks(body, &sender));

    let mut last_heard = Instant::now();
    loop {
        ensure_wanted()?;
        match chunks.recv_timeout(CHECK_FOR_CANCELLING_EVERY.min(longest_silence)) {
            Ok(chunk) => {
                let chunk = chunk?;
                if chunk.is_empty() {
                    return Ok(());
                }
                take(&chunk)?;
                last_heard = Instant::now();
            }
            Err(RecvTimeoutError::Timeout) if last_heard.elapsed() < longest_silence => {}
            Err(RecvTimeoutError::Timeout) => {
                bail!("Nothing arrived for {} seconds", longest_silence.as_secs())
            }
            Err(RecvTimeoutError::Disconnected) => bail!("The connection closed unexpectedly"),
        }
    }
}

fn send_chunks(mut body: impl Read, sender: &mpsc::SyncSender<std::io::Result<Vec<u8>>>) {
    loop {
        let mut chunk = vec![0; CHUNK_SIZE];
        let read = body.read(&mut chunk).map(|read_size| {
            chunk.truncate(read_size);
            chunk
        });
        let is_last = read.as_ref().map_or(true, Vec::is_empty);
        if sender.send(read).is_err() || is_last {
            return;
        }
    }
}

pub fn remove_unfinished_downloads(directory: &Path) {
    let unfinished = fs::read_dir(directory)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == UNFINISHED_EXTENSION)
        });
    for path in unfinished {
        if let Err(error) = fs::remove_file(&path) {
            eprintln!("Couldn't remove {}: {error}", path.display());
        }
    }
}

pub fn checksum_listed_for(checksums: &str, file_name: &str) -> Option<String> {
    checksums.lines().find_map(|line| {
        let (checksum, name) = line.split_once(char::is_whitespace)?;
        let name = name.trim_start().trim_start_matches('*');
        (name == file_name).then(|| checksum.to_ascii_lowercase())
    })
}

pub fn sha256_of_file(path: &Path) -> anyhow::Result<String> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut chunk = vec![0; HASH_CHUNK_SIZE];

    loop {
        let read_size = file.read(&mut chunk)?;
        if read_size == 0 {
            break;
        }
        hasher.update(&chunk[..read_size]);
    }

    Ok(hexadecimal(&hasher.finalize()))
}

fn hexadecimal(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

pub fn replace_directory(new_contents: &Path, destination: &Path) -> anyhow::Result<()> {
    if destination.exists() {
        fs::remove_dir_all(destination)
            .with_context(|| format!("Couldn't remove {}", destination.display()))?;
    }
    fs::rename(new_contents, destination)
        .with_context(|| format!("Couldn't move files into {}", destination.display()))?;
    Ok(())
}

pub fn stop_others_from_writing(directory: &Path) -> anyhow::Result<()> {
    const GROUP_AND_OTHERS_WRITE: u32 = 0o022;

    // Use an explicit stack instead of recursion to avoid stack overflow
    // and reduce function call overhead
    let mut stack = vec![directory.to_path_buf()];

    while let Some(current_dir) = stack.pop() {
        let Ok(entries) = fs::read_dir(&current_dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(metadata) = fs::symlink_metadata(&path) else {
                continue;
            };
            if metadata.is_symlink() {
                continue;
            }
            let mode = metadata.permissions().mode();
            if mode & GROUP_AND_OTHERS_WRITE != 0 {
                let _ = fs::set_permissions(
                    &path,
                    fs::Permissions::from_mode(mode & !GROUP_AND_OTHERS_WRITE),
                );
            }
            if metadata.is_dir() {
                stack.push(path);
            }
        }
    }
    Ok(())
}

pub fn remove_directory_if_present(directory: &Path) -> anyhow::Result<()> {
    if directory.exists() {
        fs::remove_dir_all(directory)
            .with_context(|| format!("Couldn't remove {}", directory.display()))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::background::Cancelled;
    use anyhow::ensure;
    use std::cell::Cell;
    use std::io;

    struct Silent;

    impl Read for Silent {
        fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
            std::thread::sleep(Duration::from_secs(5));
            Ok(0)
        }
    }

    struct CutOff;

    impl Read for CutOff {
        fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
            Err(io::ErrorKind::ConnectionReset.into())
        }
    }

    #[test]
    fn receives_everything_in_order() {
        let sent: Vec<u8> = (0..CHUNK_SIZE * 40 + 7).map(|index| index as u8).collect();
        let mut received = Vec::new();
        receive(
            io::Cursor::new(sent.clone()),
            LONGEST_SILENCE,
            || Ok(()),
            |chunk| {
                received.extend_from_slice(chunk);
                Ok(())
            },
        )
        .unwrap();
        assert!(received == sent);
    }

    #[test]
    fn gives_up_on_silent_and_broken_connections() {
        let silence = Duration::from_millis(50);
        let started = Instant::now();
        assert!(receive(Silent, silence, || Ok(()), |_| Ok(())).is_err());
        assert!(started.elapsed() < Duration::from_secs(2));
        assert!(receive(CutOff, silence, || Ok(()), |_| Ok(())).is_err());
    }

    #[test]
    fn cancelling_stops_a_download_even_while_nothing_arrives() {
        let checks = Cell::new(0);
        let started = Instant::now();
        let error = receive(
            Silent,
            LONGEST_SILENCE,
            || {
                checks.set(checks.get() + 1);
                ensure!(checks.get() < 3, Cancelled);
                Ok(())
            },
            |_| Ok(()),
        )
        .context("a download")
        .context("an installation")
        .unwrap_err();
        assert!(error.is::<Cancelled>());
        assert!(started.elapsed() < Duration::from_secs(2));
    }

    #[test]
    fn only_unfinished_downloads_are_removed() {
        let directory =
            std::env::temp_dir().join(format!("xylarblox-unfinished-{}", std::process::id()));
        fs::create_dir_all(&directory).unwrap();
        for name in ["old-RobloxPlayer.partial", "finished.zip"] {
            fs::write(directory.join(name), "").unwrap();
        }
        remove_unfinished_downloads(&directory);
        assert!(!directory.join("old-RobloxPlayer.partial").exists());
        assert!(directory.join("finished.zip").exists());
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn reads_both_checksum_file_styles() {
        let text = "AAA  plain\nBBB *binary\n";
        assert_eq!(checksum_listed_for(text, "plain").as_deref(), Some("aaa"));
        assert_eq!(checksum_listed_for(text, "binary").as_deref(), Some("bbb"));
        assert_eq!(checksum_listed_for(text, "missing"), None);
    }
}
