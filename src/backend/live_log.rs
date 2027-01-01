#[cfg(target_os = "linux")]
use super::android::game_log_named_in;
use super::log_buffer::{into_text, take_complete_lines};
use crate::state::{AppState, Client};
use gtk::glib;
use std::fs::File;
use std::io::Read;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

const CHECK_FOR_NEW_OUTPUT_EVERY: Duration = Duration::from_millis(200);
const READ_CHUNK_SIZE: usize = 8192;

#[cfg(not(target_os = "linux"))]
fn game_log_named_in(_: &str, _: &str) -> Option<PathBuf> {
    None
}

fn started_marker(client: Client) -> &'static str {
    match client {
        Client::Player => "[FLog::Graphics]",
        Client::Studio => "[FLog::StudioMain]",
    }
}

#[cfg(not(target_os = "linux"))]
pub fn follow(state: &AppState, client: Client, log: File, writer_finished: Arc<AtomicBool>) {
    drop(follow_until_done(state, client, log, writer_finished));
}

fn is_shown(state: &AppState, client: Client) -> bool {
    client == Client::Player || !state.is_running(Client::Player)
}

pub fn follow_until_done(
    state: &AppState,
    client: Client,
    log: File,
    writer_finished: Arc<AtomicBool>,
) -> glib::JoinHandle<()> {
    if is_shown(state, client) {
        state.clear_log();
    }

    let android_account = state.android_account();
    let (output_sender, output_receiver) = async_channel::bounded(32);
    std::thread::spawn(move || {
        read_until_writer_finishes(log, &writer_finished, &output_sender, &mut |output| {
            if let Some(game_log) = game_log_named_in(output, &android_account) {
                follow_beside(game_log, writer_finished.clone(), output_sender.clone());
            }
        })
    });

    let state = state.clone();
    glib::spawn_future_local(async move {
        while let Ok(mut output) = output_receiver.recv().await {
            for _ in 0..31 {
                let Ok(more_output) = output_receiver.try_recv() else {
                    break;
                };
                output.push_str(&more_output);
            }
            if is_shown(&state, client) {
                state.append_log(&output);
            }
            if state.is_running(client)
                && !state.has_graphics_started(client)
                && output.contains(started_marker(client))
            {
                state.set_client_graphics_started(client, true);
            }
        }
    })
}

fn follow_beside(
    log: PathBuf,
    writer_finished: Arc<AtomicBool>,
    output_sender: async_channel::Sender<String>,
) {
    std::thread::spawn(move || match File::open(&log) {
        Ok(log) => {
            read_until_writer_finishes(log, &writer_finished, &output_sender, &mut |_| {});
        }
        Err(error) => eprintln!("Couldn't follow {}: {error}", log.display()),
    });
}

fn read_until_writer_finishes(
    mut log: File,
    writer_finished: &AtomicBool,
    output_sender: &async_channel::Sender<String>,
    inspect: &mut dyn FnMut(&str),
) {
    let mut unfinished_line = Vec::new();
    let mut chunk = [0; READ_CHUNK_SIZE];

    loop {
        let writer_had_finished = writer_finished.load(Ordering::Acquire);
        let read = match log.read(&mut chunk) {
            Ok(read) => read,
            Err(error) => {
                eprintln!("Stopped following the Roblox log: {error}");
                break;
            }
        };

        if read == 0 {
            if writer_had_finished {
                break;
            }
            std::thread::sleep(CHECK_FOR_NEW_OUTPUT_EVERY);
            continue;
        }

        unfinished_line.extend_from_slice(&chunk[..read]);
        if let Some(output) = take_complete_lines(&mut unfinished_line) {
            inspect(&output);
            if output_sender.send_blocking(output).is_err() {
                return;
            }
        }
    }

    if !unfinished_line.is_empty() {
        let _ = output_sender.send_blocking(into_text(unfinished_line));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reader_preserves_unicode_across_reads_and_flushes_the_final_line() {
        let path = std::env::temp_dir().join(format!("xylar-log-reader-{}", std::process::id()));
        let expected = format!("{}€\nunterminated", "x".repeat(READ_CHUNK_SIZE - 1));
        std::fs::write(&path, &expected).unwrap();
        let (sender, receiver) = async_channel::bounded(32);
        read_until_writer_finishes(
            File::open(&path).unwrap(),
            &AtomicBool::new(true),
            &sender,
            &mut |_| {},
        );
        drop(sender);
        let mut actual = String::new();
        while let Ok(output) = receiver.try_recv() {
            actual.push_str(&output);
        }
        assert_eq!(actual, expected);
        std::fs::remove_file(path).unwrap();
    }
}
