use super::{launch, neural_rendering, session_vault, touchpad, touchpad_scroll};
use crate::state::{AUTOMATIC_SIZE, AppState, Client, NO_FPS_LIMIT, SHARPEST};
use crate::utils::{find_in_path, is_executable_file};
use anyhow::Context;
use gtk::prelude::*;
use gtk::{gdk, gio, glib};
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

mod motion_blur;

pub fn has_custom_effect(text: &str) -> bool {
    extra_options(text).is_ok_and(|args| motion_blur::overridden(&args))
}

const PROGRAM: &str = "gamescope";
const FLATPAK_PROGRAM: &str = "/usr/lib/extensions/vulkan/gamescope/bin/gamescope";
pub const HIDDEN_CURSOR_LETS_IT_LOCK_THE_MOUSE: (&str, &str) =
    ("SDL_MOUSE_RELATIVE_CURSOR_VISIBLE", "0");
pub const SESSION_DIRECTORY: &str = "XYLARBLOX_GAMESCOPE_SESSION_DIRECTORY";
const BACKEND_OPTION: &str = "--backend";
const BACKEND_THAT_TEARS_BUT_HAS_TOUCHPADS_AND_VULKAN_LAYERS: &str = "sdl";
const SUCCESS: &str = "0";
pub const KEEP_SERVER_MARKER: &str = "keep-server";
const RUN_AND_SAVE_EXIT_STATUS: &str = r#"directory=${XYLARBLOX_GAMESCOPE_SESSION_DIRECTORY-}
unset XYLARBLOX_GAMESCOPE_SESSION_DIRECTORY
if [ -n "$directory" ]; then
    parent_of_reaper() { sed -n 's/^PPid:[[:space:]]*//p' "/proc/$PPID/status"; }
    gamescope=$(parent_of_reaper)
    trap 'asked_to_close=yes' TERM
    "$@" &
    game=$!
    printf '%s\n' "$game" > "$directory/pid"
    wait "$game"
    status=$?
    if [ "${asked_to_close-}" ]; then
        wait "$game" 2>/dev/null
        if [ -n "$gamescope" ] && [ "$(parent_of_reaper)" = "$gamescope" ]; then
            status=0
        fi
    fi
    rm -f -- "$directory/pid"
    printf '%s\n' "$status" > "$directory/status"
else
    "$@"
    status=$?
fi
if [ -n "$0" ] && [ ! -e "$directory/keep-server" ]; then
    "$0" server --stop > /dev/null 2>&1
fi
exit "$status""#;
const PRELOAD_VARIABLE: &str = "LD_PRELOAD";
const PERFORMANCE_OVERLAY: &str = "mangoapp";

#[derive(Clone, Copy)]
struct Screen {
    width: u32,
    height: u32,
    refresh_rate: Option<u32>,
}

pub fn is_installed() -> bool {
    program().is_some()
}

pub fn needs_the_tearing_backend_to_scroll() -> bool {
    touchpad::is_present()
        && program().is_some_and(|program| !touchpad_scroll::works_with(&program))
}

pub fn is_used(state: &AppState, client: Client) -> bool {
    state.gamescope()
        && client == Client::Player
        && !state.vr()
        && !launch::launch_wrapper_for(state, client).contains(PROGRAM)
}

pub fn is_used_on_android(state: &AppState) -> bool {
    is_used_for_android_account(state, &state.android_account())
}

pub fn is_used_for_android_account(state: &AppState, account: &str) -> bool {
    is_wanted_on_android(state) && session_vault::is_signed_in_on_android(account)
}

fn is_wanted_on_android(state: &AppState) -> bool {
    state.gamescope() && !state.launch_wrapper().contains(PROGRAM)
}

pub fn command_words(state: &AppState, rosemary: &Path) -> anyhow::Result<Vec<OsString>> {
    let extra = extra_options(&state.gamescope_extra_options())?;
    let options = rosemary_options(&extra, rosemary_overlay(state));
    words_running(state, &options, rosemary)
}

fn rosemary_options(extra: &[String], overlay: bool) -> Vec<&'static str> {
    const KEEP_CURSOR_VISIBLE_MS: &str = "2147483647";
    let mut options = Vec::new();
    if overlay && !extra.iter().any(|arg| arg == "--mangoapp") {
        options.push("--mangoapp");
    }
    if !extra
        .iter()
        .any(|arg| arg.starts_with("-C") || arg.starts_with("--hide-cursor-delay"))
    {
        options.extend(["--hide-cursor-delay", KEEP_CURSOR_VISIBLE_MS]);
    }
    options
}

pub fn rosemary_overlay(state: &AppState) -> bool {
    let extra = extra_options(&state.gamescope_extra_options()).unwrap_or_default();
    use_mangoapp(
        state.mangohud(),
        has_performance_overlay(),
        extra.iter().any(|arg| arg == "--mangoapp"),
        state
            .environment_variables()
            .enabled()
            .any(|v| v.name == "MANGOHUD")
            || std::env::var_os("MANGOHUD").is_some(),
    )
}

fn use_mangoapp(enabled: bool, available: bool, explicit: bool, custom: bool) -> bool {
    explicit || (enabled && available && !custom)
}

pub fn command_words_on_android(state: &AppState) -> anyhow::Result<Vec<OsString>> {
    let overlay: &[&str] = if state.android_mangohud() && has_performance_overlay() {
        &["--mangoapp"]
    } else {
        &[]
    };
    words_running(state, overlay, Path::new(""))
}

fn has_performance_overlay() -> bool {
    find_in_path(PERFORMANCE_OVERLAY).is_some()
}

fn words_running(
    state: &AppState,
    more_options: &[&str],
    script_name: &Path,
) -> anyhow::Result<Vec<OsString>> {
    let program = program().context(
        "Gamescope isn't installed. Install the gamescope package, or turn it off in Settings.",
    )?;
    let neural_rendering = neural_rendering::is_used(state);
    let backend = backend_words(
        state,
        neural_rendering,
        needs_the_tearing_backend_to_scroll(),
    );
    let (mut words, before_roblox) = if backend.is_empty() && touchpad_scroll::works_with(&program)
    {
        match touchpad_scroll::preload(preloaded_by_user(state)) {
            Ok(preload) => (preload.before_gamescope, preload.before_roblox),
            Err(error) => {
                eprintln!("Touchpads can't scroll inside Gamescope: {error:#}");
                Default::default()
            }
        }
    } else {
        Default::default()
    };
    let mut launch_options = options(state, current_screen())?;
    motion_blur::append(
        &mut launch_options,
        state.gamescope_motion_blur(),
        &program,
        &glib::home_dir(),
    )?;
    words.extend(words_starting(program, neural_rendering));
    words.extend(backend.iter().map(Into::into));
    words.extend(launch_options.into_iter().map(OsString::from));
    words.extend(more_options.iter().map(Into::into));
    words.push("--".into());
    words.extend(before_roblox);
    words.extend(words_keeping_neural_rendering_out_of_roblox(
        neural_rendering,
    ));
    words.extend(["sh", "-c", RUN_AND_SAVE_EXIT_STATUS].map(Into::into));
    words.push(script_name.into());
    Ok(words)
}

fn preloaded_by_user(state: &AppState) -> Option<String> {
    state
        .environment_variables()
        .enabled()
        .find(|variable| variable.name == PRELOAD_VARIABLE)
        .map(|variable| variable.value.clone())
}

fn backend_words(
    state: &AppState,
    neural_rendering: bool,
    needed_to_scroll: bool,
) -> &'static [&'static str] {
    let scrolls_with_touchpad = needed_to_scroll && state.gamescope_scrolls_with_touchpad();
    if (neural_rendering || scrolls_with_touchpad)
        && !state.gamescope_extra_options().contains(BACKEND_OPTION)
    {
        &[
            BACKEND_OPTION,
            BACKEND_THAT_TEARS_BUT_HAS_TOUCHPADS_AND_VULKAN_LAYERS,
        ]
    } else {
        &[]
    }
}

fn words_starting(program: PathBuf, neural_rendering: bool) -> Vec<OsString> {
    let mut words: Vec<OsString> = Vec::new();
    if neural_rendering {
        words.extend([
            "env".into(),
            format!("{}=1", neural_rendering::SWITCH_VARIABLE).into(),
        ]);
    }
    words.push(program.into_os_string());
    words
}

fn words_keeping_neural_rendering_out_of_roblox(neural_rendering: bool) -> Vec<OsString> {
    if neural_rendering {
        ["env", "-u", neural_rendering::SWITCH_VARIABLE]
            .map(Into::into)
            .to_vec()
    } else {
        Vec::new()
    }
}

pub fn limits_fps(state: &AppState, client: Client) -> bool {
    state.gamescope_limits_fps() && is_used(state, client)
}

pub fn refresh_rate(state: &AppState) -> Option<u32> {
    let limit = state.gamescope_fps_limit();
    if state.gamescope_limits_fps() && limit != NO_FPS_LIMIT {
        Some(limit)
    } else {
        current_screen()?.refresh_rate
    }
}

pub fn roblox_exited_cleanly(directory: &Path, gamescope_exited_cleanly: bool) -> bool {
    exited_cleanly(&directory.join("status"), gamescope_exited_cleanly)
}

fn exited_cleanly(status_file: &Path, gamescope_exited_cleanly: bool) -> bool {
    fs::read_to_string(status_file)
        .map_or(gamescope_exited_cleanly, |status| status.trim() == SUCCESS)
}

fn options(state: &AppState, screen: Option<Screen>) -> anyhow::Result<Vec<String>> {
    let mut options = Vec::new();
    let mut add_number = |option: &str, number: u32| {
        if number > 0 {
            options.extend([option.to_owned(), number.to_string()]);
        }
    };

    let screen_size = screen.map_or((AUTOMATIC_SIZE, AUTOMATIC_SIZE), |screen| {
        (screen.width, screen.height)
    });
    let upscaling = state.gamescope_upscaling();
    let chosen_output = (
        state.gamescope_output_width(),
        state.gamescope_output_height(),
    );
    let chosen_game = (state.gamescope_game_width(), state.gamescope_game_height());
    let output = if upscaling {
        chosen_or(chosen_output, screen_size)
    } else {
        screen_size
    };
    let game = if upscaling {
        chosen_or(chosen_game, output)
    } else {
        output
    };
    add_number("-W", output.0);
    add_number("-H", output.1);
    add_number("-w", game.0);
    add_number("-h", game.1);
    if state.gamescope_limits_fps() {
        add_number("-r", state.gamescope_fps_limit());
        add_number("-o", state.gamescope_unfocused_fps_limit());
    }

    if upscaling {
        let upscaler = state.gamescope_upscaler();
        options.extend(upscaler.gamescope_options().iter().map(ToString::to_string));
        if upscaler.can_sharpen() {
            let softness = SHARPEST.saturating_sub(state.gamescope_sharpness());
            options.extend(["--sharpness".to_owned(), softness.to_string()]);
        }
    }
    options.extend(
        state
            .gamescope_window()
            .gamescope_option()
            .map(str::to_owned),
    );
    if !state.gamescope_frees_mouse() {
        options.push("--force-grab-cursor".to_owned());
    }
    if state.gamescope_adaptive_sync() {
        options.push("--adaptive-sync".to_owned());
    }
    options.extend(extra_options(&state.gamescope_extra_options())?);
    Ok(options)
}

fn chosen_or(chosen: (u32, u32), fallback: (u32, u32)) -> (u32, u32) {
    if chosen == (AUTOMATIC_SIZE, AUTOMATIC_SIZE) {
        fallback
    } else {
        chosen
    }
}

fn extra_options(text: &str) -> anyhow::Result<Vec<String>> {
    let options = shlex::split(text)
        .context("A quote in the Gamescope options is missing its closing pair.")?;
    anyhow::ensure!(
        !options.iter().any(|option| option == "--"),
        "Leave out -- from the Gamescope options. XylarBlox adds it for you."
    );
    Ok(options)
}

pub fn extra_options_problem(text: &str) -> Option<String> {
    extra_options(text).err().map(|error| error.to_string())
}

pub fn screen_size() -> Option<(u32, u32)> {
    current_screen().map(|screen| (screen.width, screen.height))
}

fn current_screen() -> Option<Screen> {
    let display = gdk::Display::default()?;
    let monitor = gio::Application::default()
        .and_downcast::<gtk::Application>()
        .and_then(|application| application.windows().into_iter().next())
        .and_then(|window| window.surface())
        .and_then(|surface| display.monitor_at_surface(&surface))
        .or_else(|| display.monitors().item(0).and_downcast())?;
    let size = monitor.geometry();
    let in_pixels = |length: i32| (f64::from(length) * monitor.scale()).round() as u32;
    let refresh_rate = (f64::from(monitor.refresh_rate()) / 1000.0).round() as u32;
    Some(Screen {
        width: in_pixels(size.width()),
        height: in_pixels(size.height()),
        refresh_rate: (refresh_rate > 0).then_some(refresh_rate),
    })
}

fn program() -> Option<PathBuf> {
    find_in_path(PROGRAM).or_else(|| {
        Some(PathBuf::from(FLATPAK_PROGRAM)).filter(|program| is_executable_file(program))
    })
}

pub fn signal_game(directory: &Path, process_group: i32, signal: nix::sys::signal::Signal) -> bool {
    use nix::unistd::{Pid, getpgid};
    let Some(pid) = fs::read_to_string(directory.join("pid"))
        .ok()
        .and_then(|value| value.trim().parse::<i32>().ok())
        .filter(|&value| value > 1 && value != process_group)
        .map(Pid::from_raw)
    else {
        return false;
    };
    getpgid(Some(pid)).ok() == Some(Pid::from_raw(process_group))
        && nix::sys::signal::kill(pid, signal).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::{GamescopeWindow, Upscaler};
    use std::os::unix::fs::PermissionsExt;
    use std::process::Command;
    use std::time::Duration;

    const FULL_HD: Screen = Screen {
        width: 1920,
        height: 1080,
        refresh_rate: Some(144),
    };

    #[test]
    fn gamescope_owns_the_overlay_only_when_available_or_explicit() {
        assert!(use_mangoapp(true, true, false, false));
        assert!(use_mangoapp(true, false, true, false));
        assert!(!use_mangoapp(false, true, false, false));
        assert!(!use_mangoapp(true, false, false, false));
        assert!(!use_mangoapp(true, true, false, true));
    }

    #[test]
    fn gamescope_keeps_the_reticle_and_respects_user_overrides() {
        assert_eq!(
            rosemary_options(&[], true),
            ["--mangoapp", "--hide-cursor-delay", "2147483647"]
        );
        for flags in ["--mangoapp -C 400", "--mangoapp --hide-cursor-delay=200"] {
            assert!(rosemary_options(&extra_options(flags).unwrap(), true).is_empty());
        }
        assert!(rosemary_options(&["-C100".to_owned()], false).is_empty());
    }

    fn options_for(state: &AppState, screen: Option<Screen>) -> String {
        options(state, screen).unwrap().join(" ")
    }

    #[test]
    fn without_upscaling_roblox_fills_the_screen_at_its_own_size() {
        let state: AppState = glib::Object::new();
        assert_eq!(
            options_for(&state, Some(FULL_HD)),
            "-W 1920 -H 1080 -w 1920 -h 1080 -f --force-grab-cursor"
        );
        assert_eq!(options_for(&state, None), "-f --force-grab-cursor");
    }

    #[test]
    fn every_chosen_value_reaches_gamescope() {
        let state: AppState = glib::Object::new();
        state.set_gamescope_upscaling(true);
        state.set_gamescope_game_width(1280);
        state.set_gamescope_game_height(720);
        state.set_gamescope_sharpness(18);
        assert_eq!(
            options_for(&state, Some(FULL_HD)),
            "-W 1920 -H 1080 -w 1280 -h 720 -F fsr --sharpness 2 -f --force-grab-cursor"
        );

        state.set_gamescope_game_width(854);
        state.set_gamescope_game_height(480);
        state.set_gamescope_output_width(2560);
        state.set_gamescope_output_height(1440);
        state.set_gamescope_upscaler(Upscaler::Integer);
        state.set_gamescope_window(GamescopeWindow::Borderless);
        state.set_gamescope_limits_fps(true);
        state.set_gamescope_fps_limit(144);
        state.set_gamescope_unfocused_fps_limit(30);
        state.set_gamescope_frees_mouse(true);
        state.set_gamescope_adaptive_sync(true);
        state.set_gamescope_extra_options("-F sgsr");
        assert_eq!(
            options_for(&state, Some(FULL_HD)),
            "-W 2560 -H 1440 -w 854 -h 480 -r 144 -o 30 -S integer -b --adaptive-sync -F sgsr"
        );
    }

    #[test]
    fn the_backend_that_tears_is_only_used_when_asked_for() {
        let state: AppState = glib::Object::new();
        assert!(backend_words(&state, false, true).is_empty());
        assert_eq!(backend_words(&state, true, false), ["--backend", "sdl"]);
        state.set_gamescope_scrolls_with_touchpad(true);
        assert_eq!(backend_words(&state, false, true), ["--backend", "sdl"]);
        assert!(backend_words(&state, false, false).is_empty());
        state.set_gamescope_extra_options("--backend wayland");
        assert!(backend_words(&state, true, true).is_empty());
    }

    #[test]
    fn empty_sizes_follow_the_screen() {
        let state: AppState = glib::Object::new();
        state.set_gamescope_upscaling(true);
        state.set_gamescope_game_width(AUTOMATIC_SIZE);
        state.set_gamescope_game_height(AUTOMATIC_SIZE);
        state.set_gamescope_upscaler(Upscaler::Linear);
        state.set_gamescope_window(GamescopeWindow::Windowed);
        assert_eq!(
            options_for(&state, Some(FULL_HD)),
            "-W 1920 -H 1080 -w 1920 -h 1080 -F linear --force-grab-cursor"
        );
    }

    #[test]
    fn broken_extra_options_are_explained() {
        assert_eq!(extra_options_problem("--sharpness 5"), None);
        assert!(extra_options_problem("--cursor 'a").is_some());
        assert!(extra_options_problem("-e -- sh").is_some());
    }

    #[test]
    fn studio_vr_and_a_gamescope_of_the_users_own_are_left_alone() {
        let state: AppState = glib::Object::new();
        state.set_gamescope(true);
        assert!(is_used(&state, Client::Player));
        assert!(!is_used(&state, Client::Studio));
        state.set_launch_wrapper("gamemoderun gamescope -f --");
        assert!(!is_used(&state, Client::Player));
        state.set_launch_wrapper("gamemoderun");
        assert!(is_used(&state, Client::Player));
        state.set_vr(true);
        assert!(!is_used(&state, Client::Player));
    }

    #[test]
    fn android_ignores_vr_but_not_a_gamescope_of_the_users_own() {
        let state: AppState = glib::Object::new();
        assert!(!is_wanted_on_android(&state));
        state.set_gamescope(true);
        state.set_vr(true);
        assert!(is_wanted_on_android(&state));
        state.set_launch_wrapper("gamescope -f --");
        assert!(!is_wanted_on_android(&state));
    }

    #[test]
    fn androids_exit_status_survives() {
        let directory = tempfile::tempdir().unwrap();
        let status_file = directory.path().join("status");
        let status = Command::new("sh")
            .args(["-c", RUN_AND_SAVE_EXIT_STATUS, ""])
            .env(SESSION_DIRECTORY, directory.path())
            .args(["sh", "-c", "exit 5"])
            .status()
            .unwrap();
        assert_eq!(status.code(), Some(5));
        assert_eq!(fs::read_to_string(&status_file).unwrap().trim(), "5");
        fs::remove_file(&status_file).unwrap();
    }

    #[test]
    fn neural_rendering_reaches_gamescope_but_never_roblox() {
        let prints_the_variable = [
            "sh",
            "-c",
            r#"printf "${VKLayer_DLSS5-none} "; "$@""#,
            "gamescope",
        ];
        let seen_with = |neural_rendering| {
            let mut words = words_starting("env".into(), neural_rendering);
            words.extend(prints_the_variable.map(Into::into));
            words.extend(words_keeping_neural_rendering_out_of_roblox(
                neural_rendering,
            ));
            words.extend(prints_the_variable.map(Into::into));
            words.push("true".into());
            let output = Command::new(&words[0]).args(&words[1..]).output().unwrap();
            String::from_utf8(output.stdout).unwrap()
        };
        assert_eq!(seen_with(true), "1 none ");
        assert_eq!(seen_with(false), "none none ");
    }

    #[test]
    fn stop_signals_the_game_and_leaves_the_wrapper_to_save_its_status() {
        use nix::sys::signal::Signal;
        use std::os::unix::process::CommandExt;
        use std::time::{Duration, Instant};

        let directory = tempfile::tempdir().unwrap();
        let status_file = directory.path().join("status");
        let pid_file = directory.path().join("pid");
        let ready = directory.path().join("ready");
        let mut wrapper = Command::new("sh")
            .process_group(0)
            .args(["-c", RUN_AND_SAVE_EXIT_STATUS, ""])
            .env(SESSION_DIRECTORY, directory.path())
            .args([
                "sh",
                "-c",
                r#"trap 'exit 23' TERM; touch "$1"; while :; do sleep 0.02; done"#,
                "game",
            ])
            .arg(&ready)
            .spawn()
            .unwrap();
        let group = wrapper.id() as i32;
        let deadline = Instant::now() + Duration::from_secs(3);
        while !ready.exists() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
        }
        let sent = ready.exists() && signal_game(directory.path(), group, Signal::SIGTERM);
        let status = loop {
            if let Some(status) = wrapper.try_wait().unwrap() {
                break status;
            }
            if Instant::now() >= deadline {
                launch::signal_process_group(group, Signal::SIGKILL);
                break wrapper.wait().unwrap();
            }
            std::thread::sleep(Duration::from_millis(10));
        };
        assert!(sent);
        assert_eq!(status.code(), Some(23));
        assert_eq!(fs::read_to_string(status_file).unwrap().trim(), "23");
        assert!(!pid_file.exists());
    }

    #[test]
    fn robloxs_exit_status_survives_and_its_server_is_stopped() {
        let folder = std::env::temp_dir().join(format!("xylarblox-gs-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let rosemary = folder.join("rosemary");
        fs::write(
            &rosemary,
            "#!/bin/sh\n[ \"$1\" = server ] && touch \"$(dirname \"$0\")/stopped\" && exit 0\nexit 3\n",
        )
        .unwrap();
        fs::set_permissions(&rosemary, fs::Permissions::from_mode(0o755)).unwrap();
        let status_file = folder.join("status");
        let status = Command::new("sh")
            .args(["-c", RUN_AND_SAVE_EXIT_STATUS])
            .arg(&rosemary)
            .env(SESSION_DIRECTORY, &folder)
            .args(["env", "A=b"])
            .args([&rosemary, Path::new("game")])
            .status()
            .unwrap();
        assert_eq!(status.code(), Some(3));
        assert_eq!(fs::read_to_string(&status_file).unwrap().trim(), "3");
        assert!(folder.join("stopped").exists());
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn only_robloxs_own_end_counts_once_it_is_known() {
        let status_file =
            std::env::temp_dir().join(format!("xylarblox-gs-end-{}", std::process::id()));
        let _ = fs::remove_file(&status_file);
        assert!(exited_cleanly(&status_file, true));
        assert!(!exited_cleanly(&status_file, false));
        fs::write(&status_file, "0\n").unwrap();
        assert!(exited_cleanly(&status_file, false));
        fs::write(&status_file, "139\n").unwrap();
        assert!(!exited_cleanly(&status_file, true));
        fs::remove_file(&status_file).unwrap();
    }

    fn status_when_the_window_closes(name: &str, gamescope_survives: bool) -> String {
        const GAMESCOPE: &str = r#"sh -c '
"$@" &
game=$!
until [ -s "$STARTED" ]; do sleep 0.01; done
"$SURVIVES" || { kill -KILL $PPID; sleep 0.2; }
kill -TERM $game
read child < "$STARTED"
kill -TERM $child
wait
' reaper "$@" &
wait"#;
        let folder = std::env::temp_dir().join(format!("xylarblox-{name}-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let [status_file, started] = ["status", "started"].map(|file| folder.join(file));
        Command::new("sh")
            .args(["-c", GAMESCOPE, "gamescope"])
            .args(["sh", "-c", RUN_AND_SAVE_EXIT_STATUS, ""])
            .env(SESSION_DIRECTORY, &folder)
            .args(["sh", "-c", r#"echo $$ > "$STARTED"; exec sleep 10"#])
            .env("STARTED", &started)
            .env("SURVIVES", gamescope_survives.to_string())
            .status()
            .unwrap();
        let status = (0..500)
            .find_map(|_| {
                std::thread::sleep(Duration::from_millis(10));
                fs::read_to_string(&status_file)
                    .ok()
                    .filter(|status| status.ends_with('\n'))
            })
            .unwrap();
        fs::remove_dir_all(&folder).unwrap();
        status.trim().to_owned()
    }

    #[test]
    fn closing_the_window_is_no_crash_but_losing_gamescope_is() {
        assert_eq!(status_when_the_window_closes("gs-closed", true), SUCCESS);
        assert_ne!(status_when_the_window_closes("gs-lost", false), SUCCESS);
    }
}
