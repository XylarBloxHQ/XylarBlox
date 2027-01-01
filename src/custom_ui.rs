use crate::backend;
use crate::pages::roblox_menu::{UNITS, roblox_menu};
use crate::state::{AppState, Client};
use adw::prelude::*;
use gtk::{gdk, glib};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

const SIZE: (i32, i32) = (1360, 820);
const SMALLEST_SIZE: (i32, i32) = (760, 480);
const PROPERTIES_THAT_DECIDE_VISIBILITY: [&str; 4] =
    ["custom-ui", "roblox-menu-open", "running", "player-running"];

pub struct CustomUi {
    app: adw::Application,
    state: AppState,
    styles: gtk::CssProvider,
    fonts_are_registered: Cell<bool>,
    window: RefCell<Option<adw::Window>>,
}

impl CustomUi {
    pub fn new(app: &adw::Application, state: &AppState) -> Rc<Self> {
        let custom_ui = Rc::new(Self {
            app: app.clone(),
            state: state.clone(),
            styles: gtk::CssProvider::new(),
            fonts_are_registered: Cell::new(false),
            window: RefCell::default(),
        });
        state.connect_properties_notify(
            &PROPERTIES_THAT_DECIDE_VISIBILITY,
            glib::clone!(
                #[weak]
                custom_ui,
                move |_| custom_ui.update()
            ),
        );
        custom_ui
    }

    pub fn present(&self) {
        if let Some(window) = self.window.borrow().as_ref() {
            window.present();
        }
    }

    fn update(&self) {
        if !self.state.custom_ui() && self.state.roblox_menu_open() {
            self.state.set_roblox_menu_open(false);
            return;
        }
        let is_wanted = self.state.roblox_menu_open() && !self.state.is_running(Client::Player);
        let is_open = self.window.borrow().is_some();
        if is_wanted && !is_open {
            self.open();
        } else if !is_wanted && let Some(window) = self.window.take() {
            window.destroy();
        }
    }

    fn open(&self) {
        self.use_styles();
        let toasts = adw::ToastOverlay::new();
        toasts.set_child(Some(&roblox_menu(&self.state)));
        let window = adw::Window::builder()
            .application(&self.app)
            .title("Roblox")
            .content(&toasts)
            .default_width(SIZE.0)
            .default_height(SIZE.1)
            .width_request(SMALLEST_SIZE.0)
            .height_request(SMALLEST_SIZE.1)
            .css_classes(["custom-ui", "roblox-menu-window"])
            .build();
        window.connect_close_request(glib::clone!(
            #[strong(rename_to = state)]
            self.state,
            move |_| {
                state.set_roblox_menu_open(false);
                glib::Propagation::Stop
            }
        ));
        self.window.replace(Some(window.clone()));
        window.present();
    }

    fn use_styles(&self) {
        if self.fonts_are_registered.replace(true) {
            return;
        }
        let mut css = include_str!("styles/custom_ui.css").to_owned();
        css.push_str(&UNITS.css(include_str!("styles/roblox_menu.css")));
        self.styles.load_from_string(&css);
        if let Some(display) = gdk::Display::default() {
            gtk::style_context_add_provider_for_display(
                &display,
                &self.styles,
                gtk::STYLE_PROVIDER_PRIORITY_USER + 1,
            );
        }
        let font_map = pangocairo::FontMap::default();
        for font in backend::roblox_font_files() {
            if let Err(error) = pango::prelude::FontMapExt::add_font_file(&font_map, &font) {
                eprintln!("Couldn't use Roblox's font {}: {error}", font.display());
            }
        }
    }
}
