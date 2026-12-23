use crate::utils::is_running_in_flatpak;
use gtk::glib;
use std::fs;
use std::path::{Path, PathBuf};

const HOST_OS_MOUNT: &str = "/run/host";
const HOST_OS_DIRECTORIES: [&str; 4] = ["/usr", "/lib", "/lib64", "/etc/alternatives"];
const LONGEST_LINK_CHAIN: usize = 16;
const DATA_DIRECTORY_NAME: &str = "xylarblox";
const LEGACY_DIRECTORY_NAME: &str = "quadra";

pub fn migrate_legacy_directories() {
    for root in [
        glib::user_data_dir(),
        glib::user_config_dir(),
        glib::user_cache_dir(),
    ] {
        migrate_directory(
            &root.join(LEGACY_DIRECTORY_NAME),
            &root.join(DATA_DIRECTORY_NAME),
        );
    }
}

fn migrate_directory(legacy: &Path, destination: &Path) {
    if !legacy.exists() {
        return;
    }
    if !destination.exists() {
        if let Err(error) = fs::rename(legacy, destination) {
            eprintln!(
                "Couldn't move {} to {}: {error}",
                legacy.display(),
                destination.display()
            );
        }
        return;
    }
    merge_directory(legacy, destination);
    let _ = fs::remove_dir(legacy);
}

fn merge_directory(source: &Path, destination: &Path) {
    let Ok(entries) = fs::read_dir(source) else {
        return;
    };
    for entry in entries.flatten() {
        let target = destination.join(entry.file_name());
        let path = entry.path();
        if !target.exists() {
            if let Err(error) = fs::rename(&path, &target) {
                eprintln!(
                    "Couldn't move {} to {}: {error}",
                    path.display(),
                    target.display()
                );
            }
        } else if path.is_dir() && target.is_dir() {
            merge_directory(&path, &target);
        }
    }
}

pub fn xylarblox_data_directory() -> PathBuf {
    glib::user_data_dir().join(DATA_DIRECTORY_NAME)
}

pub fn xylarblox_rosemary_versions_directory() -> PathBuf {
    xylarblox_data_directory().join("rosemary")
}

pub fn xylarblox_rosemary_directory(version: &str) -> PathBuf {
    xylarblox_rosemary_versions_directory().join(version)
}

pub fn xylarblox_prefix_directory() -> PathBuf {
    xylarblox_data_directory().join("prefix")
}

pub fn rosemary_default_prefix_directory() -> PathBuf {
    glib::user_data_dir()
        .join("rosemary")
        .join("prefixes")
        .join("default")
}

pub fn roblox_directory() -> PathBuf {
    xylarblox_data_directory().join("roblox")
}

pub fn studio_directory() -> PathBuf {
    xylarblox_data_directory().join("studio")
}

pub fn applications_directory() -> PathBuf {
    host_data_directory().join("applications")
}

pub fn mime_directory() -> PathBuf {
    host_data_directory().join("mime")
}

pub fn mime_defaults_file() -> PathBuf {
    if is_running_in_flatpak() {
        glib::home_dir().join(".config/mimeapps.list")
    } else {
        glib::user_config_dir().join("mimeapps.list")
    }
}

fn host_data_directory() -> PathBuf {
    if is_running_in_flatpak() {
        glib::home_dir().join(".local/share")
    } else {
        glib::user_data_dir()
    }
}

pub fn on_host_os(path: &Path) -> PathBuf {
    let belongs_to_host_os = HOST_OS_DIRECTORIES
        .iter()
        .any(|directory| path.starts_with(directory));
    if is_running_in_flatpak() && belongs_to_host_os {
        Path::new(HOST_OS_MOUNT).join(path.strip_prefix("/").unwrap_or(path))
    } else {
        path.to_owned()
    }
}

pub fn resolved_on_host_os(path: &Path) -> Option<PathBuf> {
    let mut path = on_host_os(path);
    for _ in 0..LONGEST_LINK_CHAIN {
        let Ok(link_target) = fs::read_link(&path) else {
            return path.canonicalize().ok();
        };
        path = on_host_os(&path.parent()?.join(link_target));
    }
    None
}

pub fn desktop_entry_icon_file() -> PathBuf {
    xylarblox_data_directory()
        .join("icons")
        .join("org.xylarblox.XylarBlox.png")
}

pub fn fast_flags_file() -> PathBuf {
    xylarblox_data_directory()
        .join("ClientSettings")
        .join("ClientAppSettings.json")
}

pub fn web_window_directory() -> PathBuf {
    xylarblox_data_directory().join("web-window")
}

pub fn logs_directory() -> PathBuf {
    xylarblox_data_directory().join("logs")
}

pub fn downloads_directory() -> PathBuf {
    glib::user_cache_dir().join("xylarblox").join("downloads")
}

pub fn butter_runner_directories() -> [PathBuf; 2] {
    [
        host_data_directory().join("butter").join("runners"),
        glib::home_dir().join(".var/app/io.github.microlift.butter/data/butter/runners"),
    ]
}

pub fn server_history_file() -> PathBuf {
    glib::user_config_dir()
        .join("xylarblox")
        .join("server-history.json")
}

pub fn regions_cache_file() -> PathBuf {
    glib::user_cache_dir()
        .join("xylarblox")
        .join("rovalra-regions.json")
}

pub fn vr_directory() -> PathBuf {
    glib::user_cache_dir().join("xylarblox").join("vr")
}

pub fn mods_directory() -> PathBuf {
    xylarblox_data_directory().join("modifications")
}

pub fn mods_backup_directory() -> PathBuf {
    xylarblox_data_directory().join("mods-backup")
}

pub fn mod_guard_file() -> PathBuf {
    glib::user_config_dir()
        .join("xylarblox")
        .join("mod-guard.json")
}

pub fn fast_flag_allowlist_file() -> PathBuf {
    glib::user_cache_dir()
        .join("xylarblox")
        .join("fast-flag-allowlist.json")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moves_a_legacy_directory_and_merges_missing_entries() {
        let root = std::env::temp_dir().join(format!("xylarblox-paths-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let legacy = root.join("quadra");
        let destination = root.join("xylarblox");
        fs::create_dir_all(legacy.join("prefix")).unwrap();
        fs::write(legacy.join("prefix/cookie"), "old").unwrap();

        migrate_directory(&legacy, &destination);
        assert_eq!(
            fs::read_to_string(destination.join("prefix/cookie")).unwrap(),
            "old"
        );
        assert!(!legacy.exists());

        fs::create_dir_all(legacy.join("downloads")).unwrap();
        fs::create_dir_all(destination.join("fonts")).unwrap();
        fs::write(legacy.join("downloads/file"), "new").unwrap();
        fs::write(destination.join("fonts/font"), "kept").unwrap();

        migrate_directory(&legacy, &destination);
        assert_eq!(
            fs::read_to_string(destination.join("downloads/file")).unwrap(),
            "new"
        );
        assert_eq!(
            fs::read_to_string(destination.join("fonts/font")).unwrap(),
            "kept"
        );
        assert!(!legacy.exists());
        let _ = fs::remove_dir_all(&root);
    }
}
