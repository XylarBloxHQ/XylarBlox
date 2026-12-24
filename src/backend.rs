mod account;
mod background;
mod bloxstrap_rpc;
mod butter_access;
mod cache;
mod controller_access;
mod cpu_limit;
mod desktop_entries;
mod destination;
mod diagnostics;
mod discord_access;
mod discord_ipc;
mod discord_presence;
mod download;
mod fast_flag_allowlist;
mod fast_flags;
mod flatpak_override;
mod game_activity;
mod game_details;
mod gpus;
mod handlers;
mod launch;
mod launch_request;
mod live_log;
mod log_buffer;
mod mangohud;
mod mime_defaults;
mod mods;
mod paths;
mod performance;
mod prefix;
mod regions;
mod release_channel;
mod req_agent;
mod roblox;
mod roblox_settings;
mod runners;
mod server_history;
mod server_location;
mod steamvr;
mod telemetry;
mod updater;
mod vr;
mod vr_access;
mod web_window;
#[cfg(test)]
mod windows_performance;
mod xylarblox_rosemary;

pub use butter_access::missing as missing_butter_access;
pub use controller_access::{
    command_to_change as controller_access_command, is_granted as controller_access_is_granted,
};
pub use desktop_entries::Shortcut;
pub use discord_access::{MissingDiscordAccess, missing as missing_discord_access};
pub use handlers::Handler;
pub use launch::launch_wrapper_problem;
pub use launch_request::{LaunchRequest, StudioTarget};
pub use mods::{disabled_units as disabled_mods, enable_unit as enable_mod, folder as mods_folder};
pub use vr_access::missing as missing_vr_access;

pub const ROVALRA_IS_ENABLED: bool = false;

use crate::state::{
    AppState, Client, Regions, RobloxSetting, SAME_RUNNER_AS_PLAYER, SettingValue,
    XYLARBLOX_PREFIX, XYLARBLOX_RUNNER,
};
use crate::utils::is_executable_file;
use background::{Progress, run_quietly, run_task};
use destination::Destination;
use gtk::glib;
use gtk::prelude::*;
use runners::Runner;
use std::path::{Path, PathBuf};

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
    updater::initialize(state);
    xylarblox_rosemary::look_for_update(state);
    fast_flag_allowlist::initialize();
    fast_flags::initialize(state);
    discord_presence::initialize(state);
    server_history::initialize(state);
    server_location::initialize(state);
    gpus::refresh(state);
    refresh(state);
    refresh_desktop_entries();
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

    let installed_roblox = roblox::installed_release(Client::Player);
    state.set_roblox_installed(installed_roblox.is_some());
    state.set_roblox_version(
        installed_roblox
            .map(|release| release.version)
            .unwrap_or_default(),
    );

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
                progress.step("Setting up the prefix");
                prefix::install_darwin_base(&rosemary, &paths::xylarblox_prefix_directory())?;
            }

            if client_is_missing {
                progress.step(format!("Finding the latest {} version", client.name()));
                let latest = roblox::latest_release(client)?;
                roblox::install(client, &latest, progress)?;
            }

            Ok(())
        },
        |state, ()| refresh(state),
    );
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
    let Some(release) = runner
        .is_xylarblox()
        .then(xylarblox_rosemary::available_update)
        .flatten()
    else {
        return;
    };
    if let Err(error) = xylarblox_rosemary::update(&release, progress) {
        eprintln!("Couldn't update Rosemary, launching with the current one: {error:#}");
    }
}

pub fn install_darwin_base(state: &AppState) {
    run_prefix_task(
        state,
        "Installing the Darwin base",
        prefix::install_darwin_base,
    );
}

pub fn repair_prefix(state: &AppState) {
    run_prefix_task(state, "Repairing the prefix", prefix::repair);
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

pub fn installed_xylarblox_rosemary_version() -> Option<String> {
    xylarblox_rosemary::installed_version()
}

pub fn update_darwin_base(state: &AppState) {
    run_prefix_task(
        state,
        "Updating the Darwin base",
        prefix::update_darwin_base,
    );
}

pub fn play(state: &AppState) {
    start_playing(state, Destination::RobloxApp);
}

pub fn launch(state: &AppState, request: LaunchRequest) {
    match request {
        LaunchRequest::Roblox { link: None } => play(state),
        LaunchRequest::Roblox { link: Some(link) } => start_playing(state, Destination::Link(link)),
        LaunchRequest::Studio(target) => open_studio(state, target),
    }
}

pub fn finish_sign_in(state: &AppState, request: &LaunchRequest) -> bool {
    let client = request.client();
    let Some(link) = request.sign_in_link() else {
        return false;
    };
    if !state.running() || state.running_client() != client {
        return false;
    }
    if let Err(error) = launch::hand_to_running_roblox(client, link) {
        state.report_error(&format!("{error:#}"));
    }
    true
}

pub fn join_game(state: &AppState, place_id: u64) {
    let region_key = state.preferred_region();
    let destination = if !ROVALRA_IS_ENABLED || region_key.is_empty() {
        Destination::AnyServer { place_id }
    } else {
        Destination::ServerInRegion {
            place_id,
            region_label: state.regions().label_of(&region_key),
            avoided_job_ids: state.server_history().job_ids_in(place_id),
            region_key,
        }
    };
    start_playing(state, destination);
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

pub fn load_regions(state: &AppState) {
    if !ROVALRA_IS_ENABLED || !state.regions().0.is_empty() {
        return;
    }

    let state = state.clone();
    run_quietly(regions::available, move |regions| match regions {
        Ok(regions) => state.set_regions(Regions(regions)),
        Err(error) => eprintln!("Couldn't get the list of regions: {error:#}"),
    });
}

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

pub fn can_update_itself() -> bool {
    updater::can_update_itself()
}

pub fn hardware_report() -> String {
    diagnostics::hardware_report()
}

pub fn sign_out(state: &AppState) {
    account::sign_out(state);
}

pub fn clear_roblox_cache(state: &AppState, when_finished: impl FnOnce(u64) + 'static) {
    cache::clear(state, when_finished);
}

pub fn diagnostics_directory() -> std::path::PathBuf {
    glib::user_special_dir(glib::UserDirectory::Documents).unwrap_or_else(glib::home_dir)
}

pub fn collect_diagnostics_in_background(state: &AppState) {
    if state.busy() {
        return;
    }
    let summary = diagnostics::xylarblox_summary(state);
    let directory = diagnostics_directory();

    run_task(
        state,
        move |progress| {
            progress.step("Collecting diagnostics");
            diagnostics::collect(&summary, &directory)
        },
        |_, archive| {
            gtk::FileLauncher::new(Some(&gtk::gio::File::for_path(archive)))
                .open_containing_folder(gtk::Window::NONE, gtk::gio::Cancellable::NONE, |_| {});
        },
    );
}

pub fn collect_diagnostics(directory: &Path) -> anyhow::Result<std::path::PathBuf> {
    let state = AppState::load();
    diagnostics::collect(&diagnostics::xylarblox_summary(&state), directory)
}

pub fn forget_server_history(state: &AppState) {
    server_history::forget_all(state);
}

fn start_playing(state: &AppState, destination: Destination) {
    if state.busy() || state.running() {
        return;
    }
    let Some(runner) = selected_runner(state) else {
        state.report_error("The selected runner can't be found. Choose another one in Settings.");
        return;
    };
    let should_install_xylarblox_rosemary = runner.is_xylarblox() && !runner.is_installed();
    let installed = roblox::installed_release(Client::Player);
    let vr_settings = vr::VrSettings::wanted_by(state);
    let mod_settings = mods::ModSettings::of(state);
    let prefix_to_update = updatable_prefix(state);

    run_task(
        state,
        move |progress| {
            let update_check = roblox::start_update_check(Client::Player, installed.as_ref());
            if should_install_xylarblox_rosemary {
                xylarblox_rosemary::install(progress)?;
            }
            update_xylarblox_rosemary_before_launch(&runner, progress);
            let runner = runner.with_current_executable();
            let rosemary = runner.executable.clone();

            update_darwin_base_before_launch(&rosemary, prefix_to_update.as_deref(), progress);
            roblox::install_or_update(Client::Player, installed.as_ref(), update_check, progress)?;
            progress.step("Applying mods");
            mods::prepare(&mod_settings)?;
            let vr_session = vr_settings.map(|settings| vr::prepare(settings, &rosemary));
            Ok((destination.resolve(progress), vr_session, runner))
        },
        move |state, (launch, vr_session, runner)| {
            refresh(state);
            if let Some(picked_server) = launch.picked_server {
                server_history::expect_join_to(picked_server);
            }
            if let Err(error) =
                launch::start_roblox(state, &runner, launch.uri.as_deref(), vr_session.as_ref())
            {
                state.report_error(&format!("{error:#}"));
            }
        },
    );
}

pub fn open_studio(state: &AppState, target: StudioTarget) {
    if state.busy() || state.running() {
        return;
    }
    let Some(runner) = studio_runner(state) else {
        state.report_error(
            "The runner chosen for Studio can't be found. Choose another one in Settings.",
        );
        return;
    };
    let should_install_xylarblox_rosemary = runner.is_xylarblox() && !runner.is_installed();
    let installed = roblox::installed_release(Client::Studio);
    let prefix_to_update = updatable_prefix(state);

    run_task(
        state,
        move |progress| {
            let update_check = roblox::start_update_check(Client::Studio, installed.as_ref());
            if should_install_xylarblox_rosemary {
                xylarblox_rosemary::install(progress)?;
            }
            update_xylarblox_rosemary_before_launch(&runner, progress);
            let runner = runner.with_current_executable();
            update_darwin_base_before_launch(
                &runner.executable,
                prefix_to_update.as_deref(),
                progress,
            );
            roblox::install_or_update(Client::Studio, installed.as_ref(), update_check, progress)?;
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

pub fn web_window_is_installed() -> bool {
    web_window::is_installed()
}

pub fn mangohud_is_installed() -> bool {
    mangohud::is_installed()
}

pub fn stop(state: &AppState) {
    if state.running() && !state.stopping() {
        state.set_stopping(true);
        launch::stop_roblox();
    }
}

pub fn use_custom_runner(state: &AppState, executable: &Path) {
    if !is_executable_file(executable) {
        state.report_error(&format!(
            "{} isn't an executable file, so it can't be used as a runner.",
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
        .chain(Handler::ALL.map(Handler::entry));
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
        state.report_error("The selected runner isn't installed. Install it first.");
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
