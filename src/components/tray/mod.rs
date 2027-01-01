#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "windows")]
mod windows;

#[cfg(target_os = "linux")]
pub use linux::TrayIcon;
#[cfg(target_os = "windows")]
pub use windows::TrayIcon;

use super::play_action::{PROPERTIES_THAT_DECIDE_PLAY_ACTION, PlayAction};
use super::roblox_status::{PROPERTIES_THAT_DECIDE_STATUS, status_text};
use crate::state::{AppState, Client};

const MOST_RECENT_GAMES: usize = 5;
const PROPERTIES_THAT_DECIDE_RECENT_GAMES: [&str; 1] = ["server-history"];

#[derive(Clone, Copy)]
pub enum TrayRequest {
    OpenHome,
    OpenSettings,
    PerformPlayAction,
    JoinGame(u64),
    Quit,
}

struct RecentGame {
    place_id: u64,
    title: String,
}

struct TrayStatus {
    play_action: PlayAction,
    play_action_is_available: bool,
    description: String,
    recent_games: Vec<RecentGame>,
    can_join_games: bool,
}

impl TrayStatus {
    fn of(state: &AppState) -> Self {
        let client = state.selected_client();
        let play_action = PlayAction::for_client(state, client);
        Self {
            play_action,
            play_action_is_available: play_action.is_available(state),
            description: status_text(state, client),
            recent_games: recent_games(state),
            can_join_games: PlayAction::Play(Client::Player).is_available(state),
        }
    }
}

fn recent_games(state: &AppState) -> Vec<RecentGame> {
    state
        .server_history()
        .pinned_first()
        .take(MOST_RECENT_GAMES)
        .map(|game| RecentGame {
            place_id: game.place_id,
            title: game.title(),
        })
        .collect()
}

fn properties_that_decide_tray_status() -> Vec<&'static str> {
    let mut properties: Vec<&str> = PROPERTIES_THAT_DECIDE_PLAY_ACTION
        .into_iter()
        .chain(PROPERTIES_THAT_DECIDE_STATUS)
        .chain(PROPERTIES_THAT_DECIDE_RECENT_GAMES)
        .collect();
    properties.sort_unstable();
    properties.dedup();
    properties
}
