use crate::state::AppState;
use crate::xylarblox::XylarBlox;
use crate::{backend, command_line, utils};
use adw::{Application, prelude::*};
use gtk::{gio, glib};
use std::cell::OnceCell;
use std::rc::Rc;

use crate::APP_ID;

pub fn run() -> glib::ExitCode {
    backend::migrate_legacy_directories();
    if let Some(exit_code) = command_line::run_report_if_requested() {
        return exit_code;
    }

    let app = Application::builder()
        .application_id(APP_ID)
        .flags(gio::ApplicationFlags::HANDLES_COMMAND_LINE)
        .build();
    command_line::add_options(&app);
    let xylarblox: Rc<OnceCell<Rc<XylarBlox>>> = Rc::default();

    app.connect_startup(glib::clone!(
        #[strong]
        xylarblox,
        move |app| {
            let state = AppState::load();
            backend::initialize(&state);
            utils::register_bundled_fonts();
            let provider = crate::theme::install();
            state.follow_properties(&["theme"], move |state| {
                crate::theme::apply(&provider, state.theme())
            });
            app.connect_shutdown(glib::clone!(
                #[strong]
                state,
                move |_| state.save_pending_changes()
            ));
            xylarblox.get_or_init(|| XylarBlox::start(app, &state));
            crate::smoke::schedule_if_requested(app, &state);
        }
    ));

    app.connect_command_line(glib::clone!(
        #[strong]
        xylarblox,
        move |_, command_line| {
            if let Some(xylarblox) = xylarblox.get() {
                match command_line::launch_requested_by(command_line) {
                    Some(request) => xylarblox.launch_directly(request),
                    None => xylarblox.activate(),
                }
            }
            glib::ExitCode::SUCCESS
        }
    ));

    app.connect_activate(move |_| {
        if let Some(xylarblox) = xylarblox.get() {
            xylarblox.activate();
        }
    });

    app.run()
}
