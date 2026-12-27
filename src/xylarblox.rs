use crate::backend::{self, LaunchRequest};
use crate::components::close_roblox_dialog::confirm_closing_roblox;
use crate::components::error_dialog::show_errors_from;
use crate::components::header::bar;
use crate::components::launch_window::{launch_window, present_unless_launch_finishes_soon};
use crate::components::logs_dialog::logs_dialog;
use crate::components::open_link_dialog::ask_before_opening_link;
use crate::components::play_action::PlayAction;
use crate::components::tray::{TrayIcon, TrayRequest};
use crate::components::update_banner::update_banner;
use crate::custom_ui::CustomUi;
use crate::pages::home::home_page;
use crate::pages::servers::servers_page;
use crate::pages::settings::settings_page;
use crate::state::{AppState, Client, LaunchMode};
use crate::utils::show_only_while_roblox_is_selected;
use adw::{Application, ApplicationWindow, ToolbarView, ViewStack, prelude::*};
use gtk::glib;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

const PROPERTIES_THAT_DECIDE_STAYING_OPEN: [&str; 5] = [
    "busy",
    "running",
    "run-in-background",
    "launch-mode",
    "hide-launcher-while-playing",
];
const PROPERTIES_THAT_DECIDE_TRAY_ICON: [&str; 2] = ["run-in-background", "launch-mode"];

const SHORTCUTS: [(&str, &str); 6] = [
    ("app.show-home", "<Control>1"),
    ("app.show-servers", "<Control>2"),
    ("app.show-settings", "<Control>comma"),
    ("app.show-logs", "<Control>l"),
    ("app.quit", "<Control>q"),
    ("window.close", "<Control>w"),
];

#[derive(Clone, Copy)]
enum Page {
    Home,
    Servers,
    Settings,
}

impl Page {
    fn name(self) -> &'static str {
        match self {
            Self::Home => "home",
            Self::Servers => "servers",
            Self::Settings => "settings",
        }
    }
}

pub struct XylarBlox {
    app: Application,
    state: AppState,
    window: ApplicationWindow,
    launch_window: ApplicationWindow,
    pages: ViewStack,
    custom_ui: Rc<CustomUi>,
    tray_icon: RefCell<Option<TrayIcon>>,
    launched_directly: Cell<bool>,
    quits_once_roblox_exits: Cell<bool>,
}

impl XylarBlox {
    pub fn start(app: &Application, state: &AppState) -> Rc<Self> {
        let pages = pages(state);
        let window = window(app, state, &pages);
        let xylarblox = Rc::new(Self {
            app: app.clone(),
            state: state.clone(),
            window,
            launch_window: launch_window(app, state),
            pages,
            custom_ui: CustomUi::new(app, state),
            tray_icon: RefCell::new(None),
            launched_directly: Cell::new(false),
            quits_once_roblox_exits: Cell::new(false),
        });

        xylarblox.add_action("show-home", |xylarblox| xylarblox.show(Page::Home));
        xylarblox.add_action("show-servers", |xylarblox| {
            if xylarblox.state.selected_client() == Client::Player {
                xylarblox.show(Page::Servers);
            }
        });
        xylarblox.add_action("show-settings", |xylarblox| xylarblox.show(Page::Settings));
        xylarblox.add_action("show-logs", |xylarblox| xylarblox.show_logs());
        xylarblox.add_action("quit", Self::confirm_quit);
        for (action, shortcut) in SHORTCUTS {
            app.set_accels_for_action(action, &[shortcut]);
        }

        xylarblox.window.connect_visible_notify(glib::clone!(
            #[weak]
            xylarblox,
            move |_| xylarblox.quit_if_nothing_keeps_it_open()
        ));
        xylarblox.window.connect_close_request(glib::clone!(
            #[weak]
            xylarblox,
            #[upgrade_or]
            glib::Propagation::Proceed,
            move |_| xylarblox.close_window()
        ));
        state.connect_roblox_menu_open_notify(glib::clone!(
            #[weak]
            xylarblox,
            move |_| xylarblox.make_room_for_roblox_menu()
        ));
        state.connect_busy_notify(glib::clone!(
            #[weak]
            xylarblox,
            move |state| {
                if state.busy() && state.roblox_menu_open() {
                    present_unless_launch_finishes_soon(&xylarblox.launch_window, state);
                }
            }
        ));
        state.connect_running_notify(glib::clone!(
            #[weak]
            xylarblox,
            move |_| xylarblox.adjust_window_to_running_roblox()
        ));
        state.connect_properties_notify(
            &PROPERTIES_THAT_DECIDE_STAYING_OPEN,
            glib::clone!(
                #[weak]
                xylarblox,
                move |_| xylarblox.quit_if_nothing_keeps_it_open()
            ),
        );
        state.follow_properties(
            &PROPERTIES_THAT_DECIDE_TRAY_ICON,
            glib::clone!(
                #[weak]
                xylarblox,
                move |_| xylarblox.show_tray_icon_when_wanted()
            ),
        );

        xylarblox
    }

    fn add_action(self: &Rc<Self>, name: &str, perform: impl Fn(&Rc<Self>) + 'static) {
        let action = gtk::gio::SimpleAction::new(name, None);
        action.connect_activate(glib::clone!(
            #[weak(rename_to = xylarblox)]
            self,
            move |_, _| perform(&xylarblox)
        ));
        self.app.add_action(&action);
    }

    fn show_logs(&self) {
        if self.window.visible_dialog().is_none() {
            self.window.present();
            logs_dialog(&self.state).present(Some(&self.window));
        }
    }

    pub fn activate(&self) {
        if self.state.roblox_menu_open() && !self.state.running() {
            self.custom_ui.present();
            return;
        }
        if self.state.launch_mode() == LaunchMode::LaunchRoblox {
            self.start_launch(LaunchRequest::Roblox { link: None });
        } else {
            self.show(Page::Home);
        }
    }

    pub fn launch_directly(self: &Rc<Self>, request: LaunchRequest) {
        if self.state.confirm_links() && request.link().is_some() {
            self.start_launch_once_confirmed(request);
        } else {
            self.start_launch(request);
        }
    }

    fn start_launch_once_confirmed(self: &Rc<Self>, request: LaunchRequest) {
        let window_was_hidden = !self.window.is_visible();
        self.window.present();
        let xylarblox = Rc::downgrade(self);
        ask_before_opening_link(&self.window, &request.destination(), move |confirmed| {
            let Some(xylarblox) = xylarblox.upgrade() else {
                return;
            };
            if confirmed {
                xylarblox.start_launch(request);
            }
            if window_was_hidden && (!confirmed || xylarblox.state.busy()) {
                xylarblox.window.set_visible(false);
            }
        });
    }

    fn start_launch(&self, request: LaunchRequest) {
        if backend::finish_sign_in(&self.state, &request) {
            return;
        }
        if self.state.running() || self.state.busy() {
            self.show(Page::Home);
            return;
        }

        self.launched_directly.set(true);
        self.state.set_selected_client(request.client());
        backend::launch(&self.state, request);
        if self.state.busy() {
            present_unless_launch_finishes_soon(&self.launch_window, &self.state);
        }
    }

    fn show(&self, page: Page) {
        self.launched_directly.set(false);
        self.pages.set_visible_child_name(page.name());
        self.window.present();
    }

    fn handle(self: &Rc<Self>, request: TrayRequest) {
        match request {
            TrayRequest::OpenHome => self.show(Page::Home),
            TrayRequest::OpenSettings => self.show(Page::Settings),
            TrayRequest::PerformPlayAction => {
                let action = PlayAction::for_client(&self.state, self.state.current_client());
                if action.is_available(&self.state) {
                    action.perform(&self.state);
                }
            }
            TrayRequest::JoinGame(place_id) => {
                self.state.set_selected_client(Client::Player);
                backend::join_game(&self.state, place_id);
            }
            TrayRequest::Quit => self.confirm_quit(),
        }
    }

    fn close_window(self: &Rc<Self>) -> glib::Propagation {
        if self.state.running() && !self.should_keep_running_without_window() {
            self.confirm_quit();
            return glib::Propagation::Stop;
        }
        glib::Propagation::Proceed
    }

    fn confirm_quit(self: &Rc<Self>) {
        if !self.state.running() {
            self.app.quit();
            return;
        }
        self.window.present();
        let xylarblox = Rc::downgrade(self);
        confirm_closing_roblox(&self.window, move || {
            if let Some(xylarblox) = xylarblox.upgrade() {
                xylarblox.quit();
            }
        });
    }

    fn quit(&self) {
        if !self.state.running() {
            self.app.quit();
            return;
        }
        self.quits_once_roblox_exits.set(true);
        self.window.set_visible(false);
        backend::stop(&self.state);
    }

    fn make_room_for_roblox_menu(&self) {
        if self.state.roblox_menu_open() {
            self.window.set_visible(false);
        } else if self.launched_directly.get() || self.state.running() {
            self.quit_if_nothing_keeps_it_open();
        } else {
            self.show(Page::Home);
        }
    }

    fn adjust_window_to_running_roblox(&self) {
        if self.quits_once_roblox_exits.get() && !self.state.running() {
            self.app.quit();
            return;
        }
        if self.state.roblox_menu_open() {
            return;
        }
        if self.state.running() && self.state.hide_launcher_while_playing() {
            self.window.set_visible(false);
        } else if !self.state.running() && self.state.open_after_exit() {
            self.show(Page::Home);
        }
    }

    fn wants_tray_icon(&self) -> bool {
        self.state.run_in_background() || self.state.launch_mode() == LaunchMode::LaunchRoblox
    }

    fn should_keep_running_without_window(&self) -> bool {
        let can_be_reopened_from_tray = self.tray_icon.borrow().is_some();
        let launches_without_window =
            self.state.launch_mode() == LaunchMode::LaunchRoblox || self.launched_directly.get();
        let is_launching_right_away =
            launches_without_window && (self.state.busy() || self.state.running());
        let is_hidden_while_playing =
            self.state.hide_launcher_while_playing() && self.state.running();
        let is_closing_roblox_first = self.quits_once_roblox_exits.get();

        (self.state.run_in_background() && can_be_reopened_from_tray)
            || is_launching_right_away
            || is_hidden_while_playing
            || is_closing_roblox_first
            || self.state.roblox_menu_open()
    }

    fn quit_if_nothing_keeps_it_open(&self) {
        if !self.window.is_visible() && !self.should_keep_running_without_window() {
            self.app.quit();
        }
    }

    fn show_tray_icon_when_wanted(self: &Rc<Self>) {
        let wants_tray_icon = self.wants_tray_icon();
        let has_tray_icon = self.tray_icon.borrow().is_some();

        if wants_tray_icon && !has_tray_icon {
            let xylarblox = Rc::downgrade(self);
            let tray_icon = TrayIcon::show(&self.state, move |request| {
                if let Some(xylarblox) = xylarblox.upgrade() {
                    xylarblox.handle(request);
                }
            });
            match tray_icon {
                Ok(tray_icon) => *self.tray_icon.borrow_mut() = Some(tray_icon),
                Err(error) => eprintln!("Failed to show the tray icon: {error}"),
            }
        } else if !wants_tray_icon && has_tray_icon {
            self.tray_icon.borrow_mut().take();
        }
    }
}

fn pages(state: &AppState) -> ViewStack {
    let pages = ViewStack::new();

    pages.add_titled_with_icon(
        &home_page(state),
        Some(Page::Home.name()),
        "Home",
        "go-home-symbolic",
    );
    let servers = pages.add_titled_with_icon(
        &servers_page(state),
        Some(Page::Servers.name()),
        "Servers",
        "network-server-symbolic",
    );
    show_only_while_roblox_is_selected(&servers, state);
    pages.add_titled_with_icon(
        &settings_page(state),
        Some(Page::Settings.name()),
        "Settings",
        "emblem-system-symbolic",
    );

    pages.connect_visible_child_notify(|pages| {
        if let Some(page) = pages.visible_child() {
            fade_in_page(&page);
        }
    });
    if let Some(page) = pages.visible_child() {
        fade_in_page(&page);
    }

    pages
}

fn fade_in_page(page: &gtk::Widget) {
    crate::shell::animate_page(page);
}

fn window(app: &Application, state: &AppState, pages: &ViewStack) -> ApplicationWindow {
    let toolbar_view = ToolbarView::new();
    toolbar_view.add_top_bar(&bar(pages, state));
    toolbar_view.add_top_bar(&update_banner(state));
    toolbar_view.set_content(Some(pages));

    let backdrop = crate::shell::surface(&toolbar_view, state);

    let window = ApplicationWindow::builder()
        .application(app)
        .title("XylarBlox")
        .default_width(800)
        .default_height(600)
        .hide_on_close(true)
        .content(&backdrop)
        .build();

    state.connect_error_message_notify(glib::clone!(
        #[weak]
        window,
        move |_| window.present()
    ));
    show_errors_from(state, &window);

    window
}
