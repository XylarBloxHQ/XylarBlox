mod background;
mod bloxstrap_rpc;
#[path = "windows/cache.rs"]
mod cache;
#[path = "windows/checkup.rs"]
mod checkup;
#[path = "windows/client_settings.rs"]
mod client_settings;
#[path = "windows/compression.rs"]
mod compression;
mod cores;
mod diagnostics;
mod discord_ipc;
mod discord_presence;
mod fast_flag_allowlist;
mod file_removal;
mod game_activity;
mod game_details;
#[path = "windows/game_shortcut.rs"]
mod game_shortcut;
#[path = "windows/gpu_preference.rs"]
mod gpu_preference;
#[path = "windows/handlers.rs"]
mod handlers;
#[path = "windows/installations.rs"]
mod installations;
mod installed_settings;
mod launch_request;
mod live_log;
mod log_buffer;
mod mods;
#[path = "windows/notifications.rs"]
mod notifications;
#[path = "windows/notify_icon.rs"]
pub mod notify_icon;
mod paths;
#[path = "windows/player_log.rs"]
mod player_log;
#[path = "windows/power_plan.rs"]
mod power_plan;
#[path = "windows/process.rs"]
mod process;
#[path = "windows/process_tuning.rs"]
mod process_tuning;
#[path = "windows/registry.rs"]
mod registry;
mod req_agent;
#[path = "windows/roblox.rs"]
mod roblox;
mod server_history;
mod server_location;
#[path = "windows/session.rs"]
mod session;
#[path = "windows/shell.rs"]
mod shell;
#[path = "windows/text.rs"]
pub mod text;
#[path = "windows/tuning.rs"]
mod tuning;
#[path = "windows/updates.rs"]
mod updates;

pub use background::cancel_task;
pub use cache::clear as clear_roblox_cache;
pub use checkup::Suggestion;
pub use diagnostics::{
    collect_for_command_line as collect_diagnostics,
    collect_in_background as collect_diagnostics_in_background,
    default_directory as diagnostics_directory, hardware_report,
};
pub use fast_flag_allowlist::is_ignored as flag_is_ignored;
pub use handlers::{Handler, is_enabled as handler_is_enabled};
pub use installed_settings::{change_roblox_setting, reload_roblox_settings};
pub use launch_request::{LaunchRequest, StudioTarget};
pub use mods::{disabled_units as disabled_mods, enable_unit as enable_mod, folder as mods_folder};
pub use server_history::{
    forget_all as forget_server_history, forget_game, set_pinned as set_game_pinned,
};
pub use session::{leave, stop};
pub use updates::{check as check_for_updates, open_release_page as install_update};

pub const ROBLOX_ENDS_WITH_XYLARBLOX: bool = false;

use crate::localization::{tr, tr_format};
use crate::state::{AppState, Client};
use background::run_task;
use notifications::notify;
use process_tuning::PriorityClass;
use roblox::data_directory as roblox_data_directory;
use std::ffi::OsString;
use tuning::Tuning;

const DOWNLOAD_PAGE: &str = "https://www.roblox.com/download";
const STUDIO_DOWNLOAD_PAGE: &str = "https://create.roblox.com/docs/studio/setup";

pub fn initialize(state: &AppState) {
    refresh(state);
    server_history::initialize(state);
    game_activity::notify_of_events(
        state,
        vec![
            Box::new(discord_presence::follower(state)),
            Box::new(server_history::follow_game),
            Box::new(server_location::follow_game),
        ],
    );
    fast_flag_allowlist::initialize();
    tuning::initialize(state);
    session::initialize(state);
    updates::check(state);
    cache::remove_old_logs_quietly(state);
    state.connect_clear_old_logs_notify(cache::remove_old_logs_quietly);
}

pub fn refresh(state: &AppState) {
    let player = roblox::installed_version(Client::Player);
    state.set_roblox_installed(player.is_some());
    state.set_roblox_version(player.unwrap_or_default());
    let studio = roblox::installed_version(Client::Studio);
    state.set_studio_installed(studio.is_some());
    state.set_studio_version(studio.unwrap_or_default());
    reload_roblox_settings(state);
}

pub fn install(state: &AppState, client: Client) {
    let page = match client {
        Client::Player => DOWNLOAD_PAGE,
        Client::Studio => STUDIO_DOWNLOAD_PAGE,
    };
    if let Err(error) = shell::open_uri(page) {
        state.report_error(&format!("{error:#}"));
    }
}

pub fn play(state: &AppState) {
    start(state, Client::Player, Vec::new());
}

pub fn launch(state: &AppState, request: LaunchRequest) {
    match request {
        LaunchRequest::Roblox { link: None } => play(state),
        LaunchRequest::Roblox { link: Some(link) } => open_link(state, link),
        LaunchRequest::Studio(target) => open_studio(state, target),
    }
}

pub fn running_roblox_takes(state: &AppState, request: &LaunchRequest) -> bool {
    request.link().is_some() && state.is_running(request.client())
}

pub fn hand_to_running_roblox(state: &AppState, request: &LaunchRequest) -> bool {
    let client = request.client();
    let Some(link) = request.link().filter(|_| state.is_running(client)) else {
        return false;
    };
    if let Err(error) = roblox::start(client, &[link.into()], session::priority_at_start()) {
        state.report_error(&format!("{error:#}"));
    }
    true
}

pub fn join_game(state: &AppState, place_id: u64) {
    open_link(state, format!("roblox://placeId={place_id}"));
}

pub fn rejoin_server(state: &AppState, place_id: u64, job_id: &str) {
    open_link(
        state,
        format!("roblox://placeId={place_id}&gameInstanceId={job_id}"),
    );
}

pub fn open_link(state: &AppState, link: String) {
    start(state, Client::Player, vec![link.into()]);
}

pub fn open_studio(state: &AppState, target: StudioTarget) {
    let arguments = match target {
        StudioTarget::StartPage => Vec::new(),
        StudioTarget::Link(link) => vec![link.into()],
        StudioTarget::PlaceFile(file) => vec![
            "-task".into(),
            "EditFile".into(),
            "-localPlaceFile".into(),
            file.into(),
        ],
    };
    start(state, Client::Studio, arguments);
}

fn start(state: &AppState, client: Client, arguments: Vec<OsString>) {
    if state.busy() || state.is_running(client) {
        return;
    }
    if !state.is_installed(client) {
        install(state, client);
        return;
    }
    let tuning = Tuning::wanted_by(state);
    let mod_settings = mods::ModSettings::of(state);
    let priority = match client {
        Client::Player => session::priority_at_start(),
        Client::Studio => PriorityClass::Normal,
    };

    run_task(
        state,
        move |progress| {
            progress.step(tr_format!("Preparing {app}", app = client.name()));
            let mut prepared = tuning.apply();
            if client == Client::Player {
                progress.step(tr("Putting mods in place"));
                prepared = prepared.and(mods::prepare(&mod_settings));
            }
            roblox::start(client, &arguments, priority)?;
            Ok(prepared)
        },
        move |state, prepared| {
            session::expect(state, client);
            if let Err(error) = prepared {
                state.report_error(&format!(
                    "Roblox starts without some of your settings: {error:#}"
                ));
            }
        },
    );
}

pub fn looks_for_updates() -> bool {
    true
}

pub fn log_without_secrets(state: &AppState) -> String {
    diagnostics::redact(&state.log())
}

pub fn set_handler_enabled(state: &AppState, handler: Handler, enabled: bool) {
    if let Err(error) = handlers::set_enabled(handler, enabled) {
        state.report_error(&format!("{error:#}"));
    }
}

pub fn add_game_shortcut(state: &AppState, place_id: u64, title: &str) -> bool {
    match game_shortcut::add_to_desktop(place_id, title) {
        Ok(_) => true,
        Err(error) => {
            state.report_error(&format!("{error:#}"));
            false
        }
    }
}

pub fn suggestions_for_windows() -> Vec<Suggestion> {
    checkup::suggestions(&checkup::look_around())
}

pub fn open_windows_settings(state: &AppState, page: &str) {
    if let Err(error) = shell::open_uri(page) {
        state.report_error(&format!("{error:#}"));
    }
}

fn ensure_player_closed() -> anyhow::Result<()> {
    let player_is_open = process::running_clients()?
        .iter()
        .any(|running| running.client == Client::Player);
    anyhow::ensure!(
        !player_is_open,
        "Close Roblox before you change its settings. It can also be waiting next to the clock."
    );
    Ok(())
}
