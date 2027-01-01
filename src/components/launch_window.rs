use super::cancel_button::cancel_button;
use super::icon::{app_icon, show_client};
use super::roblox_status::{PROPERTIES_THAT_DECIDE_STATUS, status_text};
use crate::localization::tr_format;
use crate::state::{AppState, Client};
use adw::prelude::*;
use gtk::glib;
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

const PULSE_EVERY: Duration = Duration::from_millis(100);
const LET_QUICK_LAUNCHES_START_FIRST: Duration = Duration::from_millis(150);

const PROPERTIES_THAT_DECIDE_LAUNCH_FINISHED: [&str; 4] = [
    "busy",
    "running",
    "player-graphics-started",
    "studio-graphics-started",
];

fn launch_finished(state: &AppState) -> bool {
    let roblox_is_open_or_gone = state.opening_client().is_none();
    !state.busy() && (roblox_is_open_or_gone || splash_took_over(state))
}

fn splash_took_over(state: &AppState) -> bool {
    cfg!(target_os = "linux") && state.opening_client() == Some(Client::Player)
}

fn launching_client(state: &AppState) -> Client {
    state
        .opening_client()
        .filter(|_| !state.busy())
        .unwrap_or_else(|| state.selected_client())
}

fn has_measurable_progress(state: &AppState) -> bool {
    state.task_progress() > 0.0
}

fn starting_text(state: &AppState) -> String {
    tr_format!("Starting {app}", app = launching_client(state).name())
}

#[derive(Clone)]
struct LaunchProgress {
    title: gtk::Label,
    status: gtk::Label,
    progress_bar: gtk::ProgressBar,
    pulsing: Rc<RefCell<Option<glib::SourceId>>>,
}

impl LaunchProgress {
    fn show(&self, state: &AppState) {
        self.title.set_label(&starting_text(state));
        self.status
            .set_label(&status_text(state, launching_client(state)));
        if has_measurable_progress(state) {
            self.progress_bar.set_fraction(state.task_progress());
        }
    }

    fn start_pulsing(&self, state: &AppState) {
        let progress_bar = self.progress_bar.downgrade();
        let state = state.downgrade();
        let pulsing = glib::timeout_add_local(PULSE_EVERY, move || {
            let (Some(progress_bar), Some(state)) = (progress_bar.upgrade(), state.upgrade())
            else {
                return glib::ControlFlow::Break;
            };
            if !has_measurable_progress(&state) {
                progress_bar.pulse();
            }
            glib::ControlFlow::Continue
        });
        self.stop_pulsing();
        self.pulsing.replace(Some(pulsing));
    }

    fn stop_pulsing(&self) {
        if let Some(pulsing) = self.pulsing.take() {
            pulsing.remove();
        }
    }
}

pub fn present_unless_launch_finishes_soon(window: &adw::ApplicationWindow, state: &AppState) {
    glib::timeout_add_local_once(
        LET_QUICK_LAUNCHES_START_FIRST,
        glib::clone!(
            #[weak]
            window,
            #[weak]
            state,
            move || {
                if !launch_finished(&state) {
                    window.present();
                }
            }
        ),
    );
}

pub fn launch_window(app: &adw::Application, state: &AppState) -> adw::ApplicationWindow {
    let progress = LaunchProgress {
        title: gtk::Label::builder().css_classes(["title-2"]).build(),
        status: gtk::Label::builder()
            .css_classes(["dimmed"])
            .wrap(true)
            .justify(gtk::Justification::Center)
            .build(),
        progress_bar: gtk::ProgressBar::new(),
        pulsing: Rc::default(),
    };

    progress.progress_bar.connect_map(glib::clone!(
        #[strong]
        progress,
        #[weak]
        state,
        move |_| progress.start_pulsing(&state)
    ));
    progress.progress_bar.connect_unmap(glib::clone!(
        #[strong]
        progress,
        move |_| progress.stop_pulsing()
    ));

    let content = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(12)
        .margin_top(32)
        .margin_start(32)
        .margin_end(32)
        .margin_bottom(32)
        .build();
    let icon = app_icon(launching_client(state), 64);
    state.connect_properties_notify(
        &["running", "selected-client"],
        glib::clone!(
            #[weak]
            icon,
            move |state| show_client(&icon, launching_client(state))
        ),
    );
    content.append(&icon);
    content.append(&progress.title);
    content.append(&progress.status);
    content.append(&progress.progress_bar);
    content.append(&cancel_button(state));

    let toolbar_view = adw::ToolbarView::new();
    toolbar_view.set_content(Some(&content));

    let window = adw::ApplicationWindow::builder()
        .application(app)
        .title(starting_text(state))
        .default_width(360)
        .resizable(false)
        .hide_on_close(true)
        .content(&toolbar_view)
        .build();

    state.follow_properties(
        &PROPERTIES_THAT_DECIDE_STATUS,
        glib::clone!(
            #[strong]
            progress,
            #[weak]
            window,
            move |state| {
                progress.show(state);
                window.set_title(Some(&starting_text(state)));
            }
        ),
    );
    state.connect_properties_notify(
        &PROPERTIES_THAT_DECIDE_LAUNCH_FINISHED,
        glib::clone!(
            #[weak]
            window,
            move |state| {
                if launch_finished(state) {
                    window.set_visible(false);
                }
            }
        ),
    );

    window
}
