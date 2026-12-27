use super::background::Progress;
use super::download::{
    download_file, remove_directory_if_present, remove_unfinished_downloads, replace_directory,
    stop_others_from_writing,
};
use super::req_agent::api_agent;
use super::unpack::unpack_zip;
use super::{fast_flags, paths};
use crate::state::Client;
use anyhow::{Context, anyhow, ensure};
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime};

const LATEST_RELEASE_BASE_URLS: [&str; 2] = [
    "https://clientsettingscdn.roblox.com/v2/client-version",
    "https://clientsettings.roblox.com/v2/client-version",
];
const LOOKUP_ROUNDS: usize = 2;
const PAUSE_BETWEEN_LOOKUP_ROUNDS: Duration = Duration::from_secs(1);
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
    first_answer(LOOKUP_ROUNDS, PAUSE_BETWEEN_LOOKUP_ROUNDS, |base_url| {
        latest_release_from(base_url, client, None)
    })
    .with_context(|| {
        format!(
            "Couldn't reach Roblox to look up the newest {}. Check your connection, turn off \
             any VPN or try another network",
            client.name()
        )
    })
}

fn first_answer<T>(
    rounds: usize,
    pause: Duration,
    ask: impl Fn(&str) -> anyhow::Result<T>,
) -> anyhow::Result<T> {
    let mut last_error = anyhow!("Nothing was asked");
    for round in 0..rounds {
        if round > 0 {
            std::thread::sleep(pause);
        }
        for base_url in LATEST_RELEASE_BASE_URLS {
            match ask(base_url) {
                Ok(answer) => return Ok(answer),
                Err(error) => {
                    eprintln!("{error:#}");
                    last_error = error;
                }
            }
        }
    }
    Err(last_error)
}

fn latest_release_within(
    time_limit: Option<Duration>,
    client: Client,
) -> anyhow::Result<RobloxRelease> {
    let started = Instant::now();
    first_answer(1, Duration::ZERO, |base_url| {
        let time_left = time_limit.map(|limit| limit.saturating_sub(started.elapsed()));
        ensure!(
            time_left != Some(Duration::ZERO),
            "There was no time left to ask {base_url}"
        );
        latest_release_from(base_url, client, time_left)
    })
}

fn latest_release_from(
    base_url: &str,
    client: Client,
    time_limit: Option<Duration>,
) -> anyhow::Result<RobloxRelease> {
    let url = format!("{base_url}/{}", files_of(client).release_channel);
    let mut request = api_agent().get(&url);
    if let Some(time_limit) = time_limit {
        request = request.config().timeout_global(Some(time_limit)).build();
    }
    request
        .call()
        .and_then(|mut response| response.body_mut().read_json())
        .with_context(|| format!("{url} didn't answer"))
}

pub fn install(client: Client, release: &RobloxRelease, progress: &Progress) -> anyhow::Result<()> {
    let files = files_of(client);
    let name = client.name();
    let archive_name = format!("{}-{}", release.client_version_upload, files.archive_suffix);
    let archive = paths::downloads_directory().join(&archive_name);
    let is_update = installed_release(client).is_some();
    if is_update {
        progress.step(format!("Fetching the {name} {} update", release.version));
    } else {
        progress.step(format!("Fetching {name} {}", release.version));
    }
    remove_unfinished_downloads(&paths::downloads_directory());
    download_file(&download_url(&archive_name), &archive, progress)?;

    if is_update {
        progress.step(format!("Moving {name} up to {}", release.version));
    } else {
        progress.step(format!("Setting up {name} {}", release.version));
    }
    let unpacking = files.directory.join(".unpacking");
    remove_directory_if_present(&unpacking)?;
    let unpacked = unpack_zip(&archive, &unpacking);
    let _ = fs::remove_file(&archive);
    unpacked.with_context(|| format!("Extracting {name} failed"))?;
    stop_others_from_writing(&unpacking)?;

    let unpacked_app = unpacking.join(files.app_name);
    ensure!(
        unpacked_app.join(files.executable_inside_app).is_file(),
        "{} is missing from the {name} download.",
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
    let can_start_without_an_answer = installed.is_some();
    UpdateCheck::Running(std::thread::spawn(move || {
        if can_start_without_an_answer {
            latest_release_within(time_limit, client)
        } else {
            latest_release(client)
        }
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
    progress.step(format!("Looking for a newer {}", client.name()));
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
    use std::cell::RefCell;

    #[test]
    fn the_second_address_answers_when_the_first_is_cut_off() {
        let asked = RefCell::new(Vec::new());
        let answer = first_answer(2, Duration::ZERO, |base_url| {
            asked.borrow_mut().push(base_url.to_owned());
            ensure!(base_url == LATEST_RELEASE_BASE_URLS[1], "connection reset");
            Ok("release")
        });
        assert_eq!(answer.unwrap(), "release");
        assert_eq!(asked.into_inner(), LATEST_RELEASE_BASE_URLS);
    }

    #[test]
    fn every_address_is_asked_again_before_giving_up() {
        let asked = RefCell::new(0);
        let answer = first_answer(2, Duration::ZERO, |_| {
            *asked.borrow_mut() += 1;
            Err::<(), _>(anyhow!("connection reset"))
        });
        assert_eq!(answer.unwrap_err().to_string(), "connection reset");
        assert_eq!(asked.into_inner(), 2 * LATEST_RELEASE_BASE_URLS.len());
    }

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
