use super::background::{run_quietly, run_task};
use super::file_removal::{entries_of, is_older_than, remove_all};
use super::{accounts, android, launch, prefix};
use crate::localization::tr;
use crate::state::{AppState, Client, Runtime};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

const USERS_INSIDE_PREFIX: &str = "root/Users";
const ROBLOX_INSIDE_USER: &str = "Library/Roblox";
const TEMPORARY_STORAGE_INSIDE_PREFIX: &str = "root/private/tmp/Roblox/rbx-storage";
const TEMPORARY_FILES_INSIDE_PREFIX: &str = "root/private/tmp/Roblox";
const LOGS_INSIDE_USER: &str = "Library/Logs/Roblox";
const LOGS_ARE_KEPT_FOR: Duration = Duration::from_secs(7 * 24 * 60 * 60);
const APP_CACHES_INSIDE_USER: &str = "Library/Caches";
const ROBLOX_APP_PREFIX: &str = "com.roblox.";
const CACHED_ENTRIES: [&str; 7] = [
    "OTAPatchBackups",
    "rbx-storage",
    "rbx-storage-sc",
    "rbx-storage.id",
    "rbx-storage.db",
    "rbx-storage.db-shm",
    "rbx-storage.db-wal",
];

pub fn clear(state: &AppState, when_finished: impl FnOnce(u64) + 'static) {
    if state.busy() {
        return;
    }
    if state.running() {
        state.report_error(tr("Quit Roblox before you clear its cache."));
        return;
    }
    if state.runtime() == Runtime::Yx {
        state.report_error(tr("yx cache management is not available yet."));
        return;
    }
    if state.runtime() == Runtime::Android {
        let profile = android::profile_directory(&state.android_account());
        run_task(
            state,
            move |progress| {
                progress.step(tr("Emptying the Roblox cache"));
                android::remove_cached(&profile)
            },
            move |_, freed| when_finished(freed),
        );
        return;
    }
    let Some(prefix_directory) = prefix::directory_for(&state.prefix()) else {
        state.report_error(tr(
            "Only the cache of the prefix XylarBlox manages can be cleared.",
        ));
        return;
    };

    run_task(
        state,
        move |progress| {
            progress.step(tr("Emptying the Roblox cache"));
            remove_cached(&prefix_directory)
        },
        move |_, freed| when_finished(freed),
    );
}

pub fn remove_old_logs_quietly(state: &AppState) {
    if !state.clear_old_logs() || state.running() || state.runtime() == Runtime::Yx {
        return;
    }
    let prefix_directory = prefix::directory_for(&state.prefix());
    let android_accounts = accounts::names_for(state, Runtime::Android);
    run_quietly(
        move || {
            for name in android_accounts {
                android::remove_old_logs(&android::profile_directory(&name), LOGS_ARE_KEPT_FOR)?;
            }
            match prefix_directory {
                Some(prefix_directory) => {
                    remove_logs_older_than(&prefix_directory, LOGS_ARE_KEPT_FOR)
                }
                None => Ok(0),
            }
        },
        |removed| {
            if let Err(error) = removed {
                eprintln!("Couldn't delete old logs: {error:#}");
            }
        },
    );
}

fn remove_logs_older_than(prefix_directory: &Path, age: Duration) -> anyhow::Result<u64> {
    let logs = entries_of(&prefix_directory.join(USERS_INSIDE_PREFIX))
        .iter()
        .flat_map(|user| entries_of(&user.join(LOGS_INSIDE_USER)))
        .chain(Client::ALL.map(launch::log_file_of))
        .filter(|log| is_older_than(log, age))
        .collect();
    remove_all(logs)
}

pub fn remove_traces(prefix_directory: &Path, log_files: &[PathBuf]) -> anyhow::Result<u64> {
    let mut paths = cached_paths(prefix_directory);
    paths.extend(trace_paths(prefix_directory));
    paths.extend_from_slice(log_files);
    remove_all(paths)
}

fn remove_cached(prefix_directory: &Path) -> anyhow::Result<u64> {
    remove_all(cached_paths(prefix_directory))
}

fn cached_paths(prefix_directory: &Path) -> Vec<PathBuf> {
    let users = prefix_directory.join(USERS_INSIDE_PREFIX);
    let mut paths = vec![prefix_directory.join(TEMPORARY_STORAGE_INSIDE_PREFIX)];
    for user in fs::read_dir(users).into_iter().flatten().flatten() {
        let roblox = user.path().join(ROBLOX_INSIDE_USER);
        paths.extend(CACHED_ENTRIES.iter().map(|entry| roblox.join(entry)));
    }
    paths.retain(|path| path.symlink_metadata().is_ok());
    paths
}

fn trace_paths(prefix_directory: &Path) -> Vec<PathBuf> {
    let mut paths = vec![prefix_directory.join(TEMPORARY_FILES_INSIDE_PREFIX)];
    for user in entries_of(&prefix_directory.join(USERS_INSIDE_PREFIX)) {
        paths.push(user.join(LOGS_INSIDE_USER));
        paths.extend(
            entries_of(&user.join(APP_CACHES_INSIDE_USER))
                .into_iter()
                .filter(|cache| {
                    cache
                        .file_name()
                        .is_some_and(|name| name.to_string_lossy().starts_with(ROBLOX_APP_PREFIX))
                }),
        );
    }
    paths
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn traces_are_logs_and_caches_of_roblox_only() {
        let root = std::env::temp_dir().join(format!("xylarblox-traces-{}", std::process::id()));
        let library = root.join(USERS_INSIDE_PREFIX).join("someone/Library");
        for directory in [
            "Logs/Roblox",
            "Logs/Other",
            "Caches/com.roblox.RobloxPlayer",
            "Caches/com.other",
            "Cookies",
            "Roblox/LocalStorage",
        ] {
            fs::create_dir_all(library.join(directory)).unwrap();
        }

        let mut paths = trace_paths(&root);
        paths.sort();
        assert_eq!(
            paths,
            [
                library.join("Caches/com.roblox.RobloxPlayer"),
                library.join("Logs/Roblox"),
                root.join(TEMPORARY_FILES_INSIDE_PREFIX),
            ]
        );
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn clears_only_the_cache_and_counts_what_it_freed() {
        let root = std::env::temp_dir().join(format!("xylarblox-cache-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let roblox = root
            .join(USERS_INSIDE_PREFIX)
            .join("someone")
            .join(ROBLOX_INSIDE_USER);
        fs::create_dir_all(roblox.join("OTAPatchBackups/ui")).unwrap();
        fs::create_dir_all(roblox.join("LocalStorage")).unwrap();
        fs::write(roblox.join("OTAPatchBackups/ui/patch"), [0; 100]).unwrap();
        fs::write(roblox.join("rbx-storage.db"), [0; 50]).unwrap();
        fs::write(roblox.join("LocalStorage/keep"), "kept").unwrap();
        let temporary = root.join(TEMPORARY_STORAGE_INSIDE_PREFIX);
        fs::create_dir_all(&temporary).unwrap();
        fs::write(temporary.join("asset"), [0; 25]).unwrap();

        assert_eq!(remove_cached(&root).unwrap(), 175);
        assert!(!roblox.join("OTAPatchBackups").exists());
        assert!(!roblox.join("rbx-storage.db").exists());
        assert!(!temporary.exists());
        assert!(roblox.join("LocalStorage/keep").exists());
        assert_eq!(remove_cached(&root).unwrap(), 0);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn only_old_logs_are_removed() {
        let prefix = std::env::temp_dir().join(format!("xylarblox-logs-{}", std::process::id()));
        let logs = prefix
            .join(USERS_INSIDE_PREFIX)
            .join("someone")
            .join(LOGS_INSIDE_USER);
        fs::create_dir_all(&logs).unwrap();
        for (name, days) in [("old.log", 8), ("new.log", 1)] {
            let file = fs::File::create(logs.join(name)).unwrap();
            let age = Duration::from_secs(days * 24 * 60 * 60);
            file.set_modified(std::time::SystemTime::now() - age)
                .unwrap();
        }
        let is_old = |name: &str| is_older_than(&logs.join(name), LOGS_ARE_KEPT_FOR);
        assert!(is_old("old.log"));
        assert!(!is_old("new.log"));
        assert!(!is_old("missing.log"));
        fs::remove_dir_all(&prefix).unwrap();
    }
}
