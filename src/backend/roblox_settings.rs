use crate::settings_file as file;

use super::prefix;
use crate::state::{AppState, RobloxSetting, RobloxSettings, SettingValue};
use anyhow::{Context, bail};
use gtk::glib;
use std::ffi::OsString;
#[cfg(test)]
use std::fs;
use std::path::{Path, PathBuf};

pub fn refresh(state: &AppState) {
    let settings = player_file(state).map_or(RobloxSettings::NotCreated, |file| file::load(&file));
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
        bail!("Close Roblox before changing its settings, or it would overwrite them.");
    }
    let file = player_file(state)
        .context("Roblox hasn't created its settings file in this prefix yet.")?;
    file::save(&file, setting, value)
        .with_context(|| format!("Couldn't change Roblox's settings in {}", file.display()))
}

pub fn player_file(state: &AppState) -> Option<PathBuf> {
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
        return file::newest_in(&Path::new(&home).join("Library/Roblox"));
    }
    settings_file(&prefix, &glib::user_name())
}

fn settings_file(prefix: &Path, username: &std::ffi::OsStr) -> Option<PathBuf> {
    let users = prefix.join("root/Users");
    file::newest_in(&users.join(username).join("Library/Roblox"))
}

pub fn launch_settings(state: &AppState) -> (Option<i64>, String) {
    let Some(path) = player_file(state) else {
        return (None, "Player settings file unavailable".into());
    };
    let value = file::load(&path).get(RobloxSetting::integer("FramerateCap"));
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
