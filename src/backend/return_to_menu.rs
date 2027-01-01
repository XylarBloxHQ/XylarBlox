use super::game_activity::GameEvent;
use crate::state::{AppState, Client};
use gtk::glib;
use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

const TIME_TO_JOIN_ANOTHER_GAME: Duration = Duration::from_secs(4);

pub fn follower(state: &AppState) -> impl Fn(&AppState, &[GameEvent]) + 'static {
    let has_joined = Rc::new(Cell::new(false));
    let latest_visit = Rc::new(Cell::new(0_u32));
    state.connect_properties_notify(
        &["player-running"],
        glib::clone!(
            #[strong]
            has_joined,
            #[strong]
            latest_visit,
            move |_| {
                has_joined.set(false);
                latest_visit.set(latest_visit.get().wrapping_add(1));
            }
        ),
    );
    move |state, events| {
        for event in events {
            match event {
                GameEvent::OpeningGame | GameEvent::Joining { .. } => {
                    has_joined.set(true);
                    latest_visit.set(latest_visit.get().wrapping_add(1));
                }
                GameEvent::ShowingRobloxHome if has_joined.get() && closes_with_the_game(state) => {
                    let visit = latest_visit.get();
                    glib::timeout_add_local_once(
                        TIME_TO_JOIN_ANOTHER_GAME,
                        glib::clone!(
                            #[strong]
                            state,
                            #[strong]
                            latest_visit,
                            move || {
                                if latest_visit.get() == visit && closes_with_the_game(&state) {
                                    super::stop(&state, Client::Player);
                                }
                            }
                        ),
                    );
                }
                _ => {}
            }
        }
    }
}

fn closes_with_the_game(state: &AppState) -> bool {
    state.is_running(Client::Player) && (state.roblox_menu_open() || state.close_after_leaving())
}
