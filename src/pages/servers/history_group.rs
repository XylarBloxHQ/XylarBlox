use super::join_availability::JoinAvailability;
use super::time_since::time_since;
use crate::backend;
use crate::state::{AppState, JoinedServer, PlayedGame};
use adw::prelude::*;
use gtk::glib;
use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::rc::Rc;

const UNKNOWN_LOCATION: &str = "Location unknown";

#[derive(Clone, Default)]
struct ShownHistory {
    rows: Rc<RefCell<Vec<gtk::Widget>>>,
    expanded_games: Rc<RefCell<HashSet<u64>>>,
}

pub fn history_groups(
    state: &AppState,
    join_availability: &JoinAvailability,
) -> [adw::PreferencesGroup; 2] {
    let history_group = adw::PreferencesGroup::builder()
        .title("Recent servers")
        .description(
            "Go back to a server you've played on. If it's gone, Roblox puts you in another one.",
        )
        .build();

    let forget_row = adw::ButtonRow::builder()
        .title("Forget all")
        .css_classes(["destructive-action"])
        .build();
    forget_row.connect_activated(glib::clone!(
        #[weak]
        state,
        move |_| backend::forget_server_history(&state)
    ));
    let forget_group = adw::PreferencesGroup::new();
    forget_group.add(&forget_row);

    let shown = ShownHistory::default();
    show_history(
        &history_group,
        &forget_group,
        &shown,
        state,
        join_availability,
    );

    state.connect_server_history_notify(glib::clone!(
        #[weak]
        history_group,
        #[weak]
        forget_group,
        #[strong]
        shown,
        #[strong]
        join_availability,
        move |state| show_history(
            &history_group,
            &forget_group,
            &shown,
            state,
            &join_availability
        )
    ));

    [history_group, forget_group]
}

fn show_history(
    history_group: &adw::PreferencesGroup,
    forget_group: &adw::PreferencesGroup,
    shown: &ShownHistory,
    state: &AppState,
    join_availability: &JoinAvailability,
) {
    for row in shown.rows.borrow_mut().drain(..) {
        history_group.remove(&row);
    }

    let history = state.server_history();
    let rows: Vec<gtk::Widget> = if history.0.is_empty() {
        vec![nothing_played_row().upcast()]
    } else {
        history
            .0
            .iter()
            .map(|game| game_row(state, game, join_availability, &shown.expanded_games).upcast())
            .collect()
    };

    for row in &rows {
        history_group.add(row);
    }
    forget_group.set_visible(!history.0.is_empty());
    shown.rows.replace(rows);
}

fn nothing_played_row() -> adw::ActionRow {
    adw::ActionRow::builder()
        .title("Nothing here yet")
        .subtitle("Servers appear once you join a game.")
        .build()
}

fn game_row(
    state: &AppState,
    game: &PlayedGame,
    join_availability: &JoinAvailability,
    expanded_games: &Rc<RefCell<HashSet<u64>>>,
) -> adw::ExpanderRow {
    let title = if game.name.is_empty() {
        format!("Place {}", game.place_id)
    } else {
        game.name.clone()
    };
    let row = adw::ExpanderRow::builder()
        .title(title)
        .subtitle(game.last_played_at().map(time_since).unwrap_or_default())
        .use_markup(false)
        .build();

    let place_id = game.place_id;
    let play_button = suffix_button("Play");
    play_button.add_css_class("suggested-action");
    play_button.connect_clicked(glib::clone!(
        #[weak]
        state,
        move |_| backend::join_game(&state, place_id)
    ));
    join_availability.applies_to(&play_button);
    row.add_suffix(&play_button);

    if let Some(last_server) = game.servers.first() {
        let rejoin_button = rejoin_button(state, place_id, last_server, join_availability);
        rejoin_button.set_tooltip_text(Some("Back to the last server you were in"));
        row.add_suffix(&rejoin_button);
    }

    let (last_server, earlier_servers) = match game.servers.split_first() {
        Some((last_server, earlier_servers)) => (Some(last_server), earlier_servers.to_vec()),
        None => (None, Vec::new()),
    };
    if let Some(last_server) = last_server {
        row.add_row(&server_row(state, place_id, last_server, join_availability));
    }
    let earlier_servers = Cell::new(Some(earlier_servers));
    row.connect_expanded_notify(glib::clone!(
        #[weak]
        state,
        #[strong]
        join_availability,
        #[strong]
        expanded_games,
        move |row| {
            if !row.is_expanded() {
                expanded_games.borrow_mut().remove(&place_id);
                return;
            }
            expanded_games.borrow_mut().insert(place_id);
            let Some(earlier_servers) = earlier_servers.take() else {
                return;
            };
            for server in &earlier_servers {
                row.add_row(&server_row(&state, place_id, server, &join_availability));
            }
            row.add_row(&forget_game_row(&state, place_id));
        }
    ));
    let was_expanded = expanded_games.borrow().contains(&place_id);
    row.set_expanded(was_expanded);

    row
}

fn forget_game_row(state: &AppState, place_id: u64) -> adw::ActionRow {
    let forget_button = suffix_button("Forget");
    forget_button.add_css_class("destructive-action");
    forget_button.connect_clicked(glib::clone!(
        #[weak]
        state,
        move |_| {
            glib::idle_add_local_once(move || backend::forget_game(&state, place_id));
        }
    ));
    let row = adw::ActionRow::builder()
        .title("Forget this game")
        .subtitle("Takes it and its servers off this list")
        .build();
    row.add_suffix(&forget_button);
    row
}

fn server_row(
    state: &AppState,
    place_id: u64,
    server: &JoinedServer,
    join_availability: &JoinAvailability,
) -> adw::ActionRow {
    let title = server
        .location
        .as_deref()
        .or(server.address.as_deref())
        .unwrap_or(UNKNOWN_LOCATION);
    let row = adw::ActionRow::builder()
        .title(title)
        .subtitle(time_since(server.joined_at))
        .use_markup(false)
        .build();

    row.add_suffix(&rejoin_button(state, place_id, server, join_availability));

    row
}

fn rejoin_button(
    state: &AppState,
    place_id: u64,
    server: &JoinedServer,
    join_availability: &JoinAvailability,
) -> gtk::Button {
    let job_id = server.job_id.clone();
    let rejoin_button = suffix_button("Rejoin");
    rejoin_button.connect_clicked(glib::clone!(
        #[weak]
        state,
        move |_| backend::rejoin_server(&state, place_id, &job_id)
    ));
    join_availability.applies_to(&rejoin_button);

    rejoin_button
}

fn suffix_button(label: &str) -> gtk::Button {
    gtk::Button::builder()
        .label(label)
        .valign(gtk::Align::Center)
        .build()
}
