use super::background::{Progress, run_task};
use super::{
    accounts, destination::Destination, download, launch, paths, refresh, req_agent, roblox,
    roblox_settings, vpn_guard,
};
use crate::localization::tr;
use crate::state::{AppState, Client, PresentationMode, Renderer, SettingValue, SwapInterval};
use crate::utils::{is_executable_file, is_running_in_flatpak};
use anyhow::{Context, ensure};
use flate2::read::GzDecoder;
use std::fs::{self, File, Permissions};
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::Command;

const RELEASES: &str = "https://github.com/XylarBloxHQ/yx-runtime/releases/latest/download";
const CAPABILITIES: &str = "xylarblox-yx-v1 microphone clipboard";
const MAX_EXECUTABLE: u64 = 64 * 1024 * 1024;

fn root() -> PathBuf {
    paths::xylarblox_data_directory().join("yx-runtime")
}

pub fn profile_root(account: &str) -> PathBuf {
    if accounts::is_main_profile(account) {
        root()
    } else {
        root()
            .join("profiles")
            .join(accounts::profile_slug(account))
    }
}

pub fn home(account: &str) -> PathBuf {
    profile_root(account).join("home")
}

fn executable() -> PathBuf {
    std::env::var_os("XYLARBLOX_YX_EXECUTABLE")
        .map(PathBuf::from)
        .unwrap_or_else(|| root().join("yx"))
}

pub fn installed() -> bool {
    let path = executable();
    path.is_absolute() && is_executable_file(&path)
}

fn verify_runtime(path: &Path) -> anyhow::Result<()> {
    ensure!(
        path.is_absolute() && is_executable_file(path),
        "yx executable is missing or not executable"
    );
    let output = Command::new(path)
        .arg("--xylarblox-capabilities")
        .output()
        .context("Couldn't check yx's compatibility with XylarBlox")?;
    ensure!(
        output.status.success() && String::from_utf8_lossy(&output.stdout).trim() == CAPABILITIES,
        "This is not the patched XylarBloxHQ build of yx. Install the supported runtime first."
    );
    Ok(())
}

fn release_asset() -> anyhow::Result<&'static str> {
    match std::env::consts::ARCH {
        "x86_64" => Ok("yx-linux-x86_64.tar.gz"),
        "aarch64" => Ok("yx-linux-aarch64.tar.gz"),
        arch => anyhow::bail!("yx is not available for {arch}"),
    }
}

fn expected_hash(text: &str, asset: &str) -> anyhow::Result<String> {
    let mut fields = text.split_whitespace();
    let hash = fields.next().context("yx checksum is missing")?;
    ensure!(
        hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit()),
        "Invalid yx checksum"
    );
    ensure!(
        fields.next().map(|name| name.trim_start_matches('*')) == Some(asset)
            && fields.next().is_none(),
        "yx checksum belongs to a different file"
    );
    Ok(hash.to_ascii_lowercase())
}

fn unpack_runtime(archive: &Path, destination: &Path) -> anyhow::Result<()> {
    let mut archive = tar::Archive::new(GzDecoder::new(File::open(archive)?));
    let mut entries = archive.entries()?;
    let mut entry = entries.next().context("Empty yx archive")??;
    ensure!(
        entry.path()?.as_ref() == Path::new("yx") && entry.header().entry_type().is_file(),
        "Unexpected yx archive entry"
    );
    ensure!(
        entry.size() > 0 && entry.size() <= MAX_EXECUTABLE,
        "Invalid yx executable size"
    );
    let parent = destination.parent().context("Missing runtime directory")?;
    let mut temporary = tempfile::NamedTempFile::new_in(parent)?;
    std::io::copy(&mut entry, temporary.as_file_mut())?;
    drop(entry);
    ensure!(
        entries.next().is_none(),
        "Unexpected extra entries in yx archive"
    );
    temporary
        .as_file()
        .set_permissions(Permissions::from_mode(0o700))?;
    temporary.as_file().sync_all()?;
    let temporary = temporary.into_temp_path();
    verify_runtime(&temporary)?;
    temporary.persist(destination)?;
    Ok(())
}

fn ensure_runtime(progress: &Progress) -> anyhow::Result<PathBuf> {
    let path = executable();
    if std::env::var_os("XYLARBLOX_YX_EXECUTABLE").is_some() || installed() {
        verify_runtime(&path)?;
        return Ok(path);
    }
    download_runtime(&path, progress)?;
    Ok(path)
}

fn download_runtime(path: &Path, progress: &Progress) -> anyhow::Result<()> {
    let asset = release_asset()?;
    progress.step(tr("Looking up yx runtime"));
    let expected = expected_hash(
        &req_agent::get_text(&format!("{RELEASES}/{asset}.sha256"))?,
        asset,
    )?;
    fs::create_dir_all(root())?;
    let temp = tempfile::tempdir_in(root())?;
    let archive = temp.path().join(asset);
    progress.step(tr("Downloading yx runtime"));
    let actual =
        download::download_file_and_hash(&format!("{RELEASES}/{asset}"), &archive, progress)?;
    ensure!(
        actual == expected,
        "yx runtime download failed its checksum"
    );
    progress.ensure_not_cancelled()?;
    progress.step(tr("Installing yx runtime"));
    unpack_runtime(&archive, path)
}

pub fn update(state: &AppState) {
    if state.busy() || state.running() {
        return;
    }
    run_task(
        state,
        |progress| {
            ensure!(!is_running_in_flatpak(), "yx requires a native Linux build");
            ensure!(
                std::env::var_os("XYLARBLOX_YX_EXECUTABLE").is_none(),
                "The local yx executable override must be updated manually"
            );
            download_runtime(&executable(), progress)
        },
        |state, ()| {
            refresh(state);
            state.set_maintenance_result(tr("yx runtime is up to date."));
        },
    );
}

fn prepare(progress: &Progress) -> anyhow::Result<PathBuf> {
    ensure!(
        !is_running_in_flatpak(),
        "yx experimental mode is available in the native Linux build, not Flatpak yet"
    );
    let path = ensure_runtime(progress)?;
    let installed = roblox::installed_release(Client::Player);
    let check = roblox::start_update_check(Client::Player, installed.as_ref());
    roblox::install_or_update(Client::Player, installed.as_ref(), check, progress)?;
    progress.ensure_not_cancelled()?;
    ensure!(
        roblox::app_path(Client::Player).is_dir(),
        "Roblox application is missing"
    );
    Ok(path)
}

pub fn install(state: &AppState) {
    if state.busy() || state.running() {
        return;
    }
    run_task(state, prepare, |state, _| refresh(state));
}

fn validate_settings(state: &AppState) -> anyhow::Result<()> {
    vpn_guard::ensure_connected(state)?;
    let unsupported = [
        (
            state.notify_microphone() && !state.block_microphone(),
            "microphone notification",
        ),
        (state.hide_computer_name(), "hide computer name"),
        (state.block_local_network(), "local network restriction"),
        (
            state.block_telemetry()
                || state.block_voice_chat()
                || !state.blocked_hosts().is_empty(),
            "blocked hosts",
        ),
        (
            state.isolate_files() || state.isolate_desktop(),
            "file/desktop isolation",
        ),
        (state.encrypt_session(), "encrypted sign-in"),
        (
            state.clear_traces_after_playing()
                || state.sign_out_after_playing()
                || state.clear_old_logs(),
            "automatic cleanup/sign-out",
        ),
        (state.vr(), "VR"),
        (state.gamescope(), "Gamescope"),
        (!state.launch_wrapper().is_empty(), "custom launch wrapper"),
        (
            state.gpu() != crate::state::AUTOMATIC_GPU,
            "explicit GPU selection",
        ),
    ]
    .into_iter()
    .filter_map(|(enabled, name)| enabled.then_some(name))
    .collect::<Vec<_>>();
    ensure!(
        unsupported.is_empty(),
        "yx experimental mode does not enforce these enabled settings yet: {}. Roblox was not started.",
        unsupported.join(", ")
    );
    Ok(())
}

fn command(state: &AppState, path: &Path, uri: Option<&str>) -> anyhow::Result<Command> {
    command_for(state, path, &state.yx_account(), uri)
}

pub fn command_beside(state: &AppState, account: &str) -> anyhow::Result<Command> {
    command_for(state, &executable(), account, None)
}

fn command_for(
    state: &AppState,
    path: &Path,
    account: &str,
    uri: Option<&str>,
) -> anyhow::Result<Command> {
    validate_settings(state)?;
    let profile = profile_root(account);
    let home = home(account);
    fs::DirBuilder::new()
        .mode(0o700)
        .recursive(true)
        .create(&home)?;
    fs::set_permissions(root(), Permissions::from_mode(0o700))?;
    fs::set_permissions(&profile, Permissions::from_mode(0o700))?;
    fs::set_permissions(&home, Permissions::from_mode(0o700))?;
    let mut command = Command::new(path);
    command.arg(roblox::app_path(Client::Player));
    if let Some(uri) = uri {
        ensure!(
            (uri.starts_with("roblox:") || uri.starts_with("roblox-player:"))
                && !uri.contains(char::is_control),
            "Unsupported Roblox link for yx"
        );
        command.arg(uri);
    }
    let renderer = launch::renderer_for(state, Client::Player);
    let (fps, sync) = frame_pacing(state, renderer);
    configure_profile(&mut command, account);
    configure_boost(
        &mut command,
        state.performance_boost(),
        std::env::var("YX_LARGE_PAGES").ok().as_deref(),
    );
    command
        .env(
            "YX_ALLOW_MICROPHONE",
            if state.block_microphone() { "0" } else { "1" },
        )
        .env(
            "YX_ALLOW_CLIPBOARD",
            if state.private_clipboard() { "0" } else { "1" },
        )
        .env(
            "YX_METAL",
            if renderer == Renderer::OpenGl {
                "0"
            } else {
                "1"
            },
        )
        .env("YX_SYNC", sync)
        .env("YX_FPS", fps)
        .env(
            "YX_RENDER_SCALE",
            state.yx_render_scale().clamp(50, 100).to_string(),
        )
        .env(
            "YX_VIDEO_MEMORY_LIMIT_MIB",
            state.video_memory_mb().to_string(),
        )
        .env("YX_MENUS", "calm")
        .env("YX_VR", "off")
        .env_remove("YX_READY");
    Ok(command)
}

fn configure_boost(command: &mut Command, enabled: bool, large_pages: Option<&str>) {
    command
        .env("YX_BOOST", if enabled { "1" } else { "0" })
        .env(
            "YX_LARGE_PAGES",
            if large_pages == Some("on") {
                "on"
            } else {
                "off"
            },
        );
}

fn configure_profile(command: &mut Command, account: &str) {
    let profile = profile_root(account);
    command
        .env("YX_HOME", profile.join("home"))
        .env("XDG_DATA_HOME", profile.join("data"))
        .env("XDG_CONFIG_HOME", profile.join("config"));
    if !accounts::is_main_profile(account) {
        command.env("YX_KEYCHAIN", "file");
        command.env("XDG_CACHE_HOME", profile.join("cache"));
    }
}

fn frame_pacing(state: &AppState, renderer: Renderer) -> (String, &'static str) {
    let fps = match state.roblox_settings().get(roblox_settings::FRAME_RATE) {
        Some(SettingValue::Integer(crate::fps::YX_UNLOCKED_FRAME_RATE)) => {
            return ("unlimited".into(), "off");
        }
        Some(SettingValue::Integer(fps)) if fps > 0 => fps.to_string(),
        _ if state.refresh_rate() > 0 => state.refresh_rate().to_string(),
        _ => "screen".into(),
    };
    let sync = if renderer == Renderer::OpenGl {
        match state.opengl_swap_interval() {
            SwapInterval::Immediate => "off",
            SwapInterval::VSync => "on",
            _ => "auto",
        }
    } else {
        match state.presentation_mode() {
            PresentationMode::Immediate => "off",
            PresentationMode::Fifo => "on",
            _ => "auto",
        }
    };
    (fps, sync)
}

pub fn start_playing(state: &AppState, destination: Destination) {
    if let Err(error) = validate_settings(state) {
        state.report_error(&format!("{error:#}"));
        return;
    }
    super::gpus::list_before_launching(state);
    run_task(
        state,
        move |progress| {
            let path = prepare(progress)?;
            progress.ensure_not_cancelled()?;
            Ok((path, destination.into_uri()))
        },
        |state, (path, uri)| {
            refresh(state);
            if let Err(error) = command(state, &path, uri.as_deref())
                .and_then(|command| launch::run_yx(state, command))
            {
                state.report_error(&format!("{error:#}"));
            }
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn performance_boost_only_requests_large_pages_when_enabled_separately() {
        for boost in [true, false] {
            for (requested, expected) in [(None, "off"), (Some("on"), "on"), (Some("off"), "off")] {
                let mut command = Command::new("unused");
                configure_boost(&mut command, boost, requested);
                let value = |name| {
                    command
                        .get_envs()
                        .find(|(k, _)| *k == name)
                        .unwrap()
                        .1
                        .unwrap()
                };
                assert_eq!(value("YX_BOOST"), if boost { "1" } else { "0" });
                assert_eq!(value("YX_LARGE_PAGES"), expected);
            }
        }
    }

    #[test]
    fn rejects_privacy_options_without_a_yx_implementation() {
        let state: AppState = gtk::glib::Object::new();
        state.set_gpu(crate::state::AUTOMATIC_GPU);
        state.set_account("Rosemary profile");
        state.set_yx_account("yx profile");
        state.set_block_microphone(true);
        state.set_private_clipboard(true);
        assert!(validate_settings(&state).is_ok());
        state.set_block_local_network(true);
        assert!(
            validate_settings(&state)
                .unwrap_err()
                .to_string()
                .contains("local network")
        );
    }

    #[test]
    fn alternate_yx_profiles_do_not_use_the_main_keychain() {
        let environment = |name| {
            let mut command = Command::new("unused");
            configure_profile(&mut command, name);
            command
                .get_envs()
                .filter_map(|(key, value)| Some((key.to_owned(), value?.to_owned())))
                .collect::<std::collections::BTreeMap<_, _>>()
        };
        let main = environment("Main");
        assert_eq!(
            main[std::ffi::OsStr::new("YX_HOME")],
            root().join("home").as_os_str()
        );
        assert!(!main.contains_key(std::ffi::OsStr::new("YX_KEYCHAIN")));
        let first = environment("First");
        let second = environment("Second");
        let key = std::ffi::OsStr::new("YX_KEYCHAIN");
        assert_eq!(first[key], "file");
        assert_eq!(second[key], "file");
        for path in [
            "YX_HOME",
            "XDG_DATA_HOME",
            "XDG_CONFIG_HOME",
            "XDG_CACHE_HOME",
        ] {
            let key = std::ffi::OsStr::new(path);
            assert_ne!(first[key], second[key]);
        }
    }

    #[test]
    fn the_yx_unlocker_updates_both_frame_pacing_controls() {
        let state: AppState = gtk::glib::Object::new();
        let file = tempfile::NamedTempFile::new().unwrap();
        fs::write(
            file.path(),
            r#"<roblox><Item class="UserGameSettings"><Properties><int name="FramerateCap">-1</int></Properties></Item></roblox>"#,
        )
        .unwrap();
        state.set_opengl_swap_interval(SwapInterval::VSync);
        assert_eq!(
            frame_pacing(&state, Renderer::OpenGl),
            ("screen".into(), "on")
        );
        for (cap, fps, sync) in [
            (crate::fps::YX_UNLOCKED_FRAME_RATE, "unlimited", "off"),
            (144, "144", "on"),
            (-1, "screen", "on"),
        ] {
            crate::settings_file::save(
                file.path(),
                roblox_settings::FRAME_RATE,
                SettingValue::Integer(cap),
            )
            .unwrap();
            state.set_roblox_settings(crate::settings_file::load(file.path()));
            assert_eq!(frame_pacing(&state, Renderer::OpenGl), (fps.into(), sync));
        }
    }

    #[test]
    fn checksum_must_match_the_release_asset() {
        let hash = "a".repeat(64);
        let asset = "yx-linux-x86_64.tar.gz";
        assert_eq!(
            expected_hash(&format!("{hash}  {asset}\n"), asset).unwrap(),
            hash
        );
        assert!(expected_hash(&format!("{hash}  wrong.tar.gz"), asset).is_err());
        assert!(expected_hash("not-a-hash", asset).is_err());
    }
}
