#[cfg(target_os = "windows")]
mod performance;
#[cfg(target_os = "windows")]
mod windows_performance;
#[cfg(target_os = "windows")]
mod windows_shell;

use crate::state::{AppState, Client, RobloxSetting, RobloxSettings, SettingValue};
use gtk::{gio, glib};
use std::cell::Cell;
use std::path::PathBuf;
use std::process::Command;

thread_local! {
    static SETTINGS_REVISION: Cell<u64> = const { Cell::new(0) };
}

fn next_settings_revision() -> u64 {
    SETTINGS_REVISION.with(|revision| {
        let next = revision.get().wrapping_add(1);
        revision.set(next);
        next
    })
}

fn load_settings() -> (RobloxSettings, bool) {
    let path = settings_path();
    let installed = path.is_some();
    (
        path.map_or(RobloxSettings::NotCreated, |p| {
            crate::settings_file::load(&p)
        }),
        installed,
    )
}

fn apply_settings(state: &AppState, revision: u64, settings: RobloxSettings, installed: bool) {
    if SETTINGS_REVISION.get() != revision {
        return;
    }
    if state.roblox_settings() != settings {
        state.set_roblox_settings(settings);
    }
    if state.roblox_installed() != installed {
        state.set_roblox_installed(installed);
    }
}

pub fn settings_path() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    let directory = PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("Roblox");
    #[cfg(target_os = "macos")]
    let directory = glib::home_dir().join("Library/Roblox");
    crate::settings_file::newest_in(&directory)
}

pub fn reload_roblox_settings(state: &AppState) {
    if state.busy() {
        return;
    }
    let revision = next_settings_revision();
    let state = state.clone();
    glib::spawn_future_local(async move {
        match gio::spawn_blocking(load_settings).await {
            Ok((settings, installed)) => apply_settings(&state, revision, settings, installed),
            Err(_) => state.append_log("Settings reader stopped unexpectedly\n"),
        }
    });
}

pub fn change_roblox_setting(state: &AppState, setting: RobloxSetting, value: SettingValue) {
    if state.busy() {
        return;
    }
    state.set_busy(true);
    let revision = next_settings_revision();
    let state = state.clone();
    glib::spawn_future_local(async move {
        let result = gio::spawn_blocking(move || -> anyhow::Result<RobloxSettings> {
            crate::native::ensure_player_closed()?;
            let file = settings_path()
                .ok_or_else(|| anyhow::anyhow!("Open Player once to create its settings"))?;
            crate::settings_file::save(&file, setting, value)?;
            Ok(crate::settings_file::load(&file))
        })
        .await;
        state.set_busy(false);
        match result {
            Ok(Ok(settings)) => {
                apply_settings(&state, revision, settings, true);
                if SETTINGS_REVISION.get() != revision {
                    reload_roblox_settings(&state);
                }
            }
            Ok(Err(error)) => {
                reload_roblox_settings(&state);
                state.report_error(&format!("{error:#}"));
            }
            Err(_) => {
                reload_roblox_settings(&state);
                state.report_error("Settings worker stopped unexpectedly");
            }
        }
    });
}

#[cfg(target_os = "windows")]
pub fn initialize_performance(state: &AppState) {
    state.follow_properties(&["ultra-performance", "performance-boost"], |state| {
        let tuning = PlayerTuning::wanted_by(state);
        tune_in_background(state, move || tuning.apply());
    });
    state.connect_performance_boost_notify(|state| {
        if !state.performance_boost() {
            tune_in_background(state, || {
                installed_players().iter().try_for_each(|player| {
                    windows_performance::set_high_performance_gpu(player, false)
                })
            });
        }
    });
}

#[cfg(target_os = "windows")]
fn tune_in_background(
    state: &AppState,
    tune: impl FnOnce() -> anyhow::Result<()> + Send + 'static,
) {
    let state = state.clone();
    glib::spawn_future_local(async move {
        if let Ok(Err(error)) = gio::spawn_blocking(tune).await {
            state.append_log(&format!("Couldn't tune Roblox: {error:#}\n"));
        }
    });
}

#[cfg(target_os = "windows")]
#[derive(Clone, Copy)]
struct PlayerTuning {
    ultra_performance: bool,
    performance_boost: bool,
}

#[cfg(target_os = "windows")]
impl PlayerTuning {
    fn wanted_by(state: &AppState) -> Self {
        Self {
            ultra_performance: state.ultra_performance(),
            performance_boost: state.performance_boost(),
        }
    }

    fn apply(self) -> anyhow::Result<()> {
        static ONE_AT_A_TIME: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let _tuning = ONE_AT_A_TIME
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        for player in installed_players() {
            windows_performance::set_ultra_performance(&player, self.ultra_performance)?;
            if self.performance_boost {
                windows_performance::set_high_performance_gpu(&player, true)?;
            }
        }
        Ok(())
    }
}

#[cfg(target_os = "windows")]
fn installed_players() -> Vec<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map_or_else(Vec::new, |local_data| {
        windows_performance::installed_players(
            &PathBuf::from(local_data).join("Roblox").join("Versions"),
        )
    })
}

pub fn open(state: &AppState, client: Client) {
    #[cfg(target_os = "windows")]
    let tuning = PlayerTuning::wanted_by(state);
    let state = state.clone();
    glib::spawn_future_local(async move {
        let result = gio::spawn_blocking(move || -> anyhow::Result<()> {
            #[cfg(target_os = "macos")]
            {
                let name = match client {
                    Client::Player => "Roblox",
                    Client::Studio => "RobloxStudio",
                };
                anyhow::ensure!(
                    Command::new("open").args(["-a", name]).status()?.success(),
                    "Install {name} first"
                );
            }
            #[cfg(target_os = "windows")]
            {
                if client == Client::Player
                    && let Err(error) = tuning.apply()
                {
                    eprintln!("Starting Roblox without tuning it: {error:#}");
                }
                let scheme = match client {
                    Client::Player => "roblox:",
                    Client::Studio => "roblox-studio:",
                };
                windows_shell::open_uri(scheme)?;
            }
            Ok(())
        })
        .await;
        if let Ok(Err(error)) = result {
            state.report_error(&format!("{error:#}"));
        }
    });
}

pub fn forget_server_history(state: &AppState) {
    save_server_history(state, crate::state::ServerHistory::default());
}

pub fn forget_game(state: &AppState, place_id: u64) {
    save_server_history(state, state.server_history().without_game(place_id));
}

fn save_server_history(state: &AppState, history: crate::state::ServerHistory) {
    let path = glib::user_config_dir().join("xylarblox/server-history.json");
    let saved = serde_json::to_string_pretty(&history)
        .map_err(std::io::Error::from)
        .and_then(|contents| std::fs::write(&path, contents));
    match saved {
        Ok(()) => state.set_server_history(history),
        Err(error) => state.report_error(&format!("Could not change server history: {error}")),
    }
}

pub fn log_without_secrets(state: &AppState) -> String {
    state.log()
}

pub fn open_link(state: &AppState, link: String) {
    launch_uri(state, link);
}

fn launch_uri(state: &AppState, uri: String) {
    #[cfg(target_os = "windows")]
    let opened = windows_shell::open_uri(&uri);
    #[cfg(target_os = "macos")]
    let opened = gio::AppInfo::launch_default_for_uri(&uri, gio::AppLaunchContext::NONE);
    if let Err(error) = opened {
        state.report_error(&format!("{error:#}"));
    }
}

pub fn join_game(state: &AppState, place_id: u64) {
    launch_uri(state, format!("roblox://placeId={place_id}"));
}

pub fn rejoin_server(state: &AppState, place_id: u64, job_id: &str) {
    if !job_id
        .bytes()
        .all(|c| c.is_ascii_alphanumeric() || c == b'-')
    {
        state.report_error("Invalid server identifier");
        return;
    }
    launch_uri(
        state,
        format!("roblox://placeId={place_id}&gameInstanceId={job_id}"),
    );
}

pub fn monitor(window: &adw::ApplicationWindow, state: &AppState) {
    use adw::prelude::*;
    use std::cell::Cell;
    use std::rc::Rc;
    use std::time::Duration;
    let pending = Rc::new(Cell::new(false));
    glib::timeout_add_local(
        Duration::from_secs(3),
        glib::clone!(
            #[weak]
            window,
            #[weak]
            state,
            #[upgrade_or]
            glib::ControlFlow::Break,
            move || {
                if !window.is_visible() || !window.is_active() || pending.replace(true) {
                    return glib::ControlFlow::Continue;
                }
                let state = state.clone();
                let pending = pending.clone();
                glib::spawn_future_local(async move {
                    let found = gio::spawn_blocking(detect_process).await;
                    pending.set(false);
                    match found {
                        Ok(Ok(client)) => {
                            if let Some(client) = client
                                && state.running_client() != client
                            {
                                state.set_running_client(client);
                            }
                            if state.running() != client.is_some() {
                                state.set_running(client.is_some());
                                state.append_log(if client.is_some() {
                                    "Roblox process detected\n"
                                } else {
                                    "Roblox process closed\n"
                                });
                            }
                        }
                        Ok(Err(error)) => state.append_log(&format!(
                            "Process detection: {error}
"
                        )),
                        Err(_) => state.append_log(
                            "Process detector stopped unexpectedly
",
                        ),
                    }
                });
                glib::ControlFlow::Continue
            }
        ),
    );
}

fn detect_process() -> anyhow::Result<Option<Client>> {
    #[cfg(target_os = "windows")]
    {
        let output = crate::process::tasklist("IMAGENAME eq Roblox*")?;
        anyhow::ensure!(output.status.success(), "tasklist failed");
        return Ok(crate::process::client_in_tasklist(
            &String::from_utf8_lossy(&output.stdout),
        ));
    }
    #[cfg(target_os = "macos")]
    for (name, client) in [
        ("RobloxPlayer", Client::Player),
        ("RobloxStudio", Client::Studio),
    ] {
        match Command::new("pgrep")
            .args(["-x", name])
            .stdout(std::process::Stdio::null())
            .status()?
            .code()
        {
            Some(0) => return Ok(Some(client)),
            Some(1) => (),
            _ => anyhow::bail!("pgrep failed"),
        }
    }
    #[cfg(target_os = "macos")]
    Ok(None)
}
