use super::performance::ultra_performance_flags;
use crate::state::FastFlagValue;
use anyhow::Context;
use serde_json::{Map, Value};
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

const PLAYER_EXECUTABLE: &str = "RobloxPlayerBeta.exe";
const CLIENT_SETTINGS_DIRECTORY: &str = "ClientSettings";
const CLIENT_SETTINGS_FILE: &str = "ClientAppSettings.json";
const ORIGINAL_SETTINGS_FILE: &str = "ClientAppSettings.before-xylarblox.json";
const NO_SETTINGS: &str = "{}";
const GPU_PREFERENCE_NAME: &str = "GpuPreference=";
const HIGH_PERFORMANCE_GPU: &str = "GpuPreference=2;";

pub fn installed_players(versions: &Path) -> Vec<PathBuf> {
    fs::read_dir(versions)
        .into_iter()
        .flatten()
        .flatten()
        .map(|version| version.path().join(PLAYER_EXECUTABLE))
        .filter(|player| player.is_file())
        .collect()
}

pub fn set_ultra_performance(player: &Path, enabled: bool) -> anyhow::Result<()> {
    let directory = player
        .parent()
        .context("Roblox Player has no folder")?
        .join(CLIENT_SETTINGS_DIRECTORY);
    let settings = directory.join(CLIENT_SETTINGS_FILE);
    let original = directory.join(ORIGINAL_SETTINGS_FILE);
    if enabled {
        apply_preset(&directory, &settings, &original)
    } else {
        restore_original(&settings, &original)
    }
}

fn apply_preset(directory: &Path, settings: &Path, original: &Path) -> anyhow::Result<()> {
    let original_contents = match read_if_present(original)? {
        Some(contents) => contents,
        None => {
            let contents = read_if_present(settings)?.unwrap_or_else(|| NO_SETTINGS.to_owned());
            with_preset(&contents)
                .with_context(|| format!("{} isn't valid JSON", settings.display()))?;
            fs::create_dir_all(directory)?;
            fs::write(original, &contents)?;
            contents
        }
    };
    let changed = with_preset(&original_contents)?;
    if read_if_present(settings)?.as_deref() != Some(changed.as_str()) {
        fs::write(settings, changed)?;
    }
    Ok(())
}

fn restore_original(settings: &Path, original: &Path) -> anyhow::Result<()> {
    match read_if_present(original)?.as_deref() {
        None => Ok(()),
        Some(NO_SETTINGS) => {
            fs::write(settings, NO_SETTINGS)?;
            Ok(fs::remove_file(original)?)
        }
        Some(_) => Ok(fs::rename(original, settings)?),
    }
}

fn read_if_present(path: &Path) -> anyhow::Result<Option<String>> {
    match fs::read_to_string(path) {
        Ok(contents) => Ok(Some(contents)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error).with_context(|| format!("Couldn't read {}", path.display())),
    }
}

fn with_preset(contents: &str) -> anyhow::Result<String> {
    let mut settings: Map<String, Value> = serde_json::from_str(contents)?;
    for (name, value) in ultra_performance_flags().0 {
        let value = match value {
            FastFlagValue::Toggle(true) => "True".to_owned(),
            FastFlagValue::Toggle(false) => "False".to_owned(),
            other => other.as_text(),
        };
        settings.insert(name, Value::String(value));
    }
    Ok(serde_json::to_string_pretty(&settings)?)
}

pub fn gpu_preferences_to_write(current: Option<&str>, enabled: bool) -> Option<String> {
    let current = current.unwrap_or_default();
    if enabled {
        (!current.contains(GPU_PREFERENCE_NAME)).then(|| format!("{current}{HIGH_PERFORMANCE_GPU}"))
    } else {
        current
            .contains(HIGH_PERFORMANCE_GPU)
            .then(|| current.replace(HIGH_PERFORMANCE_GPU, ""))
    }
}

pub fn registry_text(query_output: &str) -> Option<&str> {
    query_output
        .lines()
        .find_map(|line| line.split_once("REG_SZ"))
        .map(|(_, text)| text.trim())
}

#[cfg(windows)]
mod registry {
    use super::{gpu_preferences_to_write, registry_text};
    use std::os::windows::process::CommandExt;
    use std::path::Path;
    use std::process::{Command, Output};

    const GPU_PREFERENCES_KEY: &str = r"HKCU\Software\Microsoft\DirectX\UserGpuPreferences";
    const WITHOUT_CONSOLE_WINDOW: u32 = 0x0800_0000;

    pub fn set_high_performance_gpu(player: &Path, enabled: bool) -> anyhow::Result<()> {
        let query = reg("query", player, &[])?;
        let output = String::from_utf8_lossy(&query.stdout);
        let current = query
            .status
            .success()
            .then(|| registry_text(&output))
            .flatten();
        let Some(preferences) = gpu_preferences_to_write(current, enabled) else {
            return Ok(());
        };
        let changed = if preferences.is_empty() {
            reg("delete", player, &["/f"])?
        } else {
            reg("add", player, &["/t", "REG_SZ", "/d", &preferences, "/f"])?
        };
        anyhow::ensure!(
            changed.status.success(),
            "Windows refused the graphics preference for {}",
            player.display()
        );
        Ok(())
    }

    fn reg(action: &str, player: &Path, arguments: &[&str]) -> std::io::Result<Output> {
        Command::new("reg.exe")
            .args([action, GPU_PREFERENCES_KEY, "/v"])
            .arg(player)
            .args(arguments)
            .creation_flags(WITHOUT_CONSOLE_WINDOW)
            .output()
    }
}

#[cfg(windows)]
pub use registry::set_high_performance_gpu;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::performance::ULTRA_PERFORMANCE_FLAG_COUNT;

    struct Versions(PathBuf);

    impl Versions {
        fn with_player(name: &str) -> (Self, PathBuf) {
            let root =
                std::env::temp_dir().join(format!("xylarblox-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&root);
            fs::create_dir_all(root.join("version-player")).unwrap();
            fs::create_dir_all(root.join("version-studio")).unwrap();
            fs::write(root.join("version-player").join(PLAYER_EXECUTABLE), "").unwrap();
            let players = installed_players(&root);
            assert_eq!(players.len(), 1);
            (Self(root), players[0].clone())
        }

        fn settings(&self) -> PathBuf {
            self.0
                .join("version-player")
                .join(CLIENT_SETTINGS_DIRECTORY)
                .join(CLIENT_SETTINGS_FILE)
        }

        fn parsed(&self) -> Map<String, Value> {
            serde_json::from_str(&fs::read_to_string(self.settings()).unwrap()).unwrap()
        }
    }

    impl Drop for Versions {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn preset_is_added_once_and_the_original_settings_come_back() {
        let (versions, player) = Versions::with_player("windows-preset");
        let original = r#"{"DFIntTextureQualityOverride": "3", "Mine": "7"}"#;
        fs::create_dir_all(versions.settings().parent().unwrap()).unwrap();
        fs::write(versions.settings(), original).unwrap();

        for _ in 0..2 {
            set_ultra_performance(&player, true).unwrap();
            let settings = versions.parsed();
            assert_eq!(settings["DFIntTextureQualityOverride"], "1");
            assert_eq!(settings["DFFlagTextureQualityOverrideEnabled"], "True");
            assert_eq!(settings["Mine"], "7");
            assert_eq!(settings.len(), ULTRA_PERFORMANCE_FLAG_COUNT + 1);
        }

        for _ in 0..2 {
            set_ultra_performance(&player, false).unwrap();
            assert_eq!(fs::read_to_string(versions.settings()).unwrap(), original);
        }
    }

    #[test]
    fn preset_works_without_earlier_settings() {
        let (versions, player) = Versions::with_player("windows-new-preset");
        set_ultra_performance(&player, false).unwrap();
        assert!(!versions.settings().exists());

        set_ultra_performance(&player, true).unwrap();
        assert_eq!(versions.parsed().len(), ULTRA_PERFORMANCE_FLAG_COUNT);
        set_ultra_performance(&player, false).unwrap();
        assert!(versions.parsed().is_empty());
    }

    #[test]
    fn unreadable_settings_are_left_alone() {
        let (versions, player) = Versions::with_player("windows-broken-settings");
        fs::create_dir_all(versions.settings().parent().unwrap()).unwrap();
        fs::write(versions.settings(), "broken").unwrap();
        assert!(set_ultra_performance(&player, true).is_err());
        set_ultra_performance(&player, false).unwrap();
        assert_eq!(fs::read_to_string(versions.settings()).unwrap(), "broken");
    }

    #[test]
    fn gpu_preference_keeps_other_options_and_the_users_choice() {
        let write = gpu_preferences_to_write;
        assert_eq!(write(None, true).as_deref(), Some("GpuPreference=2;"));
        assert_eq!(
            write(Some("VRROptimizeEnable=0;"), true).as_deref(),
            Some("VRROptimizeEnable=0;GpuPreference=2;")
        );
        assert_eq!(write(Some("GpuPreference=1;"), true), None);
        assert_eq!(write(Some("GpuPreference=2;"), true), None);
        assert_eq!(write(Some("GpuPreference=1;"), false), None);
        assert_eq!(write(None, false), None);
        assert_eq!(
            write(Some("VRROptimizeEnable=0;GpuPreference=2;"), false).as_deref(),
            Some("VRROptimizeEnable=0;")
        );
    }

    #[test]
    fn reads_the_text_reg_prints() {
        let output = "\r\nHKEY_CURRENT_USER\\Software\\Microsoft\\DirectX\\UserGpuPreferences\r\n    C:\\Roblox\\RobloxPlayerBeta.exe    REG_SZ    GpuPreference=2;\r\n\r\n";
        assert_eq!(registry_text(output), Some("GpuPreference=2;"));
        assert_eq!(registry_text("ERROR"), None);
    }
}
