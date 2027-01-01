mod installed_settings;

pub use installed_settings::{change_roblox_setting, reload_roblox_settings};

use crate::localization::tr;
use crate::state::{AppState, Client};
use gtk::{gio, glib};
use std::path::PathBuf;
use std::process::Command;

fn roblox_data_directory() -> Option<PathBuf> {
    Some(glib::home_dir().join("Library/Roblox"))
}

fn ensure_player_closed() -> anyhow::Result<()> {
    anyhow::ensure!(
        detect_process()? != Some(Client::Player),
        "Close Roblox Player before saving its settings."
    );
    Ok(())
}

pub fn open(state: &AppState, client: Client) {
    let state = state.clone();
    glib::spawn_future_local(async move {
        let result = gio::spawn_blocking(move || -> anyhow::Result<()> {
            let name = match client {
                Client::Player => "Roblox",
                Client::Studio => "RobloxStudio",
            };
            anyhow::ensure!(
                Command::new("open").args(["-a", name]).status()?.success(),
                "Install {name} first"
            );
            Ok(())
        })
        .await;
        if let Ok(Err(error)) = result {
            state.report_error(&format!("{error:#}"));
        }
    });
}

pub fn forget_server_history(state: &AppState) {
    save_server_history(state, state.server_history().with_only_pins());
}

pub fn forget_game(state: &AppState, place_id: u64) {
    save_server_history(state, state.server_history().without_game(place_id));
}

pub fn set_game_pinned(state: &AppState, place_id: u64, pinned: bool) {
    save_server_history(state, state.server_history().with_pinned(place_id, pinned));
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
        state.report_error(tr("Invalid server identifier"));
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
                            let was_running = state.running();
                            for each in Client::ALL {
                                if state.is_running(each) != (client == Some(each)) {
                                    state.set_client_running(each, client == Some(each));
                                }
                            }
                            if was_running != client.is_some() {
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
    Ok(None)
}
