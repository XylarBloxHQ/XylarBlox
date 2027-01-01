use crate::backend::{self, LaunchRequest};
use crate::components::close_roblox_dialog::confirm_closing_roblox;
use crate::components::error_dialog::show_errors_from;
use crate::components::launch_window::{launch_window, present_unless_launch_finishes_soon};
use crate::components::logs_dialog::logs_dialog;
use crate::components::open_link_dialog::ask_before_opening_link;
use crate::components::play_action::PlayAction;
#[cfg(target_os = "linux")]
use crate::components::roblox_splash::show_splash_when_roblox_starts;
use crate::components::switch_roblox_dialog::ask_before_switching;
use crate::components::tray::{TrayIcon, TrayRequest};
use crate::components::update_banner::update_banner;
use crate::components::workspace_slide::workspace_slide;
#[cfg(target_os = "linux")]
use crate::custom_ui::CustomUi;
use crate::localization::tr;
use crate::pages::home::home_page;
use crate::pages::servers::servers_page;
use crate::pages::settings::settings_page;
use crate::state::{AppState, Client, LaunchMode, Runtime};
use crate::utils::show_only_while_roblox_is_selected;
use adw::{Application, ApplicationWindow, ToolbarView, ViewStack, prelude::*};
use gtk::glib;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

const PROPERTIES_THAT_DECIDE_STAYING_OPEN: [&str; 6] = [
    "busy",
    "running",
    "run-in-background",
    "launch-mode",
    "hide-launcher-while-playing",
    "close-window-during-game",
];
const PROPERTIES_THAT_DECIDE_TRAY_ICON: [&str; 3] = ["run-in-background", "launch-mode", "running"];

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
    #[cfg(target_os = "linux")]
    Downloads,
}

impl Page {
    fn name(self) -> &'static str {
        match self {
            Self::Home => "home",
            Self::Servers => "servers",
            Self::Settings => "settings",
            #[cfg(target_os = "linux")]
            Self::Downloads => "downloads",
        }
    }
}

pub struct XylarBlox {
    app: Application,
    state: AppState,
    window: ApplicationWindow,
    launch_window: ApplicationWindow,
    pages: ViewStack,
    #[cfg(target_os = "linux")]
    custom_ui: Rc<CustomUi>,
    tray_icon: RefCell<Option<TrayIcon>>,
    launched_directly: Cell<bool>,
    quits_once_roblox_exits: Cell<bool>,
    starts_once_roblox_exits: RefCell<Option<LaunchRequest>>,
}

impl XylarBlox {
    pub fn start(app: &Application, state: &AppState) -> Rc<Self> {
        let pages = ViewStack::new();
        let window = window(app, state, &pages);
        let xylarblox = Rc::new(Self {
            app: app.clone(),
            state: state.clone(),
            window,
            launch_window: launch_window(app, state),
            pages,
            #[cfg(target_os = "linux")]
            custom_ui: CustomUi::new(app, state),
            tray_icon: RefCell::new(None),
            launched_directly: Cell::new(false),
            quits_once_roblox_exits: Cell::new(false),
            starts_once_roblox_exits: RefCell::default(),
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
        #[cfg(target_os = "linux")]
        show_splash_when_roblox_starts(app, state);
        state.connect_player_running_notify(glib::clone!(
            #[weak]
            xylarblox,
            move |_| xylarblox.adjust_window_to_running_roblox(Client::Player)
        ));
        state.connect_studio_running_notify(glib::clone!(
            #[weak]
            xylarblox,
            move |_| xylarblox.adjust_window_to_running_roblox(Client::Studio)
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

    pub fn activate(self: &Rc<Self>) {
        #[cfg(target_os = "linux")]
        if self.state.roblox_menu_open() && !self.state.is_running(Client::Player) {
        if self.state.running() {
            self.show(Page::Settings);
            return;
        }
        #[cfg(target_os = "linux")]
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
        let asks_anyway = self.has_to_close_roblox_for(&request);
        if self.state.confirm_links() && request.link().is_some() && !asks_anyway {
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

    fn start_launch(self: &Rc<Self>, request: LaunchRequest) {
        if backend::hand_to_running_roblox(&self.state, &request) {
            return;
        }
        if self.has_to_close_roblox_for(&request) {
            self.switch_once_confirmed(request);
            return;
        }
        if self.state.is_running(request.client()) || self.state.busy() {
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

    fn has_to_close_roblox_for(&self, request: &LaunchRequest) -> bool {
        self.state.is_running(request.client())
            && !self.quits_once_roblox_exits.get()
            && request.sign_in_link().is_none()
            && !backend::running_roblox_takes(&self.state, request)
            && request.has_target()
    }

    fn switch_once_confirmed(self: &Rc<Self>, request: LaunchRequest) {
        let window_was_hidden = !self.window.is_visible();
        self.window.present();
        let xylarblox = Rc::downgrade(self);
        ask_before_switching(
            &self.window,
            request.client(),
            &request.destination(),
            move |confirmed| {
                let Some(xylarblox) = xylarblox.upgrade() else {
                    return;
                };
                if confirmed {
                    xylarblox.switch_to(request);
                }
                if window_was_hidden {
                    xylarblox.window.set_visible(false);
                }
            },
        );
    }

    fn switch_to(self: &Rc<Self>, request: LaunchRequest) {
        let client = request.client();
        if self.state.is_running(client) {
            self.starts_once_roblox_exits.replace(Some(request));
            backend::stop(&self.state, client);
        } else {
            self.start_launch(request);
        }
    }

    fn start_what_waited_for_roblox(self: &Rc<Self>) {
        let xylarblox = self.clone();
        glib::idle_add_local_once(move || {
            if let Some(request) = xylarblox.starts_once_roblox_exits.take() {
                xylarblox.start_launch(request);
            }
        });
    }

    fn show(&self, page: Page) {
        self.launched_directly.set(false);
        prepare_window(&self.window, &self.state, &self.pages);
        self.pages.set_visible_child_name(page.name());
        self.window.present();
    }

    fn handle(self: &Rc<Self>, request: TrayRequest) {
        match request {
            TrayRequest::OpenHome => self.show(Page::Home),
            TrayRequest::OpenSettings => self.show(Page::Settings),
            TrayRequest::PerformPlayAction => {
                let action = PlayAction::for_client(&self.state, self.state.selected_client());
                if action.is_available(&self.state) {
                    action.perform(&self.state);
                    self.show_launch_progress_beside_hidden_window();
                }
            }
            TrayRequest::JoinGame(place_id) => {
                self.state.set_selected_client(Client::Player);
                backend::join_game(&self.state, place_id);
                self.show_launch_progress_beside_hidden_window();
            }
            TrayRequest::Quit => self.confirm_quit(),
        }
    }

    fn show_launch_progress_beside_hidden_window(&self) {
        if self.state.busy() && !self.window.is_visible() {
            present_unless_launch_finishes_soon(&self.launch_window, &self.state);
        }
    }

    fn close_window(self: &Rc<Self>) -> glib::Propagation {
        if self.closing_ends_roblox() && !self.should_keep_running_without_window() {
            self.confirm_quit();
            return glib::Propagation::Stop;
        }
        glib::Propagation::Proceed
    }

    fn closing_ends_roblox(&self) -> bool {
        backend::ROBLOX_ENDS_WITH_XYLARBLOX && self.state.running()
    }

    fn confirm_quit(self: &Rc<Self>) {
        if !self.closing_ends_roblox() {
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
        for client in Client::ALL {
            backend::stop(&self.state, client);
        }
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

    fn adjust_window_to_running_roblox(self: &Rc<Self>, client: Client) {
        if self.quits_once_roblox_exits.get() && !self.state.running() {
            self.app.quit();
            return;
        }
        let is_awaited = self
            .starts_once_roblox_exits
            .borrow()
            .as_ref()
            .is_some_and(|request| request.client() == client);
        if !self.state.is_running(client) && is_awaited {
            self.start_what_waited_for_roblox();
            return;
        }
        if self.state.roblox_menu_open() {
            return;
        }
        if self.state.is_running(client) && self.state.hide_launcher_while_playing() {
            self.window.set_visible(false);
        } else if !self.state.running() && self.state.open_after_exit() {
            self.show(Page::Home);
        }
    }

    fn wants_tray_icon(&self) -> bool {
        self.state.run_in_background()
            || self.state.launch_mode() == LaunchMode::LaunchRoblox
            || (cfg!(target_os = "linux") && self.state.running())
    }

    fn should_keep_running_without_window(&self) -> bool {
        let can_be_reopened_from_tray = self.tray_icon.borrow().is_some();
        let launches_without_window =
            self.state.launch_mode() == LaunchMode::LaunchRoblox || self.launched_directly.get();
        let is_launching_right_away =
            launches_without_window && (self.state.busy() || self.state.running());
        let is_hidden_while_playing = keeps_game_alive(&self.state);
        let is_watching_roblox = !backend::ROBLOX_ENDS_WITH_XYLARBLOX && self.state.running();
        let is_closing_roblox_first =
            self.quits_once_roblox_exits.get() || self.starts_once_roblox_exits.borrow().is_some();

        (self.state.run_in_background() && can_be_reopened_from_tray)
            || is_launching_right_away
            || is_hidden_while_playing
            || is_watching_roblox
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

fn add_pages(pages: &ViewStack, state: &AppState, settings: &gtk::Box) {
    pages.add_titled_with_icon(
        &home_page(state),
        Some(Page::Home.name()),
        tr("Home"),
        "xb-house-symbolic",
    );
    let servers = pages.add_titled_with_icon(
        &servers_page(state),
        Some(Page::Servers.name()),
        tr("Servers"),
        "xb-server-symbolic",
    );
    show_only_while_roblox_is_selected(&servers, state);
    pages.add_titled_with_icon(
        settings,
        Some(Page::Settings.name()),
        tr("Settings"),
        "xb-settings-symbolic",
    );

    #[cfg(target_os = "linux")]
    add_downloads_page(pages, state);
}

#[cfg(target_os = "linux")]
fn add_downloads_page(pages: &ViewStack, state: &AppState) {
    let page = pages.add_titled_with_icon(
        &crate::pages::downloads::downloads_page(state),
        Some(Page::Downloads.name()),
        tr("Downloads"),
        "xb-download-symbolic",
    );
    let show_while_useful = glib::clone!(
        #[weak]
        pages,
        #[weak]
        state,
        move || {
            let is_open = pages.visible_child_name().as_deref() == Some(Page::Downloads.name());
            page.set_visible(is_open || !state.transfer_name().is_empty());
        }
    );
    show_while_useful();
    pages.connect_visible_child_notify({
        let show_while_useful = show_while_useful.clone();
        move |_| show_while_useful()
    });
    state.connect_properties_notify(&["transfer-name"], move |_| show_while_useful());
}

fn prepare_window(window: &ApplicationWindow, state: &AppState, pages: &ViewStack) {
    if window.content().is_some() {
        return;
    }
    let settings = settings_page(state);
    add_pages(pages, state, &settings.content);
    let toolbar_view = ToolbarView::new();
    crate::shell::layout(
        &toolbar_view,
        pages,
        &settings,
        &workspace_slide(pages, state),
    );
    toolbar_view.add_top_bar(&update_banner(state));

    #[cfg(target_os = "linux")]
    toolbar_view.add_bottom_bar(&crate::components::download_bar::download_bar(
        state,
        glib::clone!(
            #[weak]
            pages,
            move || pages.set_visible_child_name(Page::Downloads.name())
        ),
    ));

    let backdrop = crate::shell::surface(&toolbar_view, state);
    window.set_content(Some(&backdrop));
}

fn defer_window_content(runtime: Runtime, client: Client) -> bool {
    runtime == Runtime::Android && client == Client::Player
}

fn window(app: &Application, state: &AppState, pages: &ViewStack) -> ApplicationWindow {
    let window = ApplicationWindow::builder()
        .application(app)
        .title(crate::APP_TITLE)
        .default_width(920)
        .default_height(720)
        .hide_on_close(true)
        .build();

    if defer_window_content(state.runtime(), state.selected_client()) {
        window.connect_show(glib::clone!(
            #[weak]
            state,
            #[weak]
            pages,
            move |window| prepare_window(window, &state, &pages)
        ));
    } else {
        prepare_window(&window, state, pages);
    }
    show_errors_from(state, &window);

    window
}

fn keeps_game_alive(state: &AppState) -> bool {
    state.running()
        && (state.hide_launcher_while_playing()
            || (state.close_window_during_game() && state.is_running(Client::Player)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closing_only_the_window_is_optional_and_does_not_change_studio() {
        let state: AppState = glib::Object::new();
        state.set_client_running(Client::Player, true);
        assert!(!keeps_game_alive(&state));
        state.set_close_window_during_game(true);
        assert!(keeps_game_alive(&state));
        state.set_client_running(Client::Studio, true);
        assert!(keeps_game_alive(&state));
        state.set_client_running(Client::Player, false);
        assert!(!keeps_game_alive(&state));
        state.set_hide_launcher_while_playing(true);
        assert!(keeps_game_alive(&state));
        state.set_client_running(Client::Studio, false);
        assert!(!keeps_game_alive(&state));
    }

    #[test]
    fn only_the_android_player_defers_the_launcher_pages() {
        assert!(defer_window_content(Runtime::Android, Client::Player));
        assert!(!defer_window_content(Runtime::Android, Client::Studio));
        for client in Client::ALL {
            assert!(!defer_window_content(Runtime::Rosemary, client));
        }
    }
}
