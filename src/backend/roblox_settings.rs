use crate::settings_file as file;

use super::{android, prefix};
use crate::state::{AppState, RobloxSetting, RobloxSettings, Runtime, SettingValue};
use anyhow::{Context, bail};
use gtk::glib;
use std::ffi::OsString;
#[cfg(test)]
use std::fs;
use std::path::{Path, PathBuf};

pub(super) const FRAME_RATE: RobloxSetting = RobloxSetting::integer("FramerateCap");

pub fn pending_frame_rate(state: &AppState) -> Option<i64> {
    state
        .pending_rosemary_fps()
        .0
        .get(&player_directory(state)?)
        .copied()
        .filter(|&fps| fps > 0)
        .map(i64::from)
}

fn remember_frame_rate(state: &AppState, fps: Option<i32>) -> anyhow::Result<()> {
    let directory =
        player_directory(state).context("This prefix has no Roblox settings file so far.")?;
    let mut pending = state.pending_rosemary_fps();
    match fps {
        Some(value) => {
            pending.0.insert(directory, value);
        }
        None => {
            pending.0.remove(&directory);
        }
    }
    if pending != state.pending_rosemary_fps() {
        state.set_pending_rosemary_fps(pending);
    }
    Ok(())
}

pub fn refresh(state: &AppState) {
    let settings =
        file_of_the_runtime(state).map_or(RobloxSettings::NotCreated, |file| file::load(&file));
    if state.roblox_settings() != settings {
        state.set_roblox_settings(settings);
    }
}

pub fn change(state: &AppState, setting: RobloxSetting, value: SettingValue) {
    let changed = try_change(state, setting, value);
    refresh(state);
    if let Err(error) = changed {
        state.notify_roblox_settings();
        state.report_error(&format!("{error:#}"));
    }
}

fn try_change(state: &AppState, setting: RobloxSetting, value: SettingValue) -> anyhow::Result<()> {
    if state.running() {
        bail!("Quit Roblox first. It rewrites its settings when it closes.");
    }
    if state.runtime() == Runtime::Rosemary
        && setting == FRAME_RATE
        && let SettingValue::Integer(fps) = value
    {
        let fps = i32::try_from(fps)?;
        let pending = !save_frame_rate_if_available(state, fps.into())? && fps > 0;
        return remember_frame_rate(state, pending.then_some(fps));
    }
    let file =
        file_of_the_runtime(state).context("This prefix has no Roblox settings file so far.")?;
    file::save(&file, setting, value)
        .with_context(|| format!("Saving Roblox's settings to {} failed", file.display()))
}

fn file_of_the_runtime(state: &AppState) -> Option<PathBuf> {
    match state.runtime() {
        Runtime::Rosemary => player_file(state),
        Runtime::Android => android::settings_file(&state.android_account()),
        Runtime::Yx => {
            file::newest_in(&super::yx::home(&state.yx_account()).join("Library/Roblox"))
        }
    }
}

pub fn player_file(state: &AppState) -> Option<PathBuf> {
    file::newest_in(&player_directory(state)?)
}

fn player_directory(state: &AppState) -> Option<PathBuf> {
    let variables = state.environment_variables();
    let user_value = |name: &str| {
        variables
            .enabled()
            .filter(|v| v.name == name)
            .last()
            .map(|v| OsString::from(&v.value))
    };
    let home_mode =
        user_value("ROSEMARY_PREFIX_HOME").or_else(|| std::env::var_os("ROSEMARY_PREFIX_HOME"));
    let prefix = user_value("ROSEMARY_PREFIX")
        .map(PathBuf::from)
        .or_else(|| prefix::directory_for(&state.prefix()))
        .or_else(|| std::env::var_os("ROSEMARY_PREFIX").map(PathBuf::from))
        .or_else(|| prefix::location_of(&state.prefix()))?;
    if matches!(prefix.to_str(), Some("" | "off" | "0")) {
        return None;
    }
    if home_mode.as_deref() == Some("host".as_ref()) {
        let home = user_value("HOME").or_else(|| std::env::var_os("HOME"))?;
        return Some(Path::new(&home).join("Library/Roblox"));
    }
    Some(
        prefix
            .join("root/Users")
            .join(glib::user_name())
            .join("Library/Roblox"),
    )
}

pub fn start_from_the_same(state: &AppState, prefix_directory: &Path) -> anyhow::Result<()> {
    let username = glib::user_name();
    let Some(current) = player_file(state) else {
        return Ok(());
    };
    if settings_file(prefix_directory, &username).is_some() {
        return Ok(());
    }
    let folder = prefix_directory
        .join("root/Users")
        .join(&username)
        .join("Library/Roblox");
    let name = current.file_name().context("The settings have no name")?;
    std::fs::create_dir_all(&folder)?;
    std::fs::copy(&current, folder.join(name))?;
    Ok(())
}

fn settings_file(prefix: &Path, username: &std::ffi::OsStr) -> Option<PathBuf> {
    let users = prefix.join("root/Users");
    file::newest_in(&users.join(username).join("Library/Roblox"))
}

fn save_frame_rate_if_available(state: &AppState, fps: i64) -> anyhow::Result<bool> {
    let Some(path) = player_file(state) else {
        return Ok(false);
    };
    if file::load(&path).get(FRAME_RATE).is_none() {
        return Ok(false);
    }
    file::save(&path, FRAME_RATE, SettingValue::Integer(fps))
        .with_context(|| format!("Saving Roblox's settings to {} failed", path.display()))?;
    Ok(true)
}

pub fn apply_pending_frame_rate(state: &AppState) -> anyhow::Result<()> {
    if let Some(fps) = pending_frame_rate(state)
        && save_frame_rate_if_available(state, fps)?
    {
        refresh(state);
        remember_frame_rate(state, None)?;
    }
    Ok(())
}

pub fn launch_settings(state: &AppState) -> (Option<i64>, String) {
    if let Some(fps) = pending_frame_rate(state) {
        return (Some(fps), format!("Pending Player FramerateCap={fps}"));
    }
    let Some(path) = player_file(state) else {
        return (None, "Player settings file unavailable".into());
    };
    let value = file::load(&path).get(FRAME_RATE);
    let cap = match value {
        Some(SettingValue::Integer(value)) => Some(value),
        _ => None,
    };
    (
        cap,
        format!("Player settings {path:?}, FramerateCap={cap:?}"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::{EnvironmentVariable, EnvironmentVariables};

    #[test]
    fn a_custom_cap_waits_for_the_right_player_file_and_leaves_other_settings_intact() {
        let root =
            std::env::temp_dir().join(format!("xylar-pending-fps-{}", glib::uuid_string_random()));
        let state: AppState = glib::Object::new();
        state.set_runtime(Runtime::Rosemary);
        let select = |name: &str| {
            let variables = [
                ("ROSEMARY_PREFIX", root.join(name).display().to_string()),
                ("ROSEMARY_PREFIX_HOME", "prefix".into()),
            ];
            state.set_environment_variables(EnvironmentVariables(
                variables
                    .into_iter()
                    .map(|(name, value)| EnvironmentVariable {
                        name: name.into(),
                        value,
                        enabled: true,
                    })
                    .collect(),
            ));
        };
        select("first");
        try_change(&state, FRAME_RATE, SettingValue::Integer(173)).unwrap();
        assert_eq!(launch_settings(&state).0, Some(173));
        assert!(!root.exists());
        select("other");
        assert_eq!(launch_settings(&state).0, None);
        select("first");
        let directory = player_directory(&state).unwrap();
        fs::create_dir_all(&directory).unwrap();
        let path = directory.join("GlobalBasicSettings_13.xml");
        let xml = r#"<roblox><Item class="UserGameSettings"><Properties><int name="Other">42</int></Properties></Item></roblox>"#;
        fs::write(&path, xml).unwrap();
        apply_pending_frame_rate(&state).unwrap();
        assert_eq!(pending_frame_rate(&state), Some(173));
        assert_eq!(fs::read_to_string(&path).unwrap(), xml);
        let ready = xml.replace(
            "</Properties>",
            r#"<int name="FramerateCap">-1</int></Properties>"#,
        );
        fs::write(&path, &ready).unwrap();
        apply_pending_frame_rate(&state).unwrap();
        assert_eq!(pending_frame_rate(&state), None);
        assert_eq!(launch_settings(&state).0, Some(173));
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            ready.replace(">-1<", ">173<")
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn resolves_the_active_home_before_comparing_player_file_versions() {
        let root = std::env::temp_dir().join(format!("xylar-fps-prefix-{}", std::process::id()));
        for (user, filenames) in [
            (
                "active",
                vec![
                    "GlobalBasicSettings_9.xml",
                    "GlobalBasicSettings_13.xml",
                    "GlobalBasicSettings_14_Studio.xml",
                ],
            ),
            ("old", vec!["GlobalBasicSettings_99.xml"]),
        ] {
            let directory = root.join("root/Users").join(user).join("Library/Roblox");
            fs::create_dir_all(&directory).unwrap();
            for name in filenames {
                fs::write(directory.join(name), "").unwrap();
            }
        }
        let expected = root.join("root/Users/active/Library/Roblox/GlobalBasicSettings_13.xml");
        assert_eq!(settings_file(&root, "active".as_ref()), Some(expected));
        assert_eq!(settings_file(&root, "unknown".as_ref()), None);
        fs::remove_dir_all(root).unwrap();
    }
}
