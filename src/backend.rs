mod account;
mod account_identity;
mod accounts;
mod after_playing;
mod android;
mod background;
mod blocked_hosts;
mod bloxstrap_rpc;
mod butter_access;
mod cache;
mod captures;
mod controller_access;
mod controllers;
mod core_dumps;
mod core_pinning;
mod cores;
mod cpu_limit;
mod data_folders;
mod desktop_entries;
mod destination;
mod diagnostics;
mod discord_access;
mod discord_ipc;
mod discord_presence;
mod download;
mod fast_flag_allowlist;
mod fast_flags;
mod file_isolation;
mod file_removal;
mod flatpak_override;
mod game_activity;
mod game_details;
mod game_icon;
mod game_mode;
mod gamescope;
mod gpus;
mod handlers;
mod implicit_layer;
mod integrity;
mod launch;
mod launch_request;
mod live_log;
mod log_buffer;
mod maintenance;
mod mangohud;
mod memory_limit;
mod mime_defaults;
mod mods;
mod neural_rendering;
mod paths;
mod performance;
mod power_profile;
mod prefix;
mod privacy_limits;
mod release_channel;
mod req_agent;
mod return_to_menu;
mod roblox;
mod roblox_settings;
mod roblox_watch;
pub mod roblox_web;
mod rosemary_features;
mod runners;
mod server_history;
mod server_location;
mod session_report;
mod session_vault;
mod settings_backup;
pub use settings_backup::{export_settings, import_settings};
mod side_windows;
mod sign_in_watch;
mod steamvr;
mod studio_mcp;
mod touchpad;
mod touchpad_scroll;
pub mod transfer;
mod unpack;
mod updater;
pub mod video_themes;
mod vkintox;
mod vpn_guard;
mod vr;
mod vr_access;
mod web_window;
#[cfg(target_os = "linux")]
mod window_borders;
mod xylarblox_rosemary;
mod yx;

use crate::localization::{tr, tr_format};
#[cfg(test)]
#[path = "backend/windows/checkup.rs"]
mod windows_checkup;
#[cfg(test)]
#[path = "backend/windows/client_settings.rs"]
mod windows_client_settings;
#[cfg(test)]
#[path = "backend/windows/gpu_preference.rs"]
mod windows_gpu_preference;
#[cfg(test)]
#[path = "backend/windows/installations.rs"]
mod windows_installations;
#[cfg(test)]
#[path = "backend/windows/player_log.rs"]
mod windows_player_log;
#[cfg(test)]
#[path = "backend/windows/process_tuning.rs"]
mod windows_process_tuning;

pub use android::{
    PRIVACY_PROPERTIES_IT_IGNORES as PRIVACY_PROPERTIES_ANDROID_IGNORES,
    installed_engine_version as installed_android_engine_version,
    installed_roblox_version as installed_android_roblox_version,
    privacy_options_it_ignores as privacy_options_android_ignores, supports_android_gamemode_guard,
};
pub use background::cancel_task;
pub use blocked_hosts::hosts_in as blockable_hosts_in;
pub use butter_access::missing as missing_butter_access;
pub use captures::newest as newest_captures;
pub use controller_access::{
    command_to_change as controller_access_command, is_granted as controller_access_is_granted,
};
pub use controllers::{
    WIDEST_DEADZONE, connected as connected_controllers,
    deadzone_is_supported as controller_deadzone_is_supported,
};
pub use desktop_entries::{GameShortcut, Shortcut};
pub use diagnostics::{
    collect_for_command_line as collect_diagnostics,
    collect_in_background as collect_diagnostics_in_background,
    default_directory as diagnostics_directory, hardware_report,
};
pub use discord_access::{MissingDiscordAccess, missing as missing_discord_access};
pub use file_isolation::is_available as file_isolation_is_available;
pub use game_mode::{
    check_installed as check_game_mode_installed, install_command as game_mode_install_command,
};
pub use gamescope::{
    extra_options_problem as gamescope_options_problem,
    has_custom_effect as gamescope_has_custom_effect, is_installed as gamescope_is_installed,
    needs_the_tearing_backend_to_scroll as gamescope_needs_the_tearing_backend_to_scroll,
    screen_size,
};
pub use handlers::Handler;
pub use launch::{launch_wrapper_problem, renderer_for};
pub use launch_request::{LaunchRequest, StudioTarget};
pub use maintenance::{
    Build, fixed as runtime_fixed, install_build, list_builds, managed as runtime_managed,
    repair_runtime,
};
pub use mods::android_overlay_folder;
pub use mods::{disabled_units as disabled_mods, enable_unit as enable_mod, folder as mods_folder};
pub use neural_rendering::{
    PROJECT_PAGE as NEURAL_RENDERING_PAGE, Readiness as NeuralRenderingReadiness,
    readiness as neural_rendering_readiness,
};
pub use performance::BoostEffect;
pub use studio_mcp::{
    AiTool, ConnectionStatus as AiToolStatus, Readiness as StudioMcpReadiness,
    become_the_server as serve_studio_mcp, readiness as studio_mcp_readiness,
    settings_for_other_tools as studio_mcp_settings,
};
pub use vkintox::{
    is_installed as vkintox_is_installed, own_configuration_file as vkintox_configuration_file,
};
pub use vr_access::missing as missing_vr_access;

pub const ROBLOX_ENDS_WITH_XYLARBLOX: bool = true;

use crate::state::{
    AppState, Client, RobloxSetting, Runtime, SAME_RUNNER_AS_PLAYER, SettingValue,
    XYLARBLOX_PREFIX, XYLARBLOX_RUNNER,
};
use crate::utils::is_executable_file;
use background::{Progress, run_quietly, run_task};
use destination::Destination;
use gtk::prelude::*;
use runners::Runner;
use std::path::{Path, PathBuf};

const ROBLOX_FONTS_INSIDE_APP: &str = "Contents/Resources/content/fonts";
const PROPERTIES_THAT_DECIDE_SELECTED_RUNNER: [&str; 2] = ["runner", "custom-runner-path"];

pub fn initialize(state: &AppState) {
    state.connect_properties_notify(
        &PROPERTIES_THAT_DECIDE_SELECTED_RUNNER,
        refresh_selected_runner_status,
    );
    state.connect_notify_local(Some("prefix"), |state, _| {
        account::refresh(state);
        roblox_settings::refresh(state);
    });
    state.connect_notify_local(Some("environment-variables"), |state, _| {
        roblox_settings::refresh(state)
    });
    state.connect_notify_local(Some("runtime"), |state, _| refresh(state));
    roblox_web::images::follow_game(state);
    state.connect_running_notify(|state| {
        if !state.running() {
            state.set_next_account("");
            account_identity::identify(state);
        }
    });
    video_themes::follow(state);
    updater::initialize(state);
    fast_flag_allowlist::initialize();
    fast_flags::initialize(state);
    server_history::initialize(state);
    data_folders::initialize(state);
    session_vault::initialize(state);
    roblox_watch::initialize(state);
    cache::remove_old_logs_quietly(state);
    state.connect_notify_local(Some("clear-old-logs"), |state, _| {
        cache::remove_old_logs_quietly(state)
    });
    game_activity::notify_of_events(
        state,
        vec![
            Box::new(discord_presence::follower(state)),
            Box::new(server_history::follow_game),
            Box::new(server_location::follow_game),
            Box::new(return_to_menu::follower(state)),
        ],
    );
    gpus::list_once_the_window_is_drawn(state);
    refresh(state);
    refresh_desktop_entries();
    account_identity::identify(state);
    if state.first_launch() {
        prefer_an_installed_runner(state);
    }
}

pub fn refresh(state: &AppState) {
    let runners = runners::discover(&state.custom_runner_path());
    state.set_available_runners(
        runners
            .iter()
            .map(|runner| runner.name.clone())
            .collect::<Vec<_>>(),
    );
    state.set_darwin_base_installed(prefix::has_darwin_base(&paths::xylarblox_prefix_directory()));
    xylarblox_rosemary::forget_installed_update(state);
    refresh_selected_runner_status(state);

    let installed_roblox = match state.runtime() {
        Runtime::Rosemary => {
            roblox::installed_release(Client::Player).map(|release| release.version)
        }
        Runtime::Android => android::installed_roblox_version(),
        Runtime::Yx => yx::installed()
            .then(|| roblox::installed_release(Client::Player))
            .flatten()
            .map(|release| release.version),
    };
    state.set_roblox_installed(installed_roblox.is_some());
    state.set_roblox_version(installed_roblox.unwrap_or_default());
    state.set_android_engine_version(android::installed_engine_version().unwrap_or_default());

    let installed_studio = roblox::installed_release(Client::Studio);
    state.set_studio_installed(installed_studio.is_some());
    state.set_studio_version(
        installed_studio
            .map(|release| release.version)
            .unwrap_or_default(),
    );

    account::refresh(state);
    roblox_settings::refresh(state);
}

fn look_for_newer_darwin_base(state: &AppState, installed_runner: Option<Runner>) {
    let (Some(runner), Some(prefix_directory)) = (installed_runner, updatable_prefix(state)) else {
        state.set_newer_darwin_base("");
        return;
    };

    let state = state.clone();
    run_quietly(
        move || prefix::newer_darwin_base(&runner.executable, &prefix_directory),
        move |newer_release| match newer_release {
            Ok(newer_release) => state.set_newer_darwin_base(newer_release.unwrap_or_default()),
            Err(error) => eprintln!("Couldn't check for a newer Darwin base: {error:#}"),
        },
    );
}

fn updatable_prefix(state: &AppState) -> Option<PathBuf> {
    (state.prefix() == XYLARBLOX_PREFIX && state.darwin_base_installed())
        .then(paths::xylarblox_prefix_directory)
}

fn update_darwin_base_before_launch(
    rosemary: &Path,
    prefix_directory: Option<&Path>,
    progress: &Progress,
) {
    let Some(prefix_directory) = prefix_directory else {
        return;
    };
    if let Err(error) = prefix::update_darwin_base_if_outdated(rosemary, prefix_directory, progress)
    {
        eprintln!("Couldn't update the Darwin base, launching with the current one: {error:#}");
    }
}

pub fn install(state: &AppState, client: Client) {
    if state.busy() {
        return;
    }
    if cfg!(target_os = "linux") && state.runtime() == Runtime::Yx && client == Client::Studio {
        state.report_error(tr(
            "Roblox Studio is not available with yx in XylarBlox yet.",
        ));
        return;
    }
    if state.runtime() == Runtime::Yx && client == Client::Player {
        yx::install(state);
        return;
    }
    if plays_on_android(state) && client == Client::Player {
        android::install(state);
        return;
    }

    let runner = selected_runner(state);
    let should_install_xylarblox_rosemary = runner
        .as_ref()
        .is_some_and(|runner| runner.is_xylarblox() && !runner.is_installed());
    let installed_rosemary = runner
        .filter(Runner::is_installed)
        .map(|runner| runner.executable);
    let xylarblox_prefix_needs_darwin_base =
        state.prefix() == XYLARBLOX_PREFIX && !state.darwin_base_installed();
    let client_is_missing = !state.is_installed(client);

    run_task(
        state,
        move |progress| {
            let rosemary = if should_install_xylarblox_rosemary {
                xylarblox_rosemary::install(progress)?;
                Some(xylarblox_rosemary::executable())
            } else {
                installed_rosemary
            };

            if let Some(rosemary) = rosemary.filter(|_| xylarblox_prefix_needs_darwin_base) {
                progress.step(tr("Preparing the prefix"));
                prefix::install_darwin_base(&rosemary, &paths::xylarblox_prefix_directory())?;
            }

            if client_is_missing {
                progress.step(tr_format!(
                    "Looking up the newest {app} release",
                    app = client.name()
                ));
                let latest = roblox::latest_release(client)?;
                roblox::install(client, &latest, progress)?;
            }

            Ok(())
        },
        |state, ()| refresh(state),
    );
}

fn plays_on_android(state: &AppState) -> bool {
    state.runtime() == Runtime::Android
}

pub fn install_android(state: &AppState) {
    android::install(state);
}

pub fn check_for_android_update(state: &AppState) {
    android::check_for_update(state);
}

pub fn remove_android(state: &AppState) {
    android::remove(state);
}

pub fn install_rosemary(state: &AppState) {
    if state.busy() {
        return;
    }

    run_task(state, xylarblox_rosemary::install, |state, ()| {
        refresh(state);
        state.set_runner(XYLARBLOX_RUNNER);
        xylarblox_rosemary::look_for_update(state);
    });
}

fn update_xylarblox_rosemary_before_launch(runner: &Runner, progress: &Progress) {
    if !runner.is_xylarblox() {
        return;
    }
    if let Err(error) = xylarblox_rosemary::update_before_launch(progress) {
        eprintln!("Couldn't update Rosemary, launching with the current one: {error:#}");
    }
}

pub fn install_darwin_base(state: &AppState) {
    run_prefix_task(state, "Adding the Darwin base", prefix::install_darwin_base);
}

pub fn repair_prefix(state: &AppState) {
    run_prefix_task(state, "Fixing the prefix", prefix::repair);
}

pub fn update_xylarblox_rosemary(state: &AppState) {
    if state.busy() || state.running() {
        return;
    }
    let Some(release) = xylarblox_rosemary::available_update() else {
        return;
    };

    run_task(
        state,
        move |progress| xylarblox_rosemary::update(&release, progress),
        |state, ()| refresh(state),
    );
}

pub fn rosemary_is_compiled_on_this_computer() -> bool {
    xylarblox_rosemary::is_compiled_on_this_computer()
}

pub fn roblox_font_files() -> Vec<PathBuf> {
    let fonts = roblox::app_path(Client::Player).join(ROBLOX_FONTS_INSIDE_APP);
    ["Regular", "Medium", "Bold", "ExtraBold"]
        .iter()
        .map(|weight| fonts.join(format!("BuilderSans-{weight}.otf")))
        .filter(|font| font.is_file())
        .collect()
}

pub fn runtime_record(runtime: Runtime) -> Option<String> {
    match runtime {
        Runtime::Rosemary => xylarblox_rosemary::recorded_version(),
        Runtime::Android => android::engine::recorded(),
        Runtime::Yx => None,
    }
}

pub fn installed_xylarblox_rosemary_version() -> Option<String> {
    xylarblox_rosemary::installed_version()
}

pub fn update_darwin_base(state: &AppState) {
    run_prefix_task(
        state,
        "Refreshing the Darwin base",
        prefix::update_darwin_base,
    );
}

pub fn play(state: &AppState) {
    if state.custom_ui() && state.roblox_installed() && state.runtime() == Runtime::Rosemary {
        state.set_roblox_menu_open(true);
    } else {
        open_roblox(state);
    }
}

pub fn open_roblox(state: &AppState) {
    start_playing(state, Destination::RobloxApp);
}

pub fn sign_in_to_roblox(state: &AppState) {
    if state.busy() || state.is_running(Client::Player) {
        return;
    }
    state.set_roblox_people_problem("");
    open_roblox(state);
    if state.runtime() != Runtime::Yx {
        sign_in_watch::close_roblox_once_signed_in(state);
    }
}

pub fn update_yx_runtime(state: &AppState) {
    yx::update(state);
}

pub fn launch(state: &AppState, request: LaunchRequest) {
    match request {
        LaunchRequest::Roblox { link: None } => play(state),
        LaunchRequest::Roblox { link: Some(link) } => start_playing(state, Destination::Link(link)),
        LaunchRequest::Studio(target) => open_studio(state, target),
    }
}

fn runs_on_rosemary(state: &AppState, client: Client) -> bool {
    client == Client::Studio || state.runtime() == Runtime::Rosemary
}

pub fn running_roblox_takes(state: &AppState, request: &LaunchRequest) -> bool {
    request.sign_in_link().is_some()
        && state.is_running(request.client())
        && (runs_on_rosemary(state, request.client())
            || has_multiple_player_windows(state, request))
}

pub fn hand_to_running_roblox(state: &AppState, request: &LaunchRequest) -> bool {
    let client = request.client();
    if request.sign_in_link().is_some() && has_multiple_player_windows(state, request) {
        state.report_error(tr(
            "Finish signing in inside the Roblox window while multiple profiles are open.",
        ));
        return true;
    }
    let Some(link) = request
        .sign_in_link()
        .filter(|_| state.is_running(client) && runs_on_rosemary(state, client))
    else {
        return false;
    };
    if let Err(error) = launch::hand_to_running_roblox(client, link) {
        state.report_error(&format!("{error:#}"));
    }
    true
}

fn has_multiple_player_windows(state: &AppState, request: &LaunchRequest) -> bool {
    request.client() == Client::Player && !state.accounts_playing_beside().is_empty()
}

pub fn join_game(state: &AppState, place_id: u64) {
    start_playing(state, Destination::AnyServer { place_id });
}

pub fn rejoin_server(state: &AppState, place_id: u64, job_id: &str) {
    start_playing(
        state,
        Destination::Server {
            place_id,
            job_id: job_id.to_owned(),
        },
    );
}

pub fn open_link(state: &AppState, link: String) {
    start_playing(state, Destination::Link(link));
}

pub use roblox_settings::pending_frame_rate;

pub fn reload_roblox_settings(state: &AppState) {
    roblox_settings::refresh(state);
}

pub fn change_roblox_setting(state: &AppState, setting: RobloxSetting, value: SettingValue) {
    roblox_settings::change(state, setting, value);
}

pub fn flag_is_ignored(name: &str) -> bool {
    fast_flag_allowlist::is_ignored(name)
}

pub fn check_for_updates(state: &AppState) {
    updater::check(state);
}

pub fn install_update(state: &AppState) {
    updater::install(state);
}

pub fn looks_for_updates() -> bool {
    updater::looks_for_updates()
}

pub fn restart_into_settings(state: &AppState) {
    updater::restart_into_settings(state);
}

pub fn sign_out(state: &AppState) {
    account::sign_out(state);
}

pub fn account_names(state: &AppState) -> Vec<String> {
    accounts::names(state)
}

pub fn current_account(state: &AppState) -> String {
    accounts::current(state)
}

pub fn account_username(state: &AppState, profile: &str) -> Option<String> {
    accounts::username(state, profile)
}

pub fn set_account_username(state: &AppState, profile: &str, username: &str) {
    accounts::set_username(state, profile, username);
}

pub fn identify_current_account(state: &AppState) {
    account_identity::identify(state);
}

pub fn sign_in_to_profile(state: &AppState) {
    if state.busy() || state.running() {
        return;
    }
    open_roblox(state);
    account_identity::watch_sign_in(state);
}

pub fn add_account(state: &AppState, name: &str) {
    accounts::add(state, name);
}

pub fn switch_account(state: &AppState, name: &str) {
    accounts::switch_to(state, name);
}

pub fn remove_current_account(state: &AppState) {
    accounts::remove_current(state);
}

pub fn accounts_beside(state: &AppState) -> Vec<String> {
    let current = accounts::current(state);
    accounts::names(state)
        .into_iter()
        .filter(|name| *name != current)
        .collect()
}

pub fn can_play_beside(state: &AppState) -> bool {
    side_windows::can_open(state)
}

pub fn play_beside(state: &AppState, account: &str) {
    side_windows::open(state, account);
}

pub fn stop_playing_beside(account: &str) {
    side_windows::close(account);
}

pub fn clear_roblox_cache(state: &AppState, when_finished: impl FnOnce(u64) + 'static) {
    cache::clear(state, when_finished);
}

pub fn forget_server_history(state: &AppState) {
    server_history::forget_all(state);
}

pub fn forget_game(state: &AppState, place_id: u64) {
    server_history::forget_game(state, place_id);
}

pub fn set_game_pinned(state: &AppState, place_id: u64, pinned: bool) {
    server_history::set_pinned(state, place_id, pinned);
}

pub fn analyze_session(state: &AppState) -> &'static str {
    session_report::diagnosis(&state.log()).unwrap_or_else(|| tr("No known error in this session."))
}

pub fn log_without_secrets(state: &AppState) -> String {
    diagnostics::redact(&state.log())
}

fn start_playing(state: &AppState, destination: Destination) {
    if state.busy() || state.is_running(Client::Player) {
        return;
    }
    if state.runtime() == Runtime::Yx {
        yx::start_playing(state, destination);
        return;
    }
    if plays_on_android(state) {
        android::start_playing(state, destination);
        return;
    }
    let Some(runner) = selected_runner(state) else {
        state.report_error(tr(
            "Your runner is missing. Pick a different one in Settings.",
        ));
        return;
    };
    let may_change_shared_files = !state.running();
    let auto_repair = may_change_shared_files && state.automatic_repair() && runner.is_xylarblox();
    let should_install_xylarblox_rosemary = runner.is_xylarblox() && !runner.is_installed();
    let installed = roblox::installed_release(Client::Player);
    let vr_settings = vr::VrSettings::wanted_by(state);
    let mod_settings = mods::ModSettings::of(state);
    let prefix_to_update = updatable_prefix(state).filter(|_| may_change_shared_files);

    run_task(
        state,
        move |progress| {
            let update_check = roblox::start_update_check(Client::Player, installed.as_ref());
            if auto_repair {
                maintenance::repair_before_launch(Runtime::Rosemary, progress)?;
            }
            if should_install_xylarblox_rosemary
                && xylarblox_rosemary::installed_version().is_none()
            {
                xylarblox_rosemary::install(progress)?;
            }
            if may_change_shared_files {
                update_xylarblox_rosemary_before_launch(&runner, progress);
            }
            progress.ensure_not_cancelled()?;
            let runner = runner.with_current_executable();
            let rosemary = runner.executable.clone();

            update_darwin_base_before_launch(&rosemary, prefix_to_update.as_deref(), progress);
            roblox::install_or_update(Client::Player, installed.as_ref(), update_check, progress)?;
            progress.step(tr("Putting mods in place"));
            mods::prepare(&mod_settings)?;
            let vr_session = vr_settings.map(|settings| vr::prepare(settings, &rosemary));
            progress.ensure_not_cancelled()?;
            Ok((destination.into_uri(), vr_session, runner))
        },
        move |state, (uri, vr_session, runner)| {
            refresh(state);
            if let Err(error) =
                launch::start_roblox(state, &runner, uri.as_deref(), vr_session.as_ref())
            {
                state.report_error(&format!("{error:#}"));
            }
        },
    );
}

pub fn open_studio(state: &AppState, target: StudioTarget) {
    if state.busy() || state.is_running(Client::Studio) {
        return;
    }
    if cfg!(target_os = "linux") && state.runtime() == Runtime::Yx {
        state.report_error(tr(
            "Roblox Studio is not available with yx in XylarBlox yet.",
        ));
        return;
    }
    let Some(runner) = studio_runner(state) else {
        state.report_error(tr(
            "The Studio runner is missing. Pick a different one in Settings.",
        ));
        return;
    };
    let may_change_shared_files = !state.running();
    let auto_repair = may_change_shared_files && state.automatic_repair() && runner.is_xylarblox();
    let should_install_xylarblox_rosemary = runner.is_xylarblox() && !runner.is_installed();
    let installed = roblox::installed_release(Client::Studio);
    let prefix_to_update = updatable_prefix(state).filter(|_| may_change_shared_files);

    run_task(
        state,
        move |progress| {
            let update_check = roblox::start_update_check(Client::Studio, installed.as_ref());
            if auto_repair {
                maintenance::repair_before_launch(Runtime::Rosemary, progress)?;
            }
            if should_install_xylarblox_rosemary
                && xylarblox_rosemary::installed_version().is_none()
            {
                xylarblox_rosemary::install(progress)?;
            }
            if may_change_shared_files {
                update_xylarblox_rosemary_before_launch(&runner, progress);
            }
            progress.ensure_not_cancelled()?;
            let runner = runner.with_current_executable();
            update_darwin_base_before_launch(
                &runner.executable,
                prefix_to_update.as_deref(),
                progress,
            );
            roblox::install_or_update(Client::Studio, installed.as_ref(), update_check, progress)?;
            progress.ensure_not_cancelled()?;
            Ok(runner)
        },
        move |state, runner| {
            refresh(state);
            if let Err(error) = launch::start_studio(state, &runner, &target) {
                state.report_error(&format!("{error:#}"));
            }
        },
    );
}

pub fn has_shortcut(shortcut: Shortcut) -> bool {
    shortcut.entry().exists()
}

pub fn add_shortcut(state: &AppState, shortcut: Shortcut) {
    if let Err(error) = shortcut.entry().add() {
        state.report_error(&format!("{error:#}"));
    }
}

pub fn remove_shortcut(state: &AppState, shortcut: Shortcut) {
    if let Err(error) = shortcut.entry().remove() {
        state.report_error(&format!("{error:#}"));
    }
}

pub fn has_game_shortcut(place_id: u64) -> bool {
    GameShortcut::exists_for(place_id)
}

pub fn game_shortcuts() -> Vec<GameShortcut> {
    GameShortcut::all()
}

pub fn add_game_shortcut(state: &AppState, shortcut: GameShortcut) {
    if let Err(error) = shortcut.entry().add() {
        state.report_error(&format!("{error:#}"));
        return;
    }
    let place_id = shortcut.place_id;
    run_quietly(
        move || game_icon::save(place_id),
        move |saved| {
            let shown = saved.and_then(|()| shortcut.entry().refresh());
            if let Err(error) = shown {
                eprintln!("The shortcut keeps Roblox's icon: {error:#}");
            }
        },
    );
}

pub fn remove_game_shortcut(state: &AppState, shortcut: &GameShortcut) {
    if let Err(error) = shortcut.entry().remove() {
        state.report_error(&format!("{error:#}"));
    }
}

pub fn handler_is_enabled(handler: Handler) -> bool {
    handlers::is_enabled(handler)
}

pub fn set_handler_enabled(state: &AppState, handler: Handler, enabled: bool) {
    let result = if enabled {
        handlers::enable(handler)
    } else {
        handlers::disable(handler)
    };
    if let Err(error) = result {
        state.report_error(&format!("{error:#}"));
    }
}

pub fn look_up_ai_tool(tool: AiTool, when_known: impl FnOnce(AiToolStatus) + 'static) {
    run_quietly(
        move || Ok(tool.status()),
        move |status| when_known(status.unwrap_or(AiToolStatus::NotInstalled)),
    );
}

pub fn change_ai_tool(
    state: &AppState,
    tool: AiTool,
    connects: bool,
    when_finished: impl FnOnce() + 'static,
) {
    let state = state.clone();
    run_quietly(
        move || {
            if connects {
                tool.connect()
            } else {
                tool.disconnect()
            }
        },
        move |changed| {
            if let Err(error) = changed {
                state.report_error(&format!("{error:#}"));
            }
            when_finished();
        },
    );
}

pub fn boost_effect(state: &AppState) -> BoostEffect {
    match state.runtime() {
        Runtime::Rosemary => launch::tuning(state).boost_effect(),
        Runtime::Android | Runtime::Yx => BoostEffect::ShaderCacheOnly,
    }
}

pub fn web_window_is_installed() -> bool {
    web_window::is_installed()
}

pub fn mangohud_is_installed() -> bool {
    mangohud::is_installed()
}

pub fn stop(state: &AppState, client: Client) {
    if state.is_running(client) && !state.is_stopping(client) {
        state.set_client_stopping(client, true);
        launch::stop_roblox(client);
        if client == Client::Player {
            side_windows::close_all();
        }
    }
}

pub fn use_custom_runner(state: &AppState, executable: &Path) {
    if !is_executable_file(executable) {
        state.report_error(&format!(
            "{} can't act as a runner because it isn't executable.",
            executable.display()
        ));
        return;
    }

    state.set_custom_runner_path(executable.display().to_string());
    refresh(state);
    state.set_runner(runners::custom_runner_name(executable));
}

fn refresh_selected_runner_status(state: &AppState) {
    let installed_runner = selected_runner(state).filter(Runner::is_installed);
    state.set_rosemary_installed(installed_runner.is_some());
    refresh_vr_status(state, installed_runner.as_ref());
    look_for_newer_darwin_base(state, installed_runner);
}

fn refresh_vr_status(state: &AppState, installed_runner: Option<&Runner>) {
    let rosemary = installed_runner.map(|runner| runner.executable.clone());
    let checked_rosemary = rosemary.clone();
    let state = state.clone();
    run_quietly(
        move || Ok(vr::status(rosemary.as_deref())),
        move |status| match status {
            Ok(status) => {
                let selected_rosemary = selected_runner(&state)
                    .filter(Runner::is_installed)
                    .map(|runner| runner.executable);
                if selected_rosemary == checked_rosemary {
                    state.set_vr_status(status);
                }
            }
            Err(error) => eprintln!("Couldn't check whether VR is available: {error:#}"),
        },
    );
}

fn prefer_an_installed_runner(state: &AppState) {
    let xylarblox_rosemary_is_missing = !xylarblox_rosemary::executable().is_file();
    let other_installed_runner = runners::discover(&state.custom_runner_path())
        .into_iter()
        .find(|runner| !runner.is_xylarblox() && runner.is_installed());

    if xylarblox_rosemary_is_missing && let Some(runner) = other_installed_runner {
        state.set_runner(runner.name);
    }
}

fn refresh_desktop_entries() {
    let entries = Shortcut::ALL
        .map(Shortcut::entry)
        .into_iter()
        .chain(Handler::ALL.map(Handler::entry))
        .chain([handlers::studio_sign_in_entry()])
        .chain(
            GameShortcut::all()
                .into_iter()
                .map(|shortcut| shortcut.entry()),
        );
    for entry in entries {
        if let Err(error) = entry.refresh() {
            eprintln!("Couldn't update {}: {error:#}", entry.file_name);
        }
    }
}

fn selected_runner(state: &AppState) -> Option<Runner> {
    runners::find(&state.runner(), &state.custom_runner_path())
}

fn studio_runner(state: &AppState) -> Option<Runner> {
    match state.studio_runner().as_str() {
        SAME_RUNNER_AS_PLAYER => selected_runner(state),
        name => runners::find(name, &state.custom_runner_path()),
    }
}

fn run_prefix_task(
    state: &AppState,
    description: &'static str,
    action: fn(&Path, &Path) -> anyhow::Result<()>,
) {
    if state.busy() {
        return;
    }
    let Some(runner) = selected_runner(state).filter(Runner::is_installed) else {
        state.report_error(tr(
            "That runner isn't on this computer yet. Install it first.",
        ));
        return;
    };

    run_task(
        state,
        move |progress| {
            progress.step(description);
            action(&runner.executable, &paths::xylarblox_prefix_directory())
        },
        |state, ()| refresh(state),
    );
}
