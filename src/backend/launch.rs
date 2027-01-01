use super::after_playing::Cleanup;
use super::handlers::{self, StudioSignIn};
use super::launch_request::StudioTarget;
use super::runners::Runner;
use super::session_vault::{self, OpenSession};
use super::vr::{self, VrSession};
use super::web_window::{RunningWebWindow, WebWindow};
use super::{
    blocked_hosts, controllers, core_dumps, cpu_limit, fast_flags, file_isolation, game_mode,
    gamescope, gpus, live_log, mangohud, memory_limit, mods, paths, performance, power_profile,
    prefix, privacy_limits, release_channel, roblox, side_windows, vkintox, vpn_guard,
    window_borders,
};
use crate::state::{
    AppState, Client, CommandKey, FastFlags, PresentationMode, Renderer, SwapInterval,
    USE_MONITOR_REFRESH_RATE,
};
use crate::utils::{find_in_path, is_executable_file, total_memory_mib};
use anyhow::Context;
use gtk::{gio, glib};
use nix::sys::prctl::set_pdeathsig;
use nix::sys::signal::{Signal, killpg, raise};
use nix::unistd::{Pid, getppid};
use std::cell::RefCell;
use std::ffi::{OsStr, OsString};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

const LOG_FILE: &str = "roblox.log";
const STUDIO_LOG_FILE: &str = "studio.log";
const PREFIX_VARIABLE: &str = "ROSEMARY_PREFIX";
pub const FORCE_STOP_DELAY: Duration = Duration::from_secs(10);
const PROTOCOL_STRING_ARGUMENT: &str = "-protocolString";
const VULKAN_DRIVERS_VARIABLE: &str = "VK_DRIVER_FILES";
const FREED_MEMORY_DELAY_VARIABLE: &str = "MIMALLOC_PURGE_DELAY";
const ALLOCATOR_VARIABLES_PREFIX: &str = "MIMALLOC_";
const MESA_EXTENSIONS_VARIABLE: &str = "MESA_EXTENSION_OVERRIDE";
const WITHOUT_TEXTURE_FORMATS_DESKTOP_CARDS_EMULATE: &str = "-GL_ARB_ES3_compatibility -GL_KHR_texture_compression_astc_ldr -GL_KHR_texture_compression_astc_sliced_3d";
const HUGE_PAGES_VARIABLE: &str = "ROSEMARY_HUGE_PAGES";
const LEAST_MEMORY_FOR_HUGE_PAGES_MIB: u64 = 12 * 1024;
const PRELOAD_VARIABLE: &str = "LD_PRELOAD";
const VARIABLES_THAT_BREAK_WRAPPERS: [&str; 4] = [
    VULKAN_DRIVERS_VARIABLE,
    PRELOAD_VARIABLE,
    vkintox::SWITCH_VARIABLE,
    vkintox::CONFIGURATION_VARIABLE,
];
const MANGOHUD_VARIABLE: &str = "MANGOHUD";
const GIO_MODULES_VARIABLE: &str = "GIO_EXTRA_MODULES";
const VIDEO_VARIABLES_OF_THE_APPIMAGE: [&str; 4] = [
    "GST_PLUGIN_SYSTEM_PATH_1_0",
    "GST_REGISTRY_1_0",
    "GST_REGISTRY_FORK",
    "LIBVA_DRIVERS_PATH",
];

const LOCKED_SIGN_IN: &str = "Your encrypted Roblox sign-in couldn't be unlocked. Unlock your keyring and try again, or turn off \"Encrypt my saved sign-in\" in Settings and sign in again";

struct RunningRoblox {
    client: Client,
    process_group: i32,
    gamescope_directory: Option<PathBuf>,
    rosemary: Option<RunningRosemary>,
}

struct RunningRosemary {
    isolation: Vec<OsString>,
    executable: PathBuf,
    prefix_directory: Option<PathBuf>,
}

struct SessionLog {
    output: File,
    errors: File,
    read: File,
}

impl SessionLog {
    fn starting_with(client: Client, first_line: &str) -> anyhow::Result<Self> {
        fs::create_dir_all(paths::logs_directory())?;
        let path = log_file_of(client);
        let mut written = File::create(&path)?;
        writeln!(written, "{first_line}")?;
        Ok(Self {
            output: written.try_clone()?,
            errors: written,
            read: File::open(&path)?,
        })
    }
}

#[derive(Default)]
struct Companions {
    yx: bool,
    rosemary: Option<RunningRosemary>,
    web_window: Option<WebWindow>,
    open_session: Option<OpenSession>,
    android_overlay: Option<tempfile::TempDir>,
}

thread_local! {
    static RUNNING_ROBLOX: RefCell<Vec<RunningRoblox>> = const { RefCell::new(Vec::new()) };
}

pub fn log_file() -> PathBuf {
    log_file_of(Client::Player)
}

pub fn log_file_of(client: Client) -> PathBuf {
    paths::logs_directory().join(match client {
        Client::Player => LOG_FILE,
        Client::Studio => STUDIO_LOG_FILE,
    })
}

fn log_of(state: &AppState, client: Client) -> String {
    if client == Client::Studio && state.is_running(Client::Player) {
        fs::read(log_file_of(client))
            .map(|log| String::from_utf8_lossy(&log).into_owned())
            .unwrap_or_default()
    } else {
        state.log()
    }
}

fn is_anything_running() -> bool {
    RUNNING_ROBLOX.with_borrow(|running| !running.is_empty())
}

fn shares_server(running: &[RunningRoblox], client: Client) -> bool {
    let prefix_of = |roblox: &RunningRoblox| {
        roblox
            .rosemary
            .as_ref()
            .map(|rosemary| rosemary.prefix_directory.clone())
    };
    let Some(prefix) = running
        .iter()
        .find(|roblox| roblox.client == client)
        .and_then(prefix_of)
    else {
        return false;
    };
    running
        .iter()
        .any(|roblox| roblox.client != client && prefix_of(roblox).as_ref() == Some(&prefix))
}

fn remember_who_shares_the_server() {
    RUNNING_ROBLOX.with_borrow(|running| {
        for roblox in running {
            let Some(directory) = &roblox.gamescope_directory else {
                continue;
            };
            let marker = directory.join(gamescope::KEEP_SERVER_MARKER);
            if shares_server(running, roblox.client) {
                if let Err(error) = File::create(&marker) {
                    eprintln!("Couldn't keep the server for the other app: {error}");
                }
            } else {
                let _ = fs::remove_file(marker);
            }
        }
    });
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
    gpus::list_before_launching(state);
    let vr_session = vr.and_then(|vr| vr.as_ref().ok());
    let renderer = match vr_session {
        Some(_) => Renderer::OpenGl,
        None => renderer_for(state, Client::Player),
    };
    let (chosen_flags, removed_flags) = flags_for_renderer(renderer, state.fast_flags());
    let fast_flags = match vr_session {
        Some(_) => vr::with_opengl_renderer(chosen_flags),
        None if renderer == Renderer::OpenGl => {
            performance::with_textures_opengl_would_blur(chosen_flags, total_memory_mib())
        }
        None => chosen_flags,
    };
    if let Err(error) = super::roblox_settings::apply_pending_frame_rate(state) {
        eprintln!("{error:#}");
    }
    let fast_flags = fast_flags::with_frame_rate(
        fast_flags,
        super::roblox_settings::pending_frame_rate(state),
    );
    fast_flags::write_client_settings(&fast_flags)?;
    if let Some(prefix_directory) = prefix::directory_for(&state.prefix()) {
        release_channel::keep_player_on_production(&prefix_directory);
    }

    let (cap, mut settings_log) = super::roblox_settings::launch_settings(state);
    let prefix_directory = prefix::location_of(&state.prefix());
    let environment = rosemary_environment(state, Client::Player, vr_session, cap)?;
    let mut command = rosemary_command(
        state,
        Client::Player,
        &runner.executable,
        environment,
        prefix_directory.as_deref(),
    )?;
    command.arg(roblox::app_path(Client::Player));
    if let Some(launch_uri) = launch_uri {
        command.args([PROTOCOL_STRING_ARGUMENT, launch_uri]);
    }
    if !removed_flags.is_empty() {
        settings_log.push_str(&format!(
            "\nIgnored FastFlags that conflict with the Metal renderer: {}",
            removed_flags.join(", ")
        ));
    }
    if vr_session.is_none() && gpus::cannot_draw_with_vulkan(&state.available_gpus(), &state.gpu())
    {
        settings_log.push_str(
            "\nRenderer: OpenGL, because this graphics card's Vulkan driver lacks storageBuffer8BitAccess",
        );
    }
    let web_window = state
        .web_window()
        .then(|| {
            WebWindow::for_prefix(
                prefix::directory_for(&state.prefix()).as_deref(),
                state.encrypt_session(),
            )
        })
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
    let (studio_flags, _) = flags_for_renderer(
        renderer_for(state, Client::Studio),
        state.studio_fast_flags(),
    );
    fast_flags::write_studio_client_settings(&studio_flags)?;
    let environment = rosemary_environment(state, Client::Studio, None, None)?;
    let mut command =
        rosemary_command(state, Client::Studio, &runner.executable, environment, None)?;
    command
        .arg(roblox::app_path(Client::Studio))
        .args(studio_arguments(state, target));

    run(
        state,
        Client::Studio,
        runner,
        command,
        studio_sign_in_problem(),
        None,
    )
}

pub fn command_beside(
    state: &AppState,
    runner: &Runner,
    prefix_directory: &Path,
) -> anyhow::Result<Command> {
    let (cap, _) = super::roblox_settings::launch_settings(state);
    let mut environment = rosemary_environment(state, Client::Player, None, cap)?;
    environment.retain(|(name, _)| name != PREFIX_VARIABLE);
    environment.push((
        PREFIX_VARIABLE.to_owned(),
        prefix_directory.display().to_string(),
    ));
    let mut command = rosemary_command(
        state,
        Client::Player,
        &runner.executable,
        environment,
        Some(prefix_directory),
    )?;
    command.arg(roblox::app_path(Client::Player));
    Ok(command)
}

fn studio_sign_in_problem() -> Option<String> {
    match handlers::bring_studio_sign_in_back() {
        Ok(StudioSignIn::ComesBack) => None,
        Ok(StudioSignIn::GoesTo { app }) => Some(format!(
            "Signing in to Studio through the browser opens {app}. To bring it back here, turn on \"Handle Roblox Studio links\" in Settings, Integration."
        )),
        Err(error) => Some(format!(
            "Signing in to Studio through the browser may not come back: {error:#}"
        )),
    }
}

fn run(
    state: &AppState,
    client: Client,
    runner: &Runner,
    command: Command,
    first_log_line: Option<String>,
    web_window: Option<WebWindow>,
) -> anyhow::Result<()> {
    vpn_guard::ensure_connected(state)?;
    privacy_limits::ensure_enforceable(state, client, &runner.executable)?;
    let isolation = isolation_words(
        state,
        client,
        &runner.executable,
        prefix::location_of(&state.prefix()).as_deref(),
    )?;
    let first_log_line = [first_log_line, Some(pacing_log_lines(&command))]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join("\n");
    let log = SessionLog::starting_with(client, &first_log_line)?;
    let open_session = session_vault::open(state).context(LOCKED_SIGN_IN)?;
    start_process(
        state,
        client,
        command,
        log,
        Companions {
            rosemary: Some(RunningRosemary {
                isolation,
                executable: runner.executable.clone(),
                prefix_directory: prefix::directory_for(&state.prefix()),
            }),
            web_window,
            open_session,
            ..Companions::default()
        },
    )
}

pub fn run_android(
    state: &AppState,
    command: Command,
    first_log_line: &str,
    android_overlay: Option<tempfile::TempDir>,
) -> anyhow::Result<()> {
    vpn_guard::ensure_connected(state)?;
    let log = SessionLog::starting_with(Client::Player, first_log_line)?;
    let open_session = session_vault::open_android(state).context(LOCKED_SIGN_IN)?;
    start_process(
        state,
        Client::Player,
        command,
        log,
        Companions {
            open_session,
            android_overlay,
            ..Companions::default()
        },
    )
}

pub fn run_yx(state: &AppState, command: Command) -> anyhow::Result<()> {
    vpn_guard::ensure_connected(state)?;
    start_process(
        state,
        Client::Player,
        command,
        SessionLog::starting_with("Runtime: yx (experimental)")?,
        Companions {
            yx: true,
            ..Companions::default()
        },
    )
}

fn pacing_log_lines(command: &Command) -> String {
    [
        "ROSEMARY_METAL_PRESENTATION_MODE",
        "ROSEMARY_SWAP_INTERVAL",
        "ROSEMARY_SCREEN_REFRESH_RATE",
        "ROSEMARY_ULOCK_SPINS",
    ]
    .map(|key| {
        let value = command
            .get_envs()
            .find(|(name, _)| *name == key)
            .map(|(_, value)| value.map(OsString::from))
            .unwrap_or_else(|| std::env::var_os(key));
        format!("{key}={value:?}")
    })
    .join("\n")
}

fn start_process(
    state: &AppState,
    client: Client,
    mut command: Command,
    log: SessionLog,
    companions: Companions,
) -> anyhow::Result<()> {
    let Companions {
        yx,
        rosemary,
        web_window,
        open_session,
        android_overlay,
    } = companions;
    let runs_on_rosemary = rosemary.is_some();
    let inside_gamescope = if yx {
        false
    } else if runs_on_rosemary {
        gamescope::is_used(state, client)
    } else {
        gamescope::is_used_on_android(state)
    };
    let gamescope_session = if inside_gamescope {
        match tempfile::Builder::new()
            .prefix("xylarblox-gamescope-")
            .tempdir()
        {
            Ok(session) => Some(session),
            Err(error) => {
                if let Some(open_session) = open_session {
                    open_session.close(true)?;
                }
                return Err(error).context("Couldn't create the Gamescope session directory");
            }
        }
    } else {
        None
    };
    if let Some(session) = &gamescope_session {
        command.env(gamescope::SESSION_DIRECTORY, session.path());
    }

    let SessionLog {
        output,
        errors: mut log,
        read: log_reader,
    } = log;
    let web_window =
        web_window.and_then(|web_window| start_web_window(web_window, &mut command, &mut log));

    command
        .stdin(Stdio::null())
        .stdout(output)
        .stderr(log)
        .process_group(0);
    cpu_limit::limit(&mut command, state.cpu_core_limit());
    if state.forbid_core_dumps() {
        core_dumps::forbid(&mut command);
    }
    end_when_xylarblox_ends(&mut command);
    let ready_pipe = if yx {
        let (reader, writer) = std::io::pipe()?;
        let fd = writer.as_raw_fd();
        command.env("YX_READY", fd.to_string());
        unsafe {
            command.pre_exec(move || {
                if nix::libc::fcntl(fd, nix::libc::F_SETFD, 0) == -1 {
                    return Err(std::io::Error::last_os_error());
                }
                Ok(())
            });
        }
        Some((reader, writer))
    } else {
        None
    };
    let started_at = Instant::now();

    let mut child = match command.spawn() {
        Ok(child) => child,
        Err(error) => {
            if let Some(open_session) = open_session {
                open_session.close(true)?;
            }
            return Err(error)
                .with_context(|| format!("{} failed to start", command.get_program().display()));
        }
    };
    let process = child.id() as i32;
    RUNNING_ROBLOX.with_borrow_mut(|running| {
        running.push(RunningRoblox {
            client,
            process_group: process,
            gamescope_directory: gamescope_session
                .as_ref()
                .map(|session| session.path().to_owned()),
            rosemary,
        });
    });
    remember_who_shares_the_server();
    state.set_client_graphics_started(client, false);
    state.set_client_running(client, true);
    RUNNING_ROBLOX.replace(Some(RunningRoblox {
        process_group: process,
        gamescope_directory: gamescope_session
            .as_ref()
            .map(|session| session.path().to_owned()),
        rosemary,
    }));
    state.set_roblox_graphics_started(false);
    state.set_running_client(client);
    state.set_running(true);
    if let Some((mut reader, writer)) = ready_pipe {
        drop(writer);
        let (sender, receiver) = async_channel::bounded(1);
        std::thread::spawn(move || {
            let mut shown = [0];
            let ready = reader.read_exact(&mut shown).is_ok() && shown == *b"k";
            let _ = sender.send_blocking(ready);
        });
        let state = state.clone();
        glib::spawn_future_local(async move {
            if matches!(receiver.recv().await, Ok(true)) && is_still_running(process) {
                state.set_roblox_graphics_started(true);
            }
        });
    }
    vpn_guard::close_roblox_without_a_vpn(state);
    memory_limit::close_roblox_above_the_limit(state, client, process);
    if tuning(state).spends_more_processor_power() {
        power_profile::hold_fastest();
    }
    if (runs_on_rosemary || yx)
        && state.game_mode()
        && !launch_wrapper_for(state, client).contains(game_mode::WRAPPER)
    {
        game_mode::start_for(process);
    }

    let roblox_exited = Arc::new(AtomicBool::new(false));
    let output_finished =
        live_log::follow_until_done(state, client, log_reader, roblox_exited.clone());
    let measure = state.session_reports() && client == Client::Player;

    let (exit_sender, exit_receiver) = async_channel::bounded(1);
    std::thread::spawn(move || {
        let report = super::session_report::wait(&mut child, started_at, measure);
        let process_exited_cleanly = report.status.is_some_and(|status| status.success());
        let exited_cleanly = gamescope_session
            .as_ref()
            .map_or(process_exited_cleanly, |session| {
                gamescope::roblox_exited_cleanly(session.path(), process_exited_cleanly)
            });
        drop(web_window);
        drop(android_overlay);
        roblox_exited.store(true, Ordering::Release);
        let _ = exit_sender.send_blocking((exited_cleanly, report));
    });

    let state = state.clone();
    glib::spawn_future_local(async move {
        let outcome = exit_receiver.recv().await.ok();
        let exited_cleanly = outcome.as_ref().is_none_or(|(clean, _)| *clean);
        let server_is_still_used =
            RUNNING_ROBLOX.with_borrow(|running| shares_server(running, client));
        RUNNING_ROBLOX.with_borrow_mut(|running| running.retain(|roblox| roblox.client != client));
        remember_who_shares_the_server();
        if !is_anything_running() {
            power_profile::release();
            game_mode::stop();
        }
        let _ = output_finished.await;
        if !server_is_still_used {
        if !yx {
            clean_up(&state, runs_on_rosemary).await;
        }
        lock_session(&state, open_session).await;
        let was_asked_to_stop = state.is_stopping(client);
        if client == Client::Player {
            side_windows::wait_until_closed(&state).await;
        }
        let crashed = !exited_cleanly && !was_asked_to_stop;
        let mut mods_are_to_blame = false;
        if client == Client::Player {
            let duration = outcome
                .as_ref()
                .map_or_else(|| started_at.elapsed(), |(_, report)| report.elapsed);
            state.set_playtime_seconds(state.playtime_seconds() + duration.as_secs());
            mods_are_to_blame = runs_on_rosemary && report_mods_set_aside(&state, crashed);
        }
        if let Some((_, report)) = outcome {
            if measure && state.session_reports() {
                report.show(
                    &state,
                    if yx {
                        "yx"
                    } else if runs_on_rosemary {
                        "Rosemary"
                    } else {
                        "Android"
                    },
                );
            }
            if crashed && !mods_are_to_blame {
                state.set_launch_problem_client(client);
                state.set_launch_problem_after_opening(state.has_graphics_started(client));
                state.report_launch_problem(&report.analyze(&log_of(&state, client)));
            }
        }
        state.set_client_stopping(client, false);
        state.set_client_running(client, false);
        state.set_client_graphics_started(client, false);
        super::refresh(&state);
    });

    Ok(())
}

async fn clean_up(state: &AppState, runs_on_rosemary: bool) {
    let wanted = if runs_on_rosemary {
        Cleanup::wanted_by(state)
    } else {
        Cleanup::wanted_on_android(state)
    };
    let Some(cleanup) = wanted else {
        return;
    };
    let failures = gio::spawn_blocking(move || cleanup.run())
        .await
        .unwrap_or_else(|_| vec!["The cleanup stopped unexpectedly.".to_owned()]);
    if !failures.is_empty() {
        state.report_error(&format!(
            "Some of Roblox's files are still there:\n{}",
            failures.join("\n")
        ));
    }
}

pub async fn lock_session(state: &AppState, open_session: Option<OpenSession>) {
    let Some(open_session) = open_session else {
        return;
    };
    let stays_encrypted = state.encrypt_session();
    let locked = gio::spawn_blocking(move || open_session.close(stays_encrypted))
        .await
        .unwrap_or_else(|_| Err(anyhow::anyhow!("The encryption stopped unexpectedly.")));
    if let Err(error) = locked {
        state.report_error(&format!(
            "Your Roblox sign-in couldn't be encrypted again: {error:#}"
        ));
    }
}

pub fn start_web_window(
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

fn report_mods_set_aside(state: &AppState, crashed: bool) -> bool {
    let set_aside = mods::finish_session(crashed);
    if set_aside.is_empty() {
        return false;
    }
    state.report_error(&format!(
        "Roblox crashed right after you added mods, so these are switched off for now: {}. Settings lets you switch them back on.",
        set_aside.join(", ")
    ));
    true
}

pub fn hand_to_running_roblox(client: Client, link: &str) -> anyhow::Result<()> {
    RUNNING_ROBLOX.with_borrow(|running| {
        let rosemary = running
            .iter()
            .find(|roblox| roblox.client == client)
            .and_then(|roblox| roblox.rosemary.as_ref())
            .context("Roblox isn't running.")?;
        let mut handover = second_launch(
            &rosemary.isolation,
            &rosemary.executable,
            &roblox::app_path(client),
            rosemary.prefix_directory.as_deref(),
            link,
        );
        let mut handover = handover
            .spawn()
            .context("Roblox didn't receive the sign-in")?;
        std::thread::spawn(move || handover.wait());
        Ok(())
    })
}

fn second_launch(
    isolation: &[OsString],
    rosemary: &Path,
    app: &Path,
    prefix_directory: Option<&Path>,
    link: &str,
) -> Command {
    let mut command = command_through(isolation, rosemary, Vec::new());
    command
        .arg(app)
        .arg(link)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    drop_variables_only_xylarblox_needs(&mut command);
    if let Some(prefix_directory) = prefix_directory {
        command.env(PREFIX_VARIABLE, prefix_directory);
    }
    command
}

pub fn stop_roblox(client: Client) {
    RUNNING_ROBLOX.with_borrow(|running| {
        let Some(running_roblox) = running.iter().find(|roblox| roblox.client == client) else {
            return;
        };

        let process_group = running_roblox.process_group;
        if let Some(directory) = &running_roblox.gamescope_directory {
            stop_inside_gamescope(process_group, directory.clone());
            return;
        }
        signal_process_group(process_group, Signal::SIGTERM);
        glib::timeout_add_local_once(FORCE_STOP_DELAY, move || {
            if is_still_running(process_group) {
                signal_process_group(process_group, Signal::SIGKILL);
            }
        });

        let Some(rosemary) = &running_roblox.rosemary else {
            return;
        };
        if shares_server(running, client) {
            return;
        }
        let mut stop_prefix_server = Command::new(&rosemary.executable);
        stop_prefix_server
            .args(["server", "--stop"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        if let Some(prefix_directory) = &rosemary.prefix_directory {
            stop_prefix_server.env(PREFIX_VARIABLE, prefix_directory);
        }
        if let Ok(mut stopping) = stop_prefix_server.spawn() {
            std::thread::spawn(move || stopping.wait());
        }
    });
}

pub fn has_primary_process() -> bool {
    RUNNING_ROBLOX.with_borrow(Option::is_some)
}

fn stop_inside_gamescope(process_group: i32, directory: PathBuf) {
    if !gamescope::signal_game(&directory, process_group, Signal::SIGTERM) {
        let directory = directory.clone();
        let until = Instant::now() + FORCE_STOP_DELAY;
        glib::timeout_add_local(Duration::from_millis(100), move || {
            if !is_still_running(process_group)
                || Instant::now() >= until
                || gamescope::signal_game(&directory, process_group, Signal::SIGTERM)
            {
                return glib::ControlFlow::Break;
            }
            glib::ControlFlow::Continue
        });
    }
    glib::timeout_add_local_once(FORCE_STOP_DELAY, move || {
        if !is_still_running(process_group) {
            return;
        }
        gamescope::signal_game(&directory, process_group, Signal::SIGKILL);
        glib::timeout_add_local_once(Duration::from_secs(2), move || {
            if is_still_running(process_group) {
                signal_process_group(process_group, Signal::SIGTERM);
                glib::timeout_add_local_once(Duration::from_secs(2), move || {
                    if is_still_running(process_group) {
                        signal_process_group(process_group, Signal::SIGKILL);
                    }
                });
            }
        });
    });
}

fn is_still_running(process_group: i32) -> bool {
    RUNNING_ROBLOX.with_borrow(|running| {
        running
            .iter()
            .any(|roblox| roblox.process_group == process_group)
    })
}

pub fn signal_process_group(process_group: i32, signal: Signal) {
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
            (!found).then(|| format!("No program called {program} was found in PATH."))
        }
    }
}

fn full_size_opengl_images(player_chose_mesa_extensions: bool) -> Vec<(&'static str, String)> {
    let mut environment = vec![("ROSEMARY_GL_HOST_FEATURES", "1".to_owned())];
    if !player_chose_mesa_extensions {
        environment.push((
            MESA_EXTENSIONS_VARIABLE,
            WITHOUT_TEXTURE_FORMATS_DESKTOP_CARDS_EMULATE.to_owned(),
        ));
    }
    environment
}

pub fn renderer_for(state: &AppState, client: Client) -> Renderer {
    if client == Client::Player
        && gpus::cannot_draw_with_vulkan(&state.available_gpus(), &state.gpu())
    {
        return Renderer::OpenGl;
    }
    match state.renderer() {
        Renderer::Automatic
            if client == Client::Player
                && (gpus::are_all_older_built_in_amd(&state.available_gpus())
                    || gpus::iris_pro_5200_selected(&state.available_gpus(), &state.gpu())) =>
        {
            Renderer::OpenGl
        }
        Renderer::Automatic => Renderer::Metal,
        chosen => chosen,
    }
}

fn flags_for_renderer(renderer: Renderer, flags: FastFlags) -> (FastFlags, Vec<&'static str>) {
    match renderer {
        Renderer::Automatic | Renderer::Metal => performance::without_renderer_flags(flags),
        Renderer::OpenGl => (flags, Vec::new()),
    }
}

pub fn tuning(state: &AppState) -> performance::Tuning {
    let available_cores = std::thread::available_parallelism().map_or(1, |cores| cores.get());
    let usable_cores = match state.cpu_core_limit() as usize {
        0 => available_cores,
        limit => limit.min(available_cores),
    };
    performance::Tuning {
        boost: state.performance_boost(),
        usable_cores,
        discrete_gpu: gpus::is_discrete(&state.gpu()),
    }
}

fn rosemary_command(
    state: &AppState,
    client: Client,
    rosemary: &Path,
    environment: Vec<(String, String)>,
    prefix_directory: Option<&Path>,
) -> anyhow::Result<Command> {
    let mut words: Vec<OsString> = launch_wrapper_words(&launch_wrapper_for(state, client))?
        .into_iter()
        .map(OsString::from)
        .collect();
    let inside_gamescope = gamescope::is_used(state, client);
    if inside_gamescope {
        words.extend(gamescope::command_words(state, rosemary)?);
    }
    words.extend(isolation_words(state, client, rosemary, prefix_directory)?);
    let chosen_by_user = match client {
        Client::Player => state.environment_variables(),
        Client::Studio => state.studio_environment_variables(),
    };
    let (only_for_rosemary, for_wrappers_too): (Vec<_>, Vec<_>) =
        environment.into_iter().partition(|(name, _)| {
            let is_for_the_game = VARIABLES_THAT_BREAK_WRAPPERS.contains(&name.as_str())
                || (inside_gamescope && name == MANGOHUD_VARIABLE);
            is_for_the_game
                && !chosen_by_user
                    .enabled()
                    .any(|variable| variable.name == *name)
        });
    let mut command = command_through(&words, rosemary, only_for_rosemary);
    drop_variables_only_xylarblox_needs(&mut command);
    drop_inherited_allocator_settings(&mut command);
    command.envs(for_wrappers_too);
    Ok(command)
}

pub fn launch_wrapper_for(state: &AppState, client: Client) -> String {
    match client {
        Client::Player => state.launch_wrapper(),
        Client::Studio => state.studio_launch_wrapper(),
    }
}

fn isolation_words(
    state: &AppState,
    client: Client,
    rosemary: &Path,
    prefix_directory: Option<&Path>,
) -> anyhow::Result<Vec<OsString>> {
    if !state.isolate_files() || client == Client::Studio || state.vr() {
        return Ok(Vec::new());
    }
    let prefix_directory = prefix_directory.context("The prefix couldn't be found.")?;
    file_isolation::command_words(rosemary, prefix_directory, state.isolate_desktop())
}

pub fn command_through(
    words: &[OsString],
    rosemary: &Path,
    only_for_rosemary: Vec<(String, String)>,
) -> Command {
    let Some((program, arguments)) = words.split_first() else {
        let mut command = Command::new(rosemary);
        drop_inherited_allocator_settings(&mut command);
        command.envs(only_for_rosemary);
        return command;
    };
    let mut command = Command::new(program);
    command.args(arguments);
    if !only_for_rosemary.is_empty() {
        command.arg("env").args(
            only_for_rosemary
                .into_iter()
                .map(|(name, value)| format!("{name}={value}")),
        );
    }
    command.arg(rosemary);
    command
}

pub fn drop_variables_only_xylarblox_needs(command: &mut Command) {
    command.env_remove(GIO_MODULES_VARIABLE);
    if std::env::var_os("APPDIR").is_some() {
        for variable in VIDEO_VARIABLES_OF_THE_APPIMAGE {
            command.env_remove(variable);
        }
    }
}

fn drop_inherited_allocator_settings(command: &mut Command) {
    for (name, _) in std::env::vars_os().filter(|(name, _)| is_allocator_setting(name)) {
        if !command.get_envs().any(|(chosen, _)| chosen == name) {
            command.env_remove(name);
        }
    }
}

fn is_allocator_setting(name: &OsStr) -> bool {
    name.as_encoded_bytes()
        .get(..ALLOCATOR_VARIABLES_PREFIX.len())
        .is_some_and(|start| start.eq_ignore_ascii_case(ALLOCATOR_VARIABLES_PREFIX.as_bytes()))
}

pub fn launch_wrapper_words(wrapper: &str) -> anyhow::Result<Vec<String>> {
    shlex::split(wrapper).context("A quote in the launch wrapper is missing its closing pair.")
}

pub fn end_when_xylarblox_ends(command: &mut Command) {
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
) -> anyhow::Result<Vec<(String, String)>> {
    let mut environment = match client {
        Client::Player => tuning(state).environment(),
        Client::Studio => Vec::new(),
    };

    if client == Client::Player && std::env::var_os("ROSEMARY_GAME_INPUT").is_none() {
        environment.push(("ROSEMARY_GAME_INPUT", "1".to_owned()));
    }
    if let Some(prefix_directory) = prefix::directory_for(&state.prefix()) {
        environment.push((PREFIX_VARIABLE, prefix_directory.display().to_string()));
        environment.push(("ROSEMARY_PREFIX_SETUP", "download".to_owned()));
    }

    let (swap_interval, presentation_mode) = if gamescope::limits_fps(state, client) {
        (SwapInterval::VSync, PresentationMode::Fifo)
    } else {
        (state.opengl_swap_interval(), state.presentation_mode())
    };
    if vr_session.is_some() || renderer_for(state, client) == Renderer::OpenGl {
        environment.push((VULKAN_DRIVERS_VARIABLE, "/dev/null".to_owned()));
        if let Some(swap_interval) = swap_interval_value(swap_interval) {
            environment.push(("ROSEMARY_SWAP_INTERVAL", swap_interval.to_owned()));
        }
        if client == Client::Player {
            environment.push(("ROSEMARY_GL_PERSISTENT_UNIFORMS", "1".to_owned()));
        }
        if client == Client::Player && vr_session.is_none() {
            environment.extend(full_size_opengl_images(
                std::env::var_os(MESA_EXTENSIONS_VARIABLE).is_some(),
            ));
        }
        if !vr_session.is_some_and(VrSession::runs_on_zink) {
            environment.extend(gpus::opengl_environment(
                &state.gpu(),
                state.performance_boost() || vr_session.is_some(),
            ));
        } else if let Some(device) = gpus::device_select_value(&state.gpu()) {
            environment.push(("MESA_VK_DEVICE_SELECT", device.to_owned()));
        }
    } else {
        if let Some(presentation_mode) = presentation_mode_value(presentation_mode) {
            environment.push((
                "ROSEMARY_METAL_PRESENTATION_MODE",
                presentation_mode.to_owned(),
            ));
        }
        if let Some(device) = gpus::device_select_value(&state.gpu()) {
            environment.push(("MESA_VK_DEVICE_SELECT", device.to_owned()));
            environment.push(("MESA_VK_DEVICE_SELECT_FORCE_DEFAULT_DEVICE", "1".to_owned()));
        }
        if client == Client::Player {
            if std::env::var_os("ROSEMARY_PRESERVE_DEPTH").is_none() {
                environment.push(("ROSEMARY_PRESERVE_DEPTH", "1".to_owned()));
            }
            environment.extend(vkintox::environment(state)?);
        }
    }

    if let Some(megabytes) = video_memory_value(state.video_memory_mb()) {
        environment.push(("ROSEMARY_VIDEO_MEMORY_MB", megabytes));
    }

    if client == Client::Player {
        environment.extend(memory_savings(
            total_memory_mib(),
            gpus::are_all_older_built_in_amd(&state.available_gpus()),
        ));
    }

    let inside_gamescope = gamescope::is_used(state, client);
    if state.mangohud()
        && client == Client::Player
        && !(inside_gamescope && gamescope::rosemary_overlay(state))
    {
        environment.push((MANGOHUD_VARIABLE, "1".to_owned()));
        if vr_session.is_none()
            && renderer_for(state, client) == Renderer::OpenGl
            && let Some(libraries) =
                mangohud::preloaded_for_opengl(std::env::var(PRELOAD_VARIABLE).ok())
        {
            environment.push((PRELOAD_VARIABLE, libraries));
        }
    }

    let refresh_rate = guest_refresh_rate(
        state.refresh_rate(),
        player_cap,
        vr_session.is_some(),
        std::env::var_os("ROSEMARY_SCREEN_REFRESH_RATE").is_some(),
    );
    let refresh_rate = refresh_rate.or_else(|| {
        inside_gamescope
            .then(|| gamescope::refresh_rate(state))
            .flatten()
    });
    if let Some(rate) = refresh_rate {
        environment.push(("ROSEMARY_SCREEN_REFRESH_RATE", rate.to_string()));
    }

    if state.controller_deadzone() > 0 {
        environment.push((
            controllers::DEADZONE_VARIABLE,
            state.controller_deadzone().to_string(),
        ));
    }

    if let Some(hosts) = blocked_hosts::chosen_in(state) {
        environment.push((blocked_hosts::BLOCK_HOST_VARIABLE, hosts));
    }

    environment.extend(privacy_limits::environment(state, client));

    environment.extend(window_borders::environment(
        state.title_bar(),
        inside_gamescope,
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

    Ok(environment)
}

fn memory_savings(total_mib: u64, graphics_share_the_memory: bool) -> Vec<(&'static str, String)> {
    let short_of_memory = !has_memory_for_huge_pages(total_mib);
    let mut savings = Vec::new();
    if short_of_memory || graphics_share_the_memory {
        savings.push((FREED_MEMORY_DELAY_VARIABLE, "0".to_owned()));
    }
    if short_of_memory {
        savings.push((HUGE_PAGES_VARIABLE, "0".to_owned()));
    }
    savings
}

fn has_memory_for_huge_pages(total_mib: u64) -> bool {
    total_mib >= LEAST_MEMORY_FOR_HUGE_PAGES_MIB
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
    use crate::state::{EnvironmentVariable, EnvironmentVariables};

    #[test]
    #[ignore = "requires a Rosemary binary, a Mach-O display-link probe and an isolated prefix"]
    fn measures_player_settings_with_rosemary() {
        use crate::state::{RobloxSetting, SettingValue};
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
        for (requested, expected) in [(-1, 60), (120, 120), (144, 144), (173, 173), (237, 237)] {
            super::super::roblox_settings::change(
                &state,
                RobloxSetting::integer("FramerateCap"),
                SettingValue::Integer(requested),
            );
            let (cap, _) = super::super::roblox_settings::launch_settings(&state);
            assert_eq!(cap, Some(requested));
            let output = Command::new(&runner)
                .arg(&guest)
                .envs(rosemary_environment(&state, Client::Player, None, cap).unwrap())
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
    fn older_built_in_amd_graphics_play_with_opengl_and_less_memory() {
        let state: AppState = glib::Object::new();
        let launches_with = |client, name: &str, value: &str| {
            rosemary_environment(&state, client, None, None)
                .unwrap()
                .contains(&(name.to_owned(), value.to_owned()))
        };
        state.set_available_gpus(vec![
            "Automatic".to_owned(),
            "AMD Radeon Graphics (RADV RENOIR) (1002:15e7)".to_owned(),
        ]);
        assert!(launches_with(
            Client::Player,
            VULKAN_DRIVERS_VARIABLE,
            "/dev/null"
        ));
        assert!(launches_with(
            Client::Player,
            "ROSEMARY_GL_PERSISTENT_UNIFORMS",
            "1"
        ));
        assert!(launches_with(
            Client::Player,
            FREED_MEMORY_DELAY_VARIABLE,
            "0"
        ));
        assert!(!launches_with(
            Client::Studio,
            VULKAN_DRIVERS_VARIABLE,
            "/dev/null"
        ));
        assert!(!launches_with(
            Client::Studio,
            FREED_MEMORY_DELAY_VARIABLE,
            "0"
        ));
        assert!(!launches_with(
            Client::Studio,
            "ROSEMARY_GL_PERSISTENT_UNIFORMS",
            "1"
        ));
        state.set_renderer(Renderer::Metal);
        assert!(!launches_with(
            Client::Player,
            VULKAN_DRIVERS_VARIABLE,
            "/dev/null"
        ));
    }

    #[test]
    fn studio_keeps_its_window_and_processor_free_of_player_extras() {
        let state: AppState = glib::Object::new();
        state.set_mangohud(true);
        state.set_performance_boost(true);
        let names: Vec<String> = rosemary_environment(&state, Client::Studio, None, None)
            .unwrap()
            .into_iter()
            .map(|(name, _)| name)
            .collect();
        assert!(!names.iter().any(|name| name == "MANGOHUD"));
        assert!(!names.iter().any(|name| name == "ROSEMARY_ULOCK_SPINS"));
        assert!(!names.iter().any(|name| name == "ROSEMARY_PRESERVE_DEPTH"));
        assert!(!names.iter().any(|name| name == "ROSEMARY_GAME_INPUT"));
        let player = rosemary_environment(&state, Client::Player, None, None).unwrap();
        assert!(player.iter().any(|(name, _)| name == "MANGOHUD"));
    }

    #[test]
    fn huge_pages_need_memory_to_spare() {
        assert!(!has_memory_for_huge_pages(0));
        assert!(!has_memory_for_huge_pages(7_800));
        assert!(!has_memory_for_huge_pages(11_900));
        assert!(has_memory_for_huge_pages(15_324));
    }

    #[test]
    fn computers_short_of_memory_save_it_by_themselves() {
        let names = |total, shared| -> Vec<&str> {
            memory_savings(total, shared)
                .into_iter()
                .map(|(name, _)| name)
                .collect()
        };
        assert_eq!(
            names(7_800, false),
            [FREED_MEMORY_DELAY_VARIABLE, HUGE_PAGES_VARIABLE]
        );
        assert_eq!(names(15_324, true), [FREED_MEMORY_DELAY_VARIABLE]);
        assert!(names(15_324, false).is_empty());
    }

    #[test]
    fn only_allocator_settings_of_the_desktop_are_dropped() {
        for name in ["MIMALLOC_PURGE_DELAY", "mimalloc_arena_reserve"] {
            assert!(is_allocator_setting(OsStr::new(name)), "{name}");
        }
        for name in ["MIMALLOC", "ROSEMARY_HUGE_PAGES", ""] {
            assert!(!is_allocator_setting(OsStr::new(name)), "{name}");
        }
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
            &[],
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
    fn rosemary_comes_last_after_everything_that_wraps_it() {
        let words = ["gamemoderun", "bwrap", "--tmpfs", "/home"].map(OsString::from);
        let command = command_through(&words, Path::new("/rosemary"), Vec::new());
        assert_eq!(command.get_program(), "gamemoderun");
        assert_eq!(
            command.get_args().collect::<Vec<_>>(),
            ["bwrap", "--tmpfs", "/home", "/rosemary"]
        );
        assert_eq!(
            command_through(&[], Path::new("/rosemary"), Vec::new()).get_program(),
            "/rosemary"
        );
    }

    #[test]
    fn opengl_shows_full_size_images_and_metal_is_left_alone() {
        let state: AppState = glib::Object::new();
        let has_host_features = |state: &AppState, client| {
            rosemary_environment(state, client, None, None)
                .unwrap()
                .iter()
                .any(|(name, _)| *name == "ROSEMARY_GL_HOST_FEATURES")
        };
        state.set_renderer(Renderer::OpenGl);
        assert!(has_host_features(&state, Client::Player));
        assert!(!has_host_features(&state, Client::Studio));
        state.set_renderer(Renderer::Metal);
        assert!(!has_host_features(&state, Client::Player));
        assert_eq!(full_size_opengl_images(true).len(), 1);
        assert_eq!(full_size_opengl_images(false).len(), 2);
    }

    #[test]
    fn wrappers_keep_vulkan_while_rosemary_plays_without_it() {
        let state: AppState = glib::Object::new();
        state.set_renderer(Renderer::OpenGl);
        let rosemary = Path::new("/rosemary");
        let command_for = |state: &AppState| {
            let environment = rosemary_environment(state, Client::Player, None, None).unwrap();
            rosemary_command(state, Client::Player, rosemary, environment, None).unwrap()
        };
        let reaches_every_program = |command: &Command| {
            command
                .get_envs()
                .any(|(name, _)| name == VULKAN_DRIVERS_VARIABLE)
        };

        assert!(reaches_every_program(&command_for(&state)));

        state.set_launch_wrapper("gamescope -f --");
        let wrapped = command_for(&state);
        assert!(!reaches_every_program(&wrapped));
        assert_eq!(wrapped.get_program(), "gamescope");
        assert_eq!(
            wrapped.get_args().collect::<Vec<_>>(),
            ["-f", "--", "env", "VK_DRIVER_FILES=/dev/null", "/rosemary"]
        );

        state.set_environment_variables(EnvironmentVariables(vec![EnvironmentVariable {
            name: VULKAN_DRIVERS_VARIABLE.to_owned(),
            value: "/chosen.json".to_owned(),
            enabled: true,
        }]));
        let chosen = command_for(&state);
        assert!(chosen.get_envs().any(|(name, value)| {
            name == VULKAN_DRIVERS_VARIABLE && value == Some("/chosen.json".as_ref())
        }));
        assert!(!chosen.get_args().any(|argument| argument == "env"));
    }

    #[test]
    fn rosemary_controls_its_own_relative_cursor_even_in_gamescope() {
        let state: AppState = glib::Object::new();
        let hides = |state: &AppState, client| {
            rosemary_environment(state, client, None, None)
                .unwrap()
                .iter()
                .any(|(name, _)| name == gamescope::HIDDEN_CURSOR_LETS_IT_LOCK_THE_MOUSE.0)
        };
        assert!(!hides(&state, Client::Player));
        state.set_gamescope(true);
        assert!(!hides(&state, Client::Player));
        assert!(!hides(&state, Client::Studio));
    }

    #[test]
    fn gamescope_overlay_never_also_preloads_mangohud_into_rosemary() {
        let state: AppState = glib::Object::new();
        state.set_gamescope(true);
        state.set_gamescope_extra_options("--mangoapp");
        state.set_mangohud(true);
        for renderer in [Renderer::OpenGl, Renderer::Metal] {
            state.set_renderer(renderer);
            let env = rosemary_environment(&state, Client::Player, None, None).unwrap();
            assert!(!env.iter().any(|(key, value)| key == "MANGOHUD"
                || (key == "LD_PRELOAD" && value.contains("MangoHud"))));
        }
    }

    #[test]
    fn the_gamescope_limiter_makes_roblox_wait_for_it() {
        let state: AppState = glib::Object::new();
        state.set_gamescope(true);
        state.set_gamescope_fps_limit(90);
        let sent = |state: &AppState, wanted: &str| {
            rosemary_environment(state, Client::Player, None, None)
                .unwrap()
                .into_iter()
                .find_map(|(name, value)| (name == wanted).then_some(value))
        };
        for (renderer, variable) in [
            (Renderer::OpenGl, "ROSEMARY_SWAP_INTERVAL"),
            (Renderer::Metal, "ROSEMARY_METAL_PRESENTATION_MODE"),
        ] {
            state.set_renderer(renderer);
            state.set_gamescope_limits_fps(false);
            assert_eq!(sent(&state, variable), None);
            state.set_gamescope_limits_fps(true);
            assert!(sent(&state, variable).is_some());
        }
        assert_eq!(
            sent(&state, "ROSEMARY_SCREEN_REFRESH_RATE").as_deref(),
            Some("90")
        );
    }

    #[test]
    fn studio_and_vr_are_never_isolated() {
        let state: AppState = glib::Object::new();
        state.set_isolate_files(true);
        let rosemary = Path::new("/rosemary");
        assert!(
            isolation_words(&state, Client::Studio, rosemary, None)
                .unwrap()
                .is_empty()
        );
        state.set_vr(true);
        assert!(
            isolation_words(
                &state,
                Client::Player,
                rosemary,
                prefix::location_of(&state.prefix()).as_deref(),
            )
            .unwrap()
            .is_empty()
        );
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
