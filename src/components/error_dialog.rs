use super::logs_dialog::logs_dialog;
use crate::localization::{tr, tr_format};
use crate::state::AppState;
use adw::prelude::*;
use gtk::glib;

const CLOSE_RESPONSE: &str = "close";
const LOGS_RESPONSE: &str = "logs";

pub fn show_errors_from(state: &AppState, window: &adw::ApplicationWindow) {
    state.connect_error_message_notify(glib::clone!(
        #[weak]
        window,
        move |state| {
            window.present();
            dialog(tr("That didn't work"), &state.error_message()).present(Some(&window));
        }
    ));
    state.connect_launch_problem_notify(glib::clone!(
        #[weak]
        window,
        move |state| {
            window.present();
            launch_problem_dialog(state, &window).present(Some(&window));
        }
    ));
}

fn dialog(heading: &str, body: &str) -> adw::AlertDialog {
    let dialog = adw::AlertDialog::new(Some(heading), Some(body));
    dialog.add_response(CLOSE_RESPONSE, tr("Close"));
    dialog.set_close_response(CLOSE_RESPONSE);
    dialog
}

fn launch_problem_dialog(state: &AppState, window: &adw::ApplicationWindow) -> adw::AlertDialog {
    let dialog = dialog(
        &if state.launch_problem_after_opening() {
            tr_format!(
                "{app} closed unexpectedly",
                app = state.launch_problem_client().name()
            )
        } else {
            tr_format!(
                "{app} didn't open",
                app = state.launch_problem_client().name()
            )
        },
        &state.launch_problem(),
    );
    dialog.add_response(LOGS_RESPONSE, tr("Show logs"));
    dialog.set_response_appearance(LOGS_RESPONSE, adw::ResponseAppearance::Suggested);
    dialog.connect_response(
        Some(LOGS_RESPONSE),
        glib::clone!(
            #[strong]
            state,
            #[weak]
            window,
            move |_, _| logs_dialog(&state).present(Some(&window))
        ),
    );
    dialog
}
