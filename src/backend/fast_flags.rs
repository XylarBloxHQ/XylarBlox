use super::{paths, roblox};
use crate::state::{AppState, Client, FastFlagValue, FastFlags};
use anyhow::Context;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

const CLIENT_SETTINGS_INSIDE_APP: &str = "Contents/MacOS/ClientSettings/ClientAppSettings.json";

pub fn initialize(state: &AppState) {
    state.follow_properties(&["fast-flags"], |state| {
        if let Err(error) = remember(&state.fast_flags()) {
            eprintln!("{error:#}");
        }
    });
}

pub fn write_client_settings(flags: &FastFlags) -> anyhow::Result<()> {
    write_if_changed(&client_settings_in_app(Client::Player), flags)
}

pub fn write_studio_client_settings(flags: &FastFlags) -> anyhow::Result<()> {
    write_if_changed(&client_settings_in_app(Client::Studio), flags)
}

pub fn reapply_remembered() -> anyhow::Result<()> {
    let remembered = paths::fast_flags_file();
    if !remembered.is_file() {
        return Ok(());
    }
    let destination = client_settings_in_app(Client::Player);
    create_parent_of(&destination)?;
    fs::copy(&remembered, &destination).with_context(|| {
        format!(
            "Couldn't put the FastFlags back into {}",
            destination.display()
        )
    })?;
    Ok(())
}

fn remember(flags: &FastFlags) -> anyhow::Result<()> {
    write_if_changed(&paths::fast_flags_file(), flags)?;
    if roblox::installed_release(Client::Player).is_some() {
        write_if_changed(&client_settings_in_app(Client::Player), flags)?;
    }
    Ok(())
}

fn client_settings_in_app(client: Client) -> PathBuf {
    roblox::app_path(client).join(CLIENT_SETTINGS_INSIDE_APP)
}

fn write_if_changed(path: &Path, flags: &FastFlags) -> anyhow::Result<()> {
    let client_settings: BTreeMap<&str, String> = flags
        .0
        .iter()
        .map(|(name, value)| (name.as_str(), client_setting_value(value)))
        .collect();

    let contents = serde_json::to_vec_pretty(&client_settings)?;
    if fs::read(path).is_ok_and(|saved| saved == contents) {
        return Ok(());
    }
    create_parent_of(path)?;
    fs::write(path, contents)
        .with_context(|| format!("Couldn't write the FastFlags to {}", path.display()))
}

fn create_parent_of(path: &Path) -> anyhow::Result<()> {
    if let Some(directory) = path.parent() {
        fs::create_dir_all(directory)
            .with_context(|| format!("Couldn't create {}", directory.display()))?;
    }
    Ok(())
}

fn client_setting_value(value: &FastFlagValue) -> String {
    match value {
        FastFlagValue::Toggle(true) => "True".to_owned(),
        FastFlagValue::Toggle(false) => "False".to_owned(),
        FastFlagValue::Number(number) => number.to_string(),
        FastFlagValue::Text(text) => text.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn repairs_missing_or_changed_client_settings() {
        let directory = std::env::temp_dir().join(format!("xylar-flags-{}", std::process::id()));
        let path = directory.join("ClientAppSettings.json");
        let flags = FastFlags::default();
        write_if_changed(&path, &flags).unwrap();
        fs::remove_file(&path).unwrap();
        write_if_changed(&path, &flags).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "{}");
        fs::write(&path, "broken").unwrap();
        write_if_changed(&path, &flags).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "{}");
        fs::remove_dir_all(directory).unwrap();
    }
}
