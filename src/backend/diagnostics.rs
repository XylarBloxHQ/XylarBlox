mod archive;
mod redaction;
use crate::localization::tr;
#[cfg_attr(windows, path = "windows/system_report.rs")]
mod system_report;

use super::background::run_task;
use crate::state::{AppState, LOCAL_ACCOUNT_FIELDS, settings_path};
use anyhow::Context;
use archive::Archive;
use gtk::{gio, glib};
pub use redaction::redact;
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const LOG_TAIL_BYTES: u64 = 2 * 1024 * 1024;
const SECRET_SETTINGS: [&str; 1] = ["environment_variables"];

pub fn hardware_report() -> String {
    system_report::hardware_section()
}

fn xylarblox_summary(state: &AppState) -> String {
    system_report::xylarblox_section(state)
}

pub fn default_directory() -> PathBuf {
    glib::user_special_dir(glib::UserDirectory::Documents).unwrap_or_else(glib::home_dir)
}

pub fn collect_in_background(state: &AppState) {
    if state.busy() {
        return;
    }
    let summary = xylarblox_summary(state);
    let directory = default_directory();

    run_task(
        state,
        move |progress| {
            progress.step(tr("Gathering diagnostics"));
            collect(&summary, &directory)
        },
        |_, archive| {
            gtk::FileLauncher::new(Some(&gio::File::for_path(archive))).open_containing_folder(
                gtk::Window::NONE,
                gio::Cancellable::NONE,
                |_| {},
            );
        },
    );
}

pub fn collect_for_command_line(directory: &Path) -> anyhow::Result<PathBuf> {
    collect(&xylarblox_summary(&AppState::load()), directory)
}

fn collect(xylarblox_summary: &str, directory: &Path) -> anyhow::Result<PathBuf> {
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs());
    let path = directory.join(format!("xylarblox-diagnostics-{seconds}.tar.gz"));

    let report = format!(
        "{}\n{}\nEnvironment\n{}",
        xylarblox_summary,
        system_report::hardware_section(),
        system_report::environment_section()
    );

    let mut archive = Archive::create(&path)?;
    archive.add("report.txt", &report)?;
    archive.add("settings.toml", &settings_without_secrets())?;
    archive.add("roblox.log", &redact(&log_tail(&system_report::log_file())))?;
    let studio_log = system_report::log_file().with_file_name("studio.log");
    if studio_log.is_file() {
        archive.add("studio.log", &redact(&log_tail(&studio_log)))?;
    }
    archive.finish()?;
    Ok(path)
}

fn settings_without_secrets() -> String {
    let settings = fs::read_to_string(settings_path()).unwrap_or_default();
    let Ok(mut settings) = toml::from_str::<toml::Table>(&settings) else {
        return String::new();
    };
    for secret in SECRET_SETTINGS.into_iter().chain(LOCAL_ACCOUNT_FIELDS) {
        settings.remove(secret);
    }
    toml::to_string_pretty(&settings).unwrap_or_default()
}

fn log_tail(path: &Path) -> String {
    let read = || -> anyhow::Result<String> {
        let mut file = File::open(path)?;
        let length = file.metadata()?.len();
        file.seek(SeekFrom::Start(length.saturating_sub(LOG_TAIL_BYTES)))?;
        let mut tail = Vec::new();
        file.read_to_end(&mut tail)?;
        Ok(String::from_utf8_lossy(&tail).into_owned())
    };
    read()
        .with_context(|| format!("Couldn't read {}", path.display()))
        .unwrap_or_else(|error| format!("<{error:#}>"))
}
