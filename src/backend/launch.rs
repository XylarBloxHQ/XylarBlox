use super::launch_request::StudioTarget;
use super::runners::Runner;
use super::vr::{self, VrSession};
use super::web_window::{RunningWebWindow, WebWindow};
use super::{
    cpu_limit, fast_flags, gpus, live_log, mods, paths, performance, prefix, release_channel,
    roblox, telemetry,
};
use crate::state::{
    AppState, Client, CommandKey, FastFlags, PresentationMode, Renderer, SwapInterval, TitleBar,
    USE_MONITOR_REFRESH_RATE,
};
use crate::utils::{find_in_path, is_executable_file};
use anyhow::Context;
use gtk::glib;
use nix::sys::prctl::set_pdeathsig;
use nix::sys::signal::{Signal, killpg, raise};
use nix::unistd::{Pid, getppid};
use std::cell::RefCell;
use std::ffi::OsString;
use std::fs::{self, File};
use std::io::Write;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

const LOG_FILE: &str = "roblox.log";
const FORCE_STOP_DELAY: Duration = Duration::from_secs(10);
const PROTOCOL_STRING_ARGUMENT: &str = "-protocolString";
const VULKAN_DRIVERS_VARIABLE: &str = "VK_DRIVER_FILES";
const GIO_MODULES_VARIABLE: &str = "GIO_EXTRA_MODULES";

struct RunningRoblox {
    process_group: i32,
    rosemary: PathBuf,
    prefix_directory: Option<PathBuf>,
}

thread_local! {
    static RUNNING_ROBLOX: RefCell<Option<RunningRoblox>> = const { RefCell::new(None) };
}

pub fn start_roblox(
    state: &AppState,
    runner: &Runner,
    launch_uri: Option<&str>,
    vr: Option<&Result<VrSession, String>>,
) -> anyhow::Result<()> {
    anyhow::ensure!(
        crate::platform::FEATURES.rosemary,
        "Rosemary launching is unavailable"
    );
    let vr_session = vr.and_then(|vr| vr.as_ref().ok());
    let (chosen_flags, removed_flags) = flags_for_renderer(state.renderer(), state.fast_flags());
    let mut fast_flags = match vr_session {
        Some(_) => vr::with_opengl_renderer(chosen_flags),
        None => chosen_flags,
    };
    if state.ultra_performance() {
        fast_flags = performance::apply_ultra_performance(fast_flags);
    }
    fast_flags::write_client_settings(&fast_flags)?;
    if let Some(prefix_directory) = prefix::directory_for(&state.prefix()) {
        release_channel::keep_player_on_production(&prefix_directory);
    }

    let mut command = rosemary_command(state, Client::Player, &runner.executable)?;
    command.arg(roblox::app_path(Client::Player));
    if let Some(launch_uri) = launch_uri {
        command.args([PROTOCOL_STRING_ARGUMENT, launch_uri]);
    }
    let (cap, mut settings_log) = super::roblox_settings::launch_settings(state);
    if state.ultra_performance() {
        settings_log.push('\n');
        settings_log.push_str(&performance::log_line());
    }
    if !removed_flags.is_empty() {
        settings_log.push_str(&format!(
            "\nIgnored FastFlags that conflict with the Metal renderer: {}",
            removed_flags.join(", ")
        ));
    }
    command.envs(rosemary_environment(state, Client::Player, vr_session, cap));
    let web_window = state
        .web_window()
        .then(|| WebWindow::for_prefix(prefix::directory_for(&state.prefix()).as_deref()))
        .flatten();

    run(
        state,
        Client::Player,
        runner,
        command,
        Some(match vr {
            Some(vr) => format!("{settings_log}\n{}", vr_log_line(vr)),
            None => settings_log,
        }),
        web_window,
    )
}

pub fn start_studio(
    state: &AppState,
    runner: &Runner,
    target: &StudioTarget,
) -> anyhow::Result<()> {
    let (studio_flags, _) = flags_for_renderer(state.renderer(), state.studio_fast_flags());
    fast_flags::write_studio_client_settings(&studio_flags)?;
    let mut command = rosemary_command(state, Client::Studio, &runner.executable)?;
    command
        .arg(roblox::app_path(Client::Studio))
        .args(studio_arguments(state, target))
        .envs(rosemary_environment(state, Client::Studio, None, None));

    run(state, Client::Studio, runner, command, None, None)
}

fn run(
    state: &AppState,
    client: Client,
    runner: &Runner,
    mut command: Command,
    first_log_line: Option<String>,
    web_window: Option<WebWindow>,
) -> anyhow::Result<()> {
    fs::create_dir_all(paths::logs_directory())?;
    let log_path = paths::logs_directory().join(LOG_FILE);
    let mut log = File::create(&log_path)?;
    if let Some(first_log_line) = first_log_line {
        writeln!(log, "{first_log_line}")?;
    }
    for key in [
        "ROSEMARY_METAL_PRESENTATION_MODE",
        "ROSEMARY_SWAP_INTERVAL",
        "ROSEMARY_SCREEN_REFRESH_RATE",
        "ROSEMARY_ULOCK_SPINS",
    ] {
        let value = command
            .get_envs()
            .find(|(name, _)| *name == key)
            .map(|(_, value)| value.map(OsString::from))
            .unwrap_or_else(|| std::env::var_os(key));
        writeln!(log, "{key}={value:?}")?;
    }
    let log_reader = File::open(&log_path)?;
    let web_window =
        web_window.and_then(|web_window| start_web_window(web_window, &mut command, &mut log));

    command
        .stdin(Stdio::null())
        .stdout(log.try_clone()?)
        .stderr(log)
        .process_group(0);
    cpu_limit::limit(&mut command, state.cpu_core_limit());
    end_when_xylarblox_ends(&mut command);
    let started_at = Instant::now();

    let mut child = command
        .spawn()
        .with_context(|| format!("Couldn't start {}", command.get_program().display()))?;
    RUNNING_ROBLOX.replace(Some(RunningRoblox {
        process_group: child.id() as i32,
        rosemary: runner.executable.clone(),
        prefix_directory: prefix::directory_for(&state.prefix()),
    }));
    state.set_roblox_graphics_started(false);
    state.set_running_client(client);
    state.set_running(true);

    let roblox_exited = Arc::new(AtomicBool::new(false));
    live_log::follow(state, log_reader, roblox_exited.clone());

    let (exit_sender, exit_receiver) = async_channel::bounded(1);
    std::thread::spawn(move || {
        let exited_cleanly = child.wait().is_ok_and(|status| status.success());
        drop(web_window);
        roblox_exited.store(true, Ordering::Release);
        let _ = exit_sender.send_blocking(exited_cleanly);
    });

    let state = state.clone();
    glib::spawn_future_local(async move {
        let exited_cleanly = exit_receiver.recv().await.unwrap_or(true);
        RUNNING_ROBLOX.replace(None);
        let crashed = !exited_cleanly && !state.stopping();
        if client == Client::Player {
            state.set_playtime_seconds(state.playtime_seconds() + started_at.elapsed().as_secs());
            report_mods_set_aside(&state, crashed);
        }
        state.set_stopping(false);
        state.set_running(false);
        state.set_roblox_graphics_started(false);
        super::refresh(&state);
    });

    Ok(())
}

fn start_web_window(
    web_window: WebWindow,
    roblox: &mut Command,
    log: &mut File,
) -> Option<RunningWebWindow> {
    let mut command = web_window.command();
    let started = log.try_clone().and_then(|output| {
        command
            .stdin(Stdio::null())
            .stdout(output.try_clone()?)
            .stderr(output);
        end_when_xylarblox_ends(&mut command);
        command.spawn()
    });
    match started {
        Ok(process) => {
            let (name, value) = web_window.rosemary_environment();
            roblox.env(name, value);
            Some(web_window.running(process))
        }
        Err(error) => {
            let _ = writeln!(
                log,
                "XylarBlox couldn't start the web page window, so pages stay in Roblox: {error}"
            );
            None
        }
    }
}

fn report_mods_set_aside(state: &AppState, crashed: bool) {
    let set_aside = mods::finish_session(crashed);
    if !set_aside.is_empty() {
        state.report_error(&format!(
            "Roblox crashed soon after starting with new mods, so XylarBlox set them aside: {}. \
             You can turn them back on in Settings.",
            set_aside.join(", ")
        ));
    }
}

pub fn hand_to_running_roblox(client: Client, link: &str) -> anyhow::Result<()> {
    RUNNING_ROBLOX.with_borrow(|running_roblox| {
        let running_roblox = running_roblox.as_ref().context("Roblox isn't running.")?;
        let mut handover = second_launch(
            &running_roblox.rosemary,
            &roblox::app_path(client),
            running_roblox.prefix_directory.as_deref(),
            link,
        );
        let mut handover = handover
            .spawn()
            .context("Couldn't pass the sign-in to Roblox")?;
        std::thread::spawn(move || handover.wait());
        Ok(())
    })
}

fn second_launch(
    rosemary: &Path,
    app: &Path,
    prefix_directory: Option<&Path>,
    link: &str,
) -> Command {
    let mut command = Command::new(rosemary);
    command
        .arg(app)
        .arg(link)
        .env_remove(GIO_MODULES_VARIABLE)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    if let Some(prefix_directory) = prefix_directory {
        command.env("ROSEMARY_PREFIX", prefix_directory);
    }
    command
}

pub fn stop_roblox() {
    RUNNING_ROBLOX.with_borrow(|running_roblox| {
        let Some(running_roblox) = running_roblox else {
            return;
        };

        let process_group = running_roblox.process_group;
        signal_process_group(process_group, Signal::SIGTERM);
        glib::timeout_add_local_once(FORCE_STOP_DELAY, move || {
            if is_still_running(process_group) {
                signal_process_group(process_group, Signal::SIGKILL);
            }
        });

        let mut stop_prefix_server = Command::new(&running_roblox.rosemary);
        stop_prefix_server
            .args(["server", "--stop"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        if let Some(prefix_directory) = &running_roblox.prefix_directory {
            stop_prefix_server.env("ROSEMARY_PREFIX", prefix_directory);
        }
        if let Ok(mut stopping) = stop_prefix_server.spawn() {
            std::thread::spawn(move || stopping.wait());
        }
    });
}

fn is_still_running(process_group: i32) -> bool {
    RUNNING_ROBLOX.with_borrow(|running_roblox| {
        running_roblox
            .as_ref()
            .is_some_and(|running_roblox| running_roblox.process_group == process_group)
    })
}

fn signal_process_group(process_group: i32, signal: Signal) {
    let _ = killpg(Pid::from_raw(process_group), signal);
}

pub fn launch_wrapper_problem(wrapper: &str) -> Option<String> {
    match launch_wrapper_words(wrapper) {
        Err(error) => Some(error.to_string()),
        Ok(words) => {
            let program = words.first()?;
            let found = if program.contains('/') {
                is_executable_file(Path::new(program))
            } else {
                find_in_path(program).is_some()
            };
            (!found).then(|| format!("{program} isn't installed, or isn't in PATH."))
        }
    }
}

fn flags_for_renderer(renderer: Renderer, flags: FastFlags) -> (FastFlags, Vec<&'static str>) {
    match renderer {
        Renderer::Metal => performance::without_renderer_flags(flags),
        Renderer::OpenGl => (flags, Vec::new()),
    }
}

fn tuning(state: &AppState) -> performance::Tuning {
    let available_cores = std::thread::available_parallelism().map_or(1, |cores| cores.get());
    let usable_cores = match state.cpu_core_limit() as usize {
        0 => available_cores,
        limit => limit.min(available_cores),
    };
    performance::Tuning {
        boost: state.performance_boost(),
        usable_cores,
    }
}

fn rosemary_command(state: &AppState, client: Client, rosemary: &Path) -> anyhow::Result<Command> {
    let mut command = wrapped_command(&launch_wrapper_for(state, client), rosemary)?;
    command.env_remove(GIO_MODULES_VARIABLE);
    Ok(command)
}

fn launch_wrapper_for(state: &AppState, client: Client) -> String {
    match client {
        Client::Player => state.launch_wrapper(),
        Client::Studio => state.studio_launch_wrapper(),
    }
}

fn wrapped_command(wrapper: &str, rosemary: &Path) -> anyhow::Result<Command> {
    let words = launch_wrapper_words(wrapper)?;
    let Some((program, arguments)) = words.split_first() else {
        return Ok(Command::new(rosemary));
    };
    let mut command = Command::new(program);
    command.args(arguments).arg(rosemary);
    Ok(command)
}

fn launch_wrapper_words(wrapper: &str) -> anyhow::Result<Vec<String>> {
    shlex::split(wrapper).context("The launch wrapper has a quote that's never closed.")
}

fn end_when_xylarblox_ends(command: &mut Command) {
    let xylarblox = Pid::from_raw(std::process::id() as i32);

    unsafe {
        command.pre_exec(move || {
            set_pdeathsig(Signal::SIGTERM)?;

            if getppid() != xylarblox {
                _ = raise(Signal::SIGTERM);
            }
            Ok(())
        });
    }
}

/// Zero asks Rosemary to detect it.
fn video_memory_value(megabytes: u32) -> Option<String> {
    (megabytes > 0).then(|| megabytes.to_string())
}

fn rosemary_environment(
    state: &AppState,
    client: Client,
    vr_session: Option<&VrSession>,
    player_cap: Option<i64>,
) -> Vec<(String, String)> {
    let mut environment = match client {
        Client::Player => tuning(state).environment(),
        Client::Studio => Vec::new(),
    };

    if let Some(prefix_directory) = prefix::directory_for(&state.prefix()) {
        environment.push(("ROSEMARY_PREFIX", prefix_directory.display().to_string()));
        environment.push(("ROSEMARY_PREFIX_SETUP", "download".to_owned()));
    }

    if vr_session.is_some() || state.renderer() == Renderer::OpenGl {
        environment.push((VULKAN_DRIVERS_VARIABLE, "/dev/null".to_owned()));
        if let Some(swap_interval) = swap_interval_value(state.opengl_swap_interval()) {
            environment.push(("ROSEMARY_SWAP_INTERVAL", swap_interval.to_owned()));
        }
    } else {
        if let Some(presentation_mode) = presentation_mode_value(state.presentation_mode()) {
            environment.push((
                "ROSEMARY_METAL_PRESENTATION_MODE",
                presentation_mode.to_owned(),
            ));
        }
        if let Some(device) = gpus::device_select_value(&state.gpu()) {
            environment.push(("MESA_VK_DEVICE_SELECT", device.to_owned()));
            environment.push(("MESA_VK_DEVICE_SELECT_FORCE_DEFAULT_DEVICE", "1".to_owned()));
        }
    }

    if let Some(megabytes) = video_memory_value(state.video_memory_mb()) {
        environment.push(("ROSEMARY_VIDEO_MEMORY_MB", megabytes));
    }

    if state.mangohud() && client == Client::Player {
        environment.push(("MANGOHUD", "1".to_owned()));
    }

    let refresh_rate = guest_refresh_rate(
        state.refresh_rate(),
        player_cap,
        vr_session.is_some(),
        std::env::var_os("ROSEMARY_SCREEN_REFRESH_RATE").is_some(),
    );
    if let Some(rate) = refresh_rate {
        environment.push(("ROSEMARY_SCREEN_REFRESH_RATE", rate.to_string()));
    }

    if state.block_telemetry() {
        environment.push((telemetry::BLOCK_HOST_VARIABLE, telemetry::blocked_hosts()));
    }

    environment.push((
        "ROSEMARY_DECORATIONS",
        decorations_value(state.title_bar()).to_owned(),
    ));
    if let Some(menu) = menu_value(state.show_menu_bar()) {
        environment.push(("ROSEMARY_MENU", menu.to_owned()));
    }
    environment.push((
        "ROSEMARY_COMMAND_KEY",
        command_key_value(state.command_key(), state.ctrl_for_edit_shortcuts()),
    ));
    environment.push((
        "ROSEMARY_PLAIN_CTRL_CLICK",
        if state.plain_ctrl_click() { "1" } else { "0" }.to_owned(),
    ));
    if state.web_compositing() {
        environment.push(("WEBKIT_FORCE_COMPOSITING_MODE", "1".to_owned()));
    }

    let mut environment: Vec<(String, String)> = environment
        .into_iter()
        .map(|(name, value)| (name.to_owned(), value))
        .collect();

    let user_variables = match client {
        Client::Player => state.environment_variables(),
        Client::Studio => state.studio_environment_variables(),
    };
    environment.extend(
        user_variables
            .enabled()
            .map(|variable| (variable.name.clone(), variable.value.clone())),
    );

    if let Some(vr_session) = vr_session {
        if vr_session.needs_vulkan() {
            environment.retain(|(name, _)| name != VULKAN_DRIVERS_VARIABLE);
        }
        environment.extend(vr_session.environment());
    }

    environment
}

fn guest_refresh_rate(
    configured: u32,
    player_cap: Option<i64>,
    vr: bool,
    inherited: bool,
) -> Option<u32> {
    if configured != USE_MONITOR_REFRESH_RATE {
        return Some(configured);
    }
    if vr || inherited {
        return None;
    }
    player_cap
        .filter(|&cap| cap > 60)
        .and_then(|cap| u32::try_from(cap).ok())
        .map(performance::fastest_useful_refresh_rate)
}

fn studio_arguments(state: &AppState, target: &StudioTarget) -> Vec<OsString> {
    match target {
        StudioTarget::StartPage => Vec::new(),
        StudioTarget::Link(link) => vec![PROTOCOL_STRING_ARGUMENT.into(), link.into()],
        StudioTarget::PlaceFile(place_file) => vec![
            "-task".into(),
            "EditFile".into(),
            "-localPlaceFile".into(),
            prefix::path_seen_from_macos(
                prefix::directory_for(&state.prefix()).as_deref(),
                place_file,
            )
            .into(),
        ],
    }
}

fn vr_log_line(vr: &Result<VrSession, String>) -> String {
    match vr {
        Ok(vr_session) => vr_session.description(),
        Err(reason) => format!("VR: {reason} Roblox starts without VR."),
    }
}

fn presentation_mode_value(mode: PresentationMode) -> Option<&'static str> {
    match mode {
        PresentationMode::Default => None,
        PresentationMode::Immediate => Some("immediate"),
        PresentationMode::Fifo => Some("fifo"),
        PresentationMode::FifoRelaxed => Some("fifo_relaxed"),
        PresentationMode::Mailbox => Some("mailbox"),
    }
}

fn swap_interval_value(interval: SwapInterval) -> Option<&'static str> {
    match interval {
        SwapInterval::Default => None,
        SwapInterval::Immediate => Some("0"),
        SwapInterval::VSync => Some("1"),
        SwapInterval::AdaptiveVSync => Some("-1"),
    }
}

fn decorations_value(title_bar: TitleBar) -> &'static str {
    match title_bar {
        TitleBar::MacStyle => "client",
        TitleBar::System => "server",
    }
}

fn menu_value(show_menu_bar: bool) -> Option<&'static str> {
    (!show_menu_bar).then_some("none")
}

fn command_key_value(command_key: CommandKey, ctrl_for_edit_shortcuts: bool) -> String {
    let key = match command_key {
        CommandKey::Super => "super",
        CommandKey::Ctrl => "ctrl",
        CommandKey::Alt => "alt",
    };
    if ctrl_for_edit_shortcuts && command_key != CommandKey::Ctrl {
        format!("{key}+ctrl:edit")
    } else {
        key.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires a Rosemary binary, a Mach-O display-link probe and an isolated prefix"]
    fn measures_player_settings_with_rosemary() {
        use crate::state::{
            EnvironmentVariable, EnvironmentVariables, RobloxSetting, SettingValue,
        };
        let prefix = PathBuf::from(std::env::var_os("XYLARBLOX_TEST_PREFIX").unwrap());
        let runner = PathBuf::from(std::env::var_os("XYLARBLOX_TEST_RUNNER").unwrap());
        let guest = PathBuf::from(std::env::var_os("XYLARBLOX_TEST_PROBE").unwrap());
        let settings = prefix
            .join("root/Users")
            .join(glib::user_name())
            .join("Library/Roblox");
        fs::create_dir_all(&settings).unwrap();
        let file = settings.join("GlobalBasicSettings_13.xml");
        fs::OpenOptions::new().create_new(true).write(true).open(&file).unwrap()
            .write_all(br#"<roblox><Item class="UserGameSettings"><Properties><int name="FramerateCap">-1</int></Properties></Item></roblox>"#).unwrap();
        let state: AppState = glib::Object::new();
        state.set_environment_variables(EnvironmentVariables(vec![EnvironmentVariable {
            name: "ROSEMARY_PREFIX".into(),
            value: prefix.to_str().unwrap().into(),
            enabled: true,
        }]));
        for (requested, expected) in [(-1, 60), (120, 120), (144, 144)] {
            super::super::roblox_settings::change(
                &state,
                RobloxSetting::integer("FramerateCap"),
                SettingValue::Integer(requested),
            );
            let (cap, _) = super::super::roblox_settings::launch_settings(&state);
            assert_eq!(cap, Some(requested));
            let output = Command::new(&runner)
                .arg(&guest)
                .envs(rosemary_environment(&state, Client::Player, None, cap))
                .output()
                .unwrap();
            assert!(
                output.status.success(),
                "{}",
                String::from_utf8_lossy(&output.stderr)
            );
            let observation = String::from_utf8(output.stdout).unwrap();
            println!("FramerateCap={requested} {observation}");
            let period: f64 = observation
                .split_whitespace()
                .find_map(|value| value.strip_prefix("guest_period_ms="))
                .unwrap()
                .parse()
                .unwrap();
            assert!((period - 1000.0 / f64::from(expected)).abs() < 0.01);
        }
        fs::remove_file(file).unwrap();
    }

    #[test]
    fn guest_cadence_respects_player_limits_and_explicit_overrides() {
        for cap in [None, Some(-1), Some(30), Some(60)] {
            assert_eq!(guest_refresh_rate(0, cap, false, false), None);
        }
        assert_eq!(guest_refresh_rate(0, Some(144), false, false), Some(144));
        assert_eq!(
            guest_refresh_rate(0, Some(99_999), false, false),
            Some(4000)
        );
        assert_eq!(
            guest_refresh_rate(2000, Some(99_999), false, false),
            Some(2000)
        );
        assert_eq!(guest_refresh_rate(0, Some(i64::MAX), false, false), None);
        assert_eq!(guest_refresh_rate(75, Some(144), false, true), Some(75));
        assert_eq!(guest_refresh_rate(0, Some(144), true, false), None);
        assert_eq!(guest_refresh_rate(0, Some(144), false, true), None);
    }

    #[test]
    fn studio_keeps_its_window_and_processor_free_of_player_extras() {
        let state: AppState = glib::Object::new();
        state.set_mangohud(true);
        state.set_performance_boost(true);
        let names: Vec<String> = rosemary_environment(&state, Client::Studio, None, None)
            .into_iter()
            .map(|(name, _)| name)
            .collect();
        assert!(!names.iter().any(|name| name == "MANGOHUD"));
        assert!(!names.iter().any(|name| name == "ROSEMARY_ULOCK_SPINS"));
        let player = rosemary_environment(&state, Client::Player, None, None);
        assert!(player.iter().any(|(name, _)| name == "MANGOHUD"));
    }

    #[test]
    fn only_a_hidden_menu_bar_sets_the_rosemary_menu() {
        assert_eq!(menu_value(true), None);
        assert_eq!(menu_value(false), Some("none"));
    }

    #[test]
    fn only_explicit_modes_override_presentation() {
        assert_eq!(presentation_mode_value(PresentationMode::Default), None);
        assert_eq!(
            presentation_mode_value(PresentationMode::Immediate),
            Some("immediate")
        );
        assert_eq!(swap_interval_value(SwapInterval::Default), None);
        assert_eq!(swap_interval_value(SwapInterval::Immediate), Some("0"));
    }

    #[test]
    fn only_a_chosen_video_memory_is_sent_to_rosemary() {
        assert_eq!(video_memory_value(0), None);
        assert_eq!(video_memory_value(2048).as_deref(), Some("2048"));
    }

    #[test]
    fn a_link_for_running_roblox_launches_its_app_again_in_the_same_prefix() {
        let command = second_launch(
            Path::new("/rosemary"),
            Path::new("/RobloxPlayer.app"),
            Some(Path::new("/prefix")),
            "roblox://single-sign-on/login",
        );

        assert_eq!(
            command.get_args().collect::<Vec<_>>(),
            ["/RobloxPlayer.app", "roblox://single-sign-on/login"]
        );
        assert!(command.get_envs().any(|(name, value)| {
            name == "ROSEMARY_PREFIX" && value == Some("/prefix".as_ref())
        }));
    }

    #[test]
    fn splits_the_wrapper_like_a_shell() {
        assert_eq!(
            launch_wrapper_words("gamemoderun gamescope -f -W 1920 --").unwrap(),
            ["gamemoderun", "gamescope", "-f", "-W", "1920", "--"]
        );
        assert_eq!(
            launch_wrapper_words("\"/opt/my tools/run\" 'a b'").unwrap(),
            ["/opt/my tools/run", "a b"]
        );
        assert!(launch_wrapper_words("").unwrap().is_empty());
    }

    #[test]
    fn reports_an_unclosed_quote() {
        assert!(launch_wrapper_words("gamescope \"-f").is_err());
        assert!(launch_wrapper_problem("gamescope \"-f").is_some());
    }

    #[test]
    fn an_empty_wrapper_has_no_problem() {
        assert_eq!(launch_wrapper_problem(""), None);
        assert_eq!(launch_wrapper_problem("   "), None);
    }
}
