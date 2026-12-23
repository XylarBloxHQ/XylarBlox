use super::log_buffer::{into_text, take_complete_lines};
use crate::state::{AppState, Client};
use gtk::glib;
use std::fs::File;
use std::io::Read;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

const CHECK_FOR_NEW_OUTPUT_EVERY: Duration = Duration::from_millis(200);
const READ_CHUNK_SIZE: usize = 8192;

fn started_marker(client: Client) -> &'static str {
    match client {
        Client::Player => "[FLog::Graphics]",
        Client::Studio => "[FLog::StudioMain]",
    }
}

pub fn follow(state: &AppState, log: File, writer_finished: Arc<AtomicBool>) {
    state.clear_log();

    let (output_sender, output_receiver) = async_channel::bounded(32);
    std::thread::spawn(move || read_until_writer_finishes(log, &writer_finished, &output_sender));

    let state = state.clone();
    glib::spawn_future_local(async move {
        while let Ok(mut output) = output_receiver.recv().await {
            for _ in 0..31 {
                let Ok(more_output) = output_receiver.try_recv() else {
                    break;
                };
                output.push_str(&more_output);
            }
            state.append_log(&output);
            let has_started = output.contains(started_marker(state.running_client()));
            if !state.roblox_graphics_started() && has_started {
                state.set_roblox_graphics_started(true);
            }
        }
    });
}

fn read_until_writer_finishes(
    mut log: File,
    writer_finished: &AtomicBool,
    output_sender: &async_channel::Sender<String>,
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
        if let Some(output) = take_complete_lines(&mut unfinished_line)
            && output_sender.send_blocking(output).is_err()
        {
            return;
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
        read_until_writer_finishes(File::open(&path).unwrap(), &AtomicBool::new(true), &sender);
        drop(sender);
        let mut actual = String::new();
        while let Ok(output) = receiver.try_recv() {
            actual.push_str(&output);
        }
        assert_eq!(actual, expected);
        std::fs::remove_file(path).unwrap();
    }
}
