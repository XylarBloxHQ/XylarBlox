mod android;
mod key_store;
mod sealed_file;
mod vault;

use super::background::run_quietly;
use super::download::remove_directory_if_present;
use super::{account, accounts, paths, prefix, web_window};
use crate::backend::android::profile_directory as android_profile_directory;
use crate::state::{AppState, Runtime};
use android::AndroidVault;
use gtk::glib;
use gtk::prelude::*;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use vault::Vault;

pub const MEMORY_FOLDER: &str = "xylarblox-session";
const SEALED_FOLDER: &str = "session";
const SEALED_EXTENSION: &str = "sealed";
const WEB_WINDOW_FOLDER: &str = "web";
const ANDROID_NAME: &str = "android";

type Key = [u8; sealed_file::KEY_BYTES];

static KEY: Mutex<Option<Key>> = Mutex::new(None);
static SESSION_FILES: Mutex<SessionFiles> = Mutex::new(SessionFiles {
    roblox_uses: Vec::new(),
});

pub struct SessionFiles {
    roblox_uses: Vec<PathBuf>,
}

impl SessionFiles {
    fn are_free(&self, prefix_directory: &Path) -> bool {
        !self.roblox_uses.iter().any(|used| used == prefix_directory)
    }

    fn release(&mut self, prefix_directory: &Path) {
        if let Some(index) = self
            .roblox_uses
            .iter()
            .position(|used| used == prefix_directory)
        {
            self.roblox_uses.swap_remove(index);
        }
    }
}

pub fn session_files() -> MutexGuard<'static, SessionFiles> {
    SESSION_FILES
        .lock()
        .unwrap_or_else(|error| error.into_inner())
}

enum OpenVault {
    Rosemary(Vault),
    Android(AndroidVault),
}

pub struct OpenSession {
    used_directory: PathBuf,
    vault: OpenVault,
    key: Key,
}

impl OpenSession {
    pub fn close(self, stays_encrypted: bool) -> anyhow::Result<()> {
        let mut session_files = session_files();
        session_files.release(&self.used_directory);
        if !session_files.are_free(&self.used_directory) {
            return Ok(());
        }
        match (self.vault, stays_encrypted) {
            (OpenVault::Rosemary(vault), true) => vault.lock(&self.key),
            (OpenVault::Rosemary(vault), false) => vault.dissolve(&self.key),
            (OpenVault::Android(vault), true) => vault.lock(&self.key),
            (OpenVault::Android(vault), false) => vault.dissolve(&self.key),
        }
    }
}

pub fn initialize(state: &AppState) {
    if state.encrypt_session() {
        lock_quietly(state);
    }
    state.connect_notify_local(Some("encrypt-session"), |state, _| {
        if state.running() {
            return;
        }
        if state.encrypt_session() {
            lock_quietly(state);
        } else {
            dissolve_quietly(state);
        }
    });
}

pub fn open(state: &AppState) -> anyhow::Result<Option<OpenSession>> {
    match prefix::directory_for(&state.prefix()) {
        Some(prefix_directory) => open_in(state, &prefix_directory),
        None => Ok(None),
    }
}

pub fn open_in(state: &AppState, prefix_directory: &Path) -> anyhow::Result<Option<OpenSession>> {
    let vault = vault_of(prefix_directory);
    if !state.encrypt_session() {
        if vault.is_in_use() && session_files().are_free(prefix_directory) {
            vault.dissolve(&key()?)?;
        }
        return Ok(None);
    }
    let key = key()?;
    let mut session_files = session_files();
    if session_files.are_free(prefix_directory) {
        vault.open_in_memory(&key)?;
    }
    session_files.roblox_uses.push(prefix_directory.to_owned());
    Ok(Some(OpenSession {
        used_directory: prefix_directory.to_owned(),
        vault: OpenVault::Rosemary(vault),
        key,
    }))
}

pub fn open_android(state: &AppState) -> anyhow::Result<Option<OpenSession>> {
    open_android_profile(state, &state.android_account())
}

pub fn open_android_profile(
    state: &AppState,
    account: &str,
) -> anyhow::Result<Option<OpenSession>> {
    let vault = android_vault(account);
    if !state.encrypt_session() {
        if vault.is_in_use() {
            vault.dissolve(&key()?)?;
        }
        return Ok(None);
    }
    let key = key()?;
    let mut session_files = session_files();
    vault.open_in_memory(&key)?;
    let used_directory = vault.profile.clone();
    session_files.roblox_uses.push(used_directory.clone());
    Ok(Some(OpenSession {
        used_directory,
        vault: OpenVault::Android(vault),
        key,
    }))
}

pub fn android_profiles_in_memory(account: &str) -> PathBuf {
    memory_folder(Some(&android_profile_directory(account)))
}

fn android_vault(account: &str) -> AndroidVault {
    let profile = android_profile_directory(account);
    let sealed_file = if accounts::is_main_profile(account) {
        sealed_folder()
            .join(ANDROID_NAME)
            .with_extension(SEALED_EXTENSION)
    } else {
        sealed_folder()
            .join(format!(
                "{ANDROID_NAME}-{}",
                accounts::profile_slug(account)
            ))
            .with_extension(SEALED_EXTENSION)
    };
    AndroidVault {
        profile_in_memory: android_profiles_in_memory(account)
            .join(profile.file_name().unwrap_or_default()),
        sealed_file,
        profile,
    }
}

pub fn is_signed_in(prefix_directory: &Path) -> bool {
    vault_of(prefix_directory).holds_a_sign_in()
}

pub fn is_signed_in_on_android(account: &str) -> bool {
    android_vault(account).holds_a_sign_in()
}

pub fn android_identity(account: &str) -> Option<String> {
    let vault = android_vault(account);
    if vault.profile_in_memory.is_dir() {
        return std::fs::read_to_string(vault.profile_in_memory.join("identity")).ok();
    }
    if vault.sealed_file.is_file() {
        let known_key = (*KEY.lock().unwrap_or_else(|error| error.into_inner()))?;
        return vault
            .sealed_files(&known_key)
            .ok()?
            .into_iter()
            .find(|file| file.name == "identity")
            .and_then(|file| String::from_utf8(file.contents).ok());
    }
    std::fs::read_to_string(vault.profile.join("identity"))
        .ok()
        .or_else(|| {
            vault
                .profile
                .is_dir()
                .then(|| key_store::android_identity(&vault.profile))
                .flatten()
        })
}

pub fn forget_android(account: &str) -> anyhow::Result<()> {
    let _session_files = session_files();
    android_vault(account).forget()
}

pub fn saved_cookies(prefix_directory: &Path) -> Vec<String> {
    let known_key = *KEY.lock().unwrap_or_else(|error| error.into_inner());
    known_key
        .and_then(|key| vault_of(prefix_directory).saved_texts(&key).ok())
        .unwrap_or_default()
}

pub fn forget(prefix_directory: &Path) -> anyhow::Result<()> {
    vault_of(prefix_directory).forget()
}

pub fn web_window_folder(prefix_directory: Option<&Path>) -> PathBuf {
    memory_folder(prefix_directory).join(WEB_WINDOW_FOLDER)
}

fn lock_quietly(state: &AppState) {
    let session_directories = accounts::session_directories(state);
    let android_accounts = accounts::names_for(state, Runtime::Android);
    let state = state.clone();
    run_quietly(
        move || {
            let key = key()?;
            let session_files = session_files();
            session_directories
                .iter()
                .filter(|directory| session_files.are_free(directory))
                .try_for_each(|directory| {
                    remove_directory_if_present(&web_window::data_directory(Some(directory)))?;
                    vault_of(directory).lock(&key)
                })?;
            android_accounts
                .iter()
                .map(|name| android_vault(name))
                .filter(|vault| session_files.are_free(&vault.profile))
                .try_for_each(|vault| vault.lock(&key))
        },
        move |locked| {
            if let Err(error) = locked {
                state.report_error(&format!(
                    "Your Roblox sign-in couldn't be encrypted. Turn the option on again to retry: {error:#}"
                ));
                state.set_encrypt_session(false);
            }
            account::refresh(&state);
            state.notify("signed-in");
        },
    );
}

fn dissolve_quietly(state: &AppState) {
    let session_directories = accounts::session_directories(state);
    let android_accounts = accounts::names_for(state, Runtime::Android);
    let state = state.clone();
    run_quietly(
        move || {
            let session_files = session_files();
            let vaults: Vec<Vault> = session_directories
                .iter()
                .filter(|directory| session_files.are_free(directory))
                .map(|directory| vault_of(directory))
                .filter(Vault::is_in_use)
                .collect();
            let android: Vec<_> = android_accounts
                .iter()
                .map(|name| android_vault(name))
                .filter(|vault| session_files.are_free(&vault.profile) && vault.is_in_use())
                .collect();
            if vaults.is_empty() && android.is_empty() {
                return Ok(());
            }
            let key = key()?;
            vaults.iter().try_for_each(|vault| vault.dissolve(&key))?;
            android.iter().try_for_each(|vault| vault.dissolve(&key))
        },
        move |dissolved| {
            if let Err(error) = dissolved {
                state.report_error(&format!(
                    "Your encrypted Roblox sign-in couldn't be unlocked. Unlock your keyring and try again, or use Sign out to start over: {error:#}"
                ));
            }
            account::refresh(&state);
        },
    );
}

fn key() -> anyhow::Result<Key> {
    let mut known_key = KEY.lock().unwrap_or_else(|error| error.into_inner());
    if let Some(key) = *known_key {
        return Ok(key);
    }
    let key = key_store::load_or_create(&sealed_folder(), something_is_sealed(&sealed_folder()))?;
    *known_key = Some(key);
    Ok(key)
}

fn something_is_sealed(folder: &Path) -> bool {
    std::fs::read_dir(folder).is_ok_and(|entries| {
        entries
            .flatten()
            .any(|entry| entry.path().extension() == Some(OsStr::new(SEALED_EXTENSION)))
    })
}

pub fn sealed_file(prefix_directory: &Path) -> PathBuf {
    sealed_folder()
        .join(web_window::data_name(Some(prefix_directory)))
        .with_extension(SEALED_EXTENSION)
}

fn vault_of(prefix_directory: &Path) -> Vault {
    Vault {
        prefix_directory: prefix_directory.to_owned(),
        sealed_file: sealed_file(prefix_directory),
        memory_folder: memory_folder(Some(prefix_directory)),
    }
}

fn sealed_folder() -> PathBuf {
    paths::xylarblox_data_directory().join(SEALED_FOLDER)
}

fn memory_folder(prefix_directory: Option<&Path>) -> PathBuf {
    glib::user_runtime_dir()
        .join(MEMORY_FOLDER)
        .join(web_window::data_name(prefix_directory))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn android_profiles_have_separate_vaults_and_leave_the_original_in_place() {
        let main = android_vault("Main");
        let first = android_vault("First");
        let second = android_vault("Second");

        assert!(main.profile.ends_with("profiles/default"));
        assert!(main.sealed_file.ends_with("session/android.sealed"));
        assert_ne!(first.sealed_file, main.sealed_file);
        assert_ne!(first.sealed_file, second.sealed_file);
        assert_ne!(first.profile_in_memory, main.profile_in_memory);
        assert_ne!(first.profile_in_memory, second.profile_in_memory);
    }

    #[test]
    fn a_session_roblox_uses_is_not_free() {
        let files = SessionFiles {
            roblox_uses: vec![PathBuf::from("/prefix")],
        };
        assert!(!files.are_free(Path::new("/prefix")));
        assert!(files.are_free(Path::new("/other-account")));
    }

    #[test]
    fn a_session_two_apps_use_is_free_once_both_let_go() {
        let prefix = Path::new("/prefix");
        let mut files = SessionFiles {
            roblox_uses: vec![prefix.to_owned(), prefix.to_owned()],
        };
        files.release(prefix);
        assert!(!files.are_free(prefix));
        files.release(prefix);
        assert!(files.are_free(prefix));
    }
}
