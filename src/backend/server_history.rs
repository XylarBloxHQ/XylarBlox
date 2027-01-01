use super::background::run_quietly;
use super::game_activity::GameEvent;
use super::game_details;
use super::paths;
use super::regions::PickedServer;
use crate::state::{AppState, Client, JoinedServer, NO_PLACE, ServerHistory};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use crate::state::{AppState, JoinedServer, NO_PLACE, ServerHistory};
use std::cell::Cell;
use std::fs;
use std::io::ErrorKind;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

thread_local! {
    static VISIT_BEGAN_AT: Cell<Option<Instant>> = const { Cell::new(None) };
}

pub fn initialize(state: &AppState) {
    state.set_server_history(read());
    state.connect_player_running_notify(|state| {
        if !state.is_running(Client::Player) {
            finish_visit(state);
        }
    });
}

pub fn follow_game(state: &AppState, events: &[GameEvent]) {
    for event in events {
        match event {
            GameEvent::Joining {
                place_id,
                job_id,
                server_address,
            } => {
                finish_visit(state);
                begin_visit(state, *place_id);
                if !state.skip_server_history() {
                    remember_join(state, *place_id, job_id.clone(), server_address.clone());
                }
            }
            GameEvent::Left | GameEvent::ShowingRobloxHome => finish_visit(state),
            _ => {}
        }
    }
}

fn begin_visit(state: &AppState, place_id: u64) {
    state.set_current_place(place_id);
    VISIT_BEGAN_AT.set(Some(Instant::now()));
}

fn finish_visit(state: &AppState) {
    let Some(began_at) = VISIT_BEGAN_AT.take() else {
        return;
    };
    let place_id = state.current_place();
    state.set_current_place(NO_PLACE);
    if !state.skip_server_history() {
        let seconds = began_at.elapsed().as_secs();
        save(
            state,
            state.server_history().with_playtime(place_id, seconds),
        );
    }
}

pub fn remember_location(state: &AppState, job_id: &str, location: &str) {
    save(
        state,
        state.server_history().with_location(job_id, location),
    );
}

pub fn forget_all(state: &AppState) {
    save(state, state.server_history().with_only_pins());
}

pub fn set_pinned(state: &AppState, place_id: u64, pinned: bool) {
    save(state, state.server_history().with_pinned(place_id, pinned));
}

pub fn forget_game(state: &AppState, place_id: u64) {
    save(state, state.server_history().without_game(place_id));
}

fn remember_join(state: &AppState, place_id: u64, job_id: String, server_address: Option<String>) {
    let joined_server = JoinedServer {
        job_id,
        address: server_address,
        location: None,
        joined_at: seconds_since_epoch(),
    };
    save(
        state,
        state.server_history().with_join(place_id, joined_server),
    );

    if !state.server_history().name_of(place_id).is_some() {
        fetch_game_name(state, place_id);
    }
}

fn fetch_game_name(state: &AppState, place_id: u64) {
    let state = state.clone();
    run_quietly(
        move || game_details::fetch(place_id),
        move |details| match details {
            Ok(details) => save(
                &state,
                state
                    .server_history()
                    .with_game_name(place_id, &details.name),
            ),
            Err(error) => eprintln!("Couldn't get the name of place {place_id}: {error:#}"),
        },
    );
}

fn save(state: &AppState, history: ServerHistory) {
    let path = paths::server_history_file();
    let written = path
        .parent()
        .map_or(Ok(()), fs::create_dir_all)
        .map_err(anyhow::Error::from)
        .and_then(|()| Ok(serde_json::to_string_pretty(&history)?))
        .and_then(|contents| {
            let unfinished_path = path.with_extension("json.partial");
            fs::write(&unfinished_path, contents)?;
            Ok(fs::rename(&unfinished_path, &path)?)
        });
    if let Err(error) = written {
        eprintln!(
            "Couldn't save the server history to {}: {error:#}",
            path.display()
        );
    }

    state.set_server_history(history);
}

fn read() -> ServerHistory {
    let path = paths::server_history_file();
    match fs::read_to_string(&path) {
        Ok(contents) => serde_json::from_str(&contents).unwrap_or_else(|error| {
            eprintln!(
                "Ignoring the invalid server history in {}: {error}",
                path.display()
            );
            ServerHistory::default()
        }),
        Err(error) if error.kind() == ErrorKind::NotFound => ServerHistory::default(),
        Err(error) => {
            eprintln!(
                "Couldn't read the server history from {}: {error}",
                path.display()
            );
            ServerHistory::default()
        }
    }
}

fn seconds_since_epoch() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|since_epoch| i64::try_from(since_epoch.as_secs()).ok())
        .unwrap_or_default()
}
