use super::background::Progress;
use super::download::{
    download_file, remove_directory_if_present, replace_directory, stop_others_from_writing,
};
use super::req_agent::api_agent;
use super::{fast_flags, paths};
use crate::state::Client;
use anyhow::{Context, anyhow, ensure};
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::thread::JoinHandle;
use std::time::{Duration, SystemTime};

const LATEST_RELEASE_BASE_URL: &str = "https://clientsettingscdn.roblox.com/v2/client-version";
const DOWNLOAD_BASE_URL: &str = "https://setup.rbxcdn.com/mac";
const INSTALLED_RELEASE_FILE: &str = "release.toml";
const STUDIO_CHECK_STAYS_FRESH_FOR: Duration = Duration::from_secs(60 * 60);
const LONGEST_WAIT_BEFORE_OPENING_INSTALLED_STUDIO: Duration = Duration::from_secs(3);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RobloxRelease {
    pub version: String,
    pub client_version_upload: String,
}

struct ClientFiles {
    release_channel: &'static str,
    archive_suffix: &'static str,
    app_name: &'static str,
    executable_inside_app: &'static str,
    directory: PathBuf,
}

fn files_of(client: Client) -> ClientFiles {
    match client {
        Client::Player => ClientFiles {
            release_channel: "MacPlayer",
            archive_suffix: "RobloxPlayer.zip",
            app_name: "RobloxPlayer.app",
            executable_inside_app: "Contents/MacOS/RobloxPlayer",
            directory: paths::roblox_directory(),
        },
        Client::Studio => ClientFiles {
            release_channel: "MacStudio",
            archive_suffix: "RobloxStudioApp.zip",
            app_name: "RobloxStudio.app",
            executable_inside_app: "Contents/MacOS/RobloxStudio",
            directory: paths::studio_directory(),
        },
    }
}

pub fn app_path(client: Client) -> PathBuf {
    let files = files_of(client);
    files.directory.join(files.app_name)
}

pub fn installed_release(client: Client) -> Option<RobloxRelease> {
    let files = files_of(client);
    if !app_path(client).join(files.executable_inside_app).is_file() {
        return None;
    }
    let release = fs::read_to_string(files.directory.join(INSTALLED_RELEASE_FILE)).ok()?;
    toml::from_str(&release).ok()
}

pub fn latest_release(client: Client) -> anyhow::Result<RobloxRelease> {
    latest_release_within(client, None)
}

fn latest_release_within(
    client: Client,
    time_limit: Option<Duration>,
) -> anyhow::Result<RobloxRelease> {
    let url = format!(
        "{LATEST_RELEASE_BASE_URL}/{}",
        files_of(client).release_channel
    );
    let mut request = api_agent().get(&url);
    if let Some(time_limit) = time_limit {
        request = request.config().timeout_global(Some(time_limit)).build();
    }
    request
        .call()
        .and_then(|mut response| response.body_mut().read_json())
        .with_context(|| format!("Couldn't check for the latest {} version", client.name()))
}

pub fn install(client: Client, release: &RobloxRelease, progress: &Progress) -> anyhow::Result<()> {
    let files = files_of(client);
    let name = client.name();
    let archive_name = format!("{}-{}", release.client_version_upload, files.archive_suffix);
    let archive = paths::downloads_directory().join(&archive_name);
    let is_update = installed_release(client).is_some();
    if is_update {
        progress.step(format!("Downloading the {name} {} update", release.version));
    } else {
        progress.step(format!("Downloading {name} {}", release.version));
    }
    download_file(&download_url(&archive_name), &archive, progress)?;

    if is_update {
        progress.step(format!("Updating {name} to {}", release.version));
    } else {
        progress.step(format!("Installing {name} {}", release.version));
    }
    let unpacking = files.directory.join(".unpacking");
    remove_directory_if_present(&unpacking)?;
    zip::ZipArchive::new(File::open(&archive)?)
        .and_then(|mut zip| zip.extract(&unpacking))
        .with_context(|| format!("Couldn't unpack the {name} download"))?;
    stop_others_from_writing(&unpacking)?;

    let unpacked_app = unpacking.join(files.app_name);
    ensure!(
        unpacked_app.join(files.executable_inside_app).is_file(),
        "The {name} download has no {}.",
        files.app_name
    );
    replace_directory(&unpacked_app, &app_path(client))?;
    remove_directory_if_present(&unpacking)?;
    if client == Client::Player {
        fast_flags::reapply_remembered()?;
    }
    fs::write(
        files.directory.join(INSTALLED_RELEASE_FILE),
        toml::to_string(release)?,
    )?;
    let _ = fs::remove_file(&archive);

    Ok(())
}

pub enum UpdateCheck {
    RecentlyConfirmed,
    Running(JoinHandle<anyhow::Result<RobloxRelease>>),
}

pub fn start_update_check(client: Client, installed: Option<&RobloxRelease>) -> UpdateCheck {
    let is_installed_studio = client == Client::Studio && installed.is_some();
    if is_installed_studio && was_confirmed_recently(&installed_release_file(client)) {
        return UpdateCheck::RecentlyConfirmed;
    }
    let time_limit = is_installed_studio.then_some(LONGEST_WAIT_BEFORE_OPENING_INSTALLED_STUDIO);
    UpdateCheck::Running(std::thread::spawn(move || {
        latest_release_within(client, time_limit)
    }))
}

pub fn install_or_update(
    client: Client,
    installed: Option<&RobloxRelease>,
    update_check: UpdateCheck,
    progress: &Progress,
) -> anyhow::Result<()> {
    let UpdateCheck::Running(running_check) = update_check else {
        return Ok(());
    };
    progress.step(format!("Checking for {} updates", client.name()));
    let latest = running_check
        .join()
        .unwrap_or_else(|_| Err(anyhow!("The update check stopped unexpectedly.")));
    match latest {
        Ok(latest) if Some(&latest) != installed => install(client, &latest, progress),
        Ok(_) => {
            remember_confirmation(&installed_release_file(client));
            Ok(())
        }
        Err(error) if installed.is_some() => {
            eprintln!(
                "Starting the installed {} without updating: {error:#}",
                client.name()
            );
            Ok(())
        }
        Err(error) => Err(error),
    }
}

fn installed_release_file(client: Client) -> PathBuf {
    files_of(client).directory.join(INSTALLED_RELEASE_FILE)
}

fn was_confirmed_recently(release_file: &Path) -> bool {
    fs::metadata(release_file)
        .and_then(|metadata| metadata.modified())
        .is_ok_and(|confirmed_at| {
            confirmed_at
                .elapsed()
                .is_ok_and(|age| age < STUDIO_CHECK_STAYS_FRESH_FOR)
        })
}

fn remember_confirmation(release_file: &Path) {
    let remembered = File::options()
        .write(true)
        .open(release_file)
        .and_then(|file| file.set_modified(SystemTime::now()));
    if let Err(error) = remembered {
        eprintln!("Couldn't remember the update check: {error}");
    }
}

fn download_url(archive_name: &str) -> String {
    match std::env::consts::ARCH {
        "aarch64" => format!("{DOWNLOAD_BASE_URL}/arm64/{archive_name}"),
        _ => format!("{DOWNLOAD_BASE_URL}/{archive_name}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_confirmation_is_trusted_for_an_hour_and_can_be_renewed() {
        let file = std::env::temp_dir().join(format!("xylar-release-{}", std::process::id()));
        assert!(!was_confirmed_recently(&file));
        fs::write(&file, "version").unwrap();
        assert!(was_confirmed_recently(&file));

        let change_time = |time| {
            File::options()
                .write(true)
                .open(&file)
                .unwrap()
                .set_modified(time)
                .unwrap()
        };
        change_time(SystemTime::now() - STUDIO_CHECK_STAYS_FRESH_FOR);
        assert!(!was_confirmed_recently(&file));
        change_time(SystemTime::now() + STUDIO_CHECK_STAYS_FRESH_FOR);
        assert!(!was_confirmed_recently(&file));

        remember_confirmation(&file);
        assert!(was_confirmed_recently(&file));
        assert_eq!(fs::read_to_string(&file).unwrap(), "version");
        fs::remove_file(file).unwrap();
    }
}
