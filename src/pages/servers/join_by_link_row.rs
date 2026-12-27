use super::join_availability::JoinAvailability;
use super::place_link::{JoinTarget, join_target_in};
use crate::backend;
use crate::state::AppState;
use adw::prelude::*;
use gtk::glib;

const INVALID_INPUT_STYLE: &str = "error";

pub fn join_by_link_row(state: &AppState, join_availability: &JoinAvailability) -> adw::EntryRow {
    let row = adw::EntryRow::builder()
        .title("Paste a game ID, game link or private server link")
        .show_apply_button(true)
        .build();

    row.connect_apply(glib::clone!(
        #[strong]
        state,
        move |row| {
            let Some(target) = join_target_in(&row.text()) else {
                row.add_css_class(INVALID_INPUT_STYLE);
                return;
            };
            row.set_text("");
            match target {
                JoinTarget::Game(place_id) => backend::join_game(&state, place_id),
                JoinTarget::Link(link) => backend::open_link(&state, link),
            }
        }
    ));
    row.connect_changed(|row| row.remove_css_class(INVALID_INPUT_STYLE));

    join_availability.applies_to(&row);
    row
}
