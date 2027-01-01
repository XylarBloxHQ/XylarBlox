use super::{account, prefix};
use crate::state::{AppState, Client};
use gtk::glib;
use std::time::Duration;

const CHECK_EVERY: Duration = Duration::from_secs(2);
const TIME_TO_FINISH_SIGNING_IN: Duration = Duration::from_secs(3);

pub fn close_roblox_once_signed_in(state: &AppState) {
    let session_before = saved_session(state);
    let state = state.clone();
    glib::spawn_future_local(async move {
        while state.busy() || state.is_running(Client::Player) {
            glib::timeout_future(CHECK_EVERY).await;
            let session = saved_session(&state);
            if state.is_running(Client::Player) && session.is_some() && session != session_before {
                glib::timeout_future(TIME_TO_FINISH_SIGNING_IN).await;
                super::stop(&state, Client::Player);
                return;
            }
        }
    });
}

fn saved_session(state: &AppState) -> Option<String> {
    prefix::directory_for(&state.prefix())
        .and_then(|prefix_directory| account::session_cookie(&prefix_directory))
}
