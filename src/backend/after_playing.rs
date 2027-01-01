use super::{account, android, cache, launch, prefix, side_windows};
use crate::state::{AppState, Client};
use std::path::PathBuf;

pub enum Cleanup {
    InPrefix {
        prefix_directory: PathBuf,
        log_files: Vec<PathBuf>,
        clears_traces: bool,
        signs_out: bool,
    },
    OfAndroid {
        profile: PathBuf,
        primary: bool,
    },
}

impl Cleanup {
    pub fn wanted_by(state: &AppState) -> Option<Self> {
        Self::of(
            state,
            prefix::directory_for(&state.prefix())?,
            Client::ALL.map(launch::log_file_of).into(),
        )
    }

    pub fn wanted_in(state: &AppState, prefix_directory: PathBuf) -> Option<Self> {
        let log_file = prefix_directory.join(side_windows::LOG_FILE);
        Self::of(state, prefix_directory, vec![log_file])
    }

    pub fn wanted_on_android(state: &AppState) -> Option<Self> {
        Self::wanted_for_android_account(state, &state.android_account(), true)
    }

    pub fn wanted_for_android_account(
        state: &AppState,
        account: &str,
        primary: bool,
    ) -> Option<Self> {
        state.clear_traces_after_playing().then(|| Self::OfAndroid {
            profile: android::profile_directory(account),
            primary,
        })
    }

    fn of(state: &AppState, prefix_directory: PathBuf, log_files: Vec<PathBuf>) -> Option<Self> {
        let clears_traces = state.clear_traces_after_playing();
        let signs_out = state.sign_out_after_playing();
        (clears_traces || signs_out).then_some(Self::InPrefix {
            prefix_directory,
            log_files,
            clears_traces,
            signs_out,
        })
    }

    pub fn run(&self) -> Vec<String> {
        let mut failures = Vec::new();
        let traces = match self {
            Self::InPrefix {
                prefix_directory,
                log_files,
                clears_traces,
                signs_out,
            } => {
                if *signs_out {
                    failures.extend(account::remove_session(prefix_directory));
                }
                clears_traces.then(|| cache::remove_traces(prefix_directory, log_files))
            }
            Self::OfAndroid { profile, primary } => Some(android::remove_traces(profile, *primary)),
        };
        if let Some(Err(error)) = traces {
            failures.push(format!("{error:#}"));
        }
        failures
    }
}
