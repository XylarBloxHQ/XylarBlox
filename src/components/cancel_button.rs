use crate::backend;
use crate::state::AppState;
use gtk::glib;
use gtk::prelude::*;

const PROPERTIES_THAT_DECIDE_CANCELLING: [&str; 4] = [
    "running",
    "stopping",
    "roblox-graphics-started",
    "task-can-be-cancelled",
];

fn is_opening(state: &AppState) -> bool {
    state.running() && !state.roblox_graphics_started() && !state.stopping()
}

pub fn cancel_button(state: &AppState) -> gtk::Button {
    let button = gtk::Button::builder()
        .label("Cancel")
        .css_classes(["flat"])
        .halign(gtk::Align::Center)
        .build();

    button.connect_clicked(glib::clone!(
        #[weak]
        state,
        move |_| {
            if is_opening(&state) {
                backend::stop(&state);
            } else {
                backend::cancel_task(&state);
            }
        }
    ));
    state.follow_properties(
        &PROPERTIES_THAT_DECIDE_CANCELLING,
        glib::clone!(
            #[weak]
            button,
            move |state| button.set_visible(state.task_can_be_cancelled() || is_opening(state))
        ),
    );

    button
}
