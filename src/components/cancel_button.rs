use crate::backend;
use crate::localization::tr;
use crate::state::AppState;
use gtk::glib;
use gtk::prelude::*;

const PROPERTIES_THAT_DECIDE_CANCELLING: [&str; 6] = [
    "running",
    "player-stopping",
    "studio-stopping",
    "player-graphics-started",
    "studio-graphics-started",
    "task-can-be-cancelled",
];

pub fn cancel_button(state: &AppState) -> gtk::Button {
    let button = gtk::Button::builder()
        .label(tr("Cancel"))
        .css_classes(["flat"])
        .halign(gtk::Align::Center)
        .build();

    button.connect_clicked(glib::clone!(
        #[weak]
        state,
        move |_| {
            match state.opening_client() {
                Some(client) if !state.task_can_be_cancelled() => backend::stop(&state, client),
                _ => backend::cancel_task(&state),
            }
        }
    ));
    state.follow_properties(
        &PROPERTIES_THAT_DECIDE_CANCELLING,
        glib::clone!(
            #[weak]
            button,
            move |state| {
                button
                    .set_visible(state.task_can_be_cancelled() || state.opening_client().is_some())
            }
        ),
    );

    button
}
