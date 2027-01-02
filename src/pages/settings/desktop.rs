use super::advanced::advanced_section;
use super::bound_rows::show_for;
#[cfg(target_os = "linux")]
use super::experimental::experimental_section;
use super::general::general_section;
use super::integration::integration_section;
use super::mods::mods_section;
use super::privacy::privacy_section;
use super::roblox_settings::roblox_settings_section;
use super::studio::studio_section;
#[cfg(target_os = "linux")]
use super::vr::vr_section;
use crate::localization::tr;
use crate::state::{AppState, Runtime};
use crate::utils::{is_running_in_flatpak, scrollable_filled_once_shown};
use adw::prelude::*;
use std::rc::Rc;

struct Sections<'a> {
    state: &'a AppState,
    stack: adw::ViewStack,
    fills: Vec<Rc<dyn Fn()>>,
}

impl Sections<'_> {
    fn add(
        &mut self,
        name: &str,
        title: &str,
        icon_name: &str,
        section: fn(&AppState) -> gtk::Box,
    ) -> adw::ViewStackPage {
        let state = self.state.clone();
        let lazy = scrollable_filled_once_shown(move || section(&state));
        self.fills.push(lazy.fill);
        self.stack
            .add_titled_with_icon(&lazy.page, Some(name), title, icon_name)
    }

    fn add_for_rosemary(
        &mut self,
        name: &str,
        title: &str,
        icon_name: &str,
        section: fn(&AppState) -> gtk::Box,
    ) {
        let page = self.add(name, title, icon_name, section);
        show_for(Runtime::Rosemary, &page, self.state);
    }

    fn add_for_experts(
        &mut self,
        name: &str,
        title: &str,
        icon_name: &str,
        section: fn(&AppState) -> gtk::Box,
    ) {
        let page = self.add(name, title, icon_name, section);
        self.state
            .bind_property("advanced-settings-visible", &page, "visible")
            .sync_create()
            .build();
    }
}

pub fn settings_page(state: &AppState) -> crate::shell::Settings {
    let mut sections = Sections {
        state,
        stack: adw::ViewStack::new(),
        fills: Vec::new(),
    };
    sections.add(
        "general",
        tr("General"),
        "xb-settings-symbolic",
        general_section,
    );
    #[cfg(target_os = "linux")]
    sections.add(
        "accounts",
        tr("Accounts"),
        "system-users-symbolic",
        super::account::accounts_section,
    );
    #[cfg(target_os = "linux")]
    sections.add(
        "maintenance",
        tr("Maintenance"),
        "xb-briefcase-business-symbolic",
        super::maintenance::section,
    );
    sections.add(
        "privacy",
        tr("Privacy"),
        "xb-shield-check-symbolic",
        privacy_section,
    );
    sections.add_for_experts(
        "roblox",
        "Roblox",
        "xb-monitor-symbolic",
        roblox_settings_section,
    );
    #[cfg(target_os = "linux")]
    sections.add_for_rosemary("mods", tr("Mods"), "xb-puzzle-symbolic", mods_section);
    #[cfg(not(target_os = "linux"))]
    sections.add_for_rosemary("mods", tr("Mods"), "xb-puzzle-symbolic", mods_section);
    #[cfg(target_os = "linux")]
    sections.add_for_rosemary("vr", "VR", "xb-gamepad-2-symbolic", vr_section);
    #[cfg(target_os = "linux")]
    sections.add_for_rosemary("studio", "Studio", "xb-wrench-symbolic", studio_section);
    #[cfg(not(target_os = "linux"))]
    sections.add("studio", "Studio", "xb-wrench-symbolic", studio_section);
    if !is_running_in_flatpak() {
        sections.add(
            "integration",
            tr("Integration"),
            "xb-layout-grid-symbolic",
            integration_section,
        );
    }
    #[cfg(target_os = "linux")]
    sections.add_for_rosemary(
        "experimental",
        tr("Experimental Features"),
        "xb-flask-conical-symbolic",
        experimental_section,
    );
    sections.add_for_experts(
        "advanced",
        tr("Advanced"),
        "xb-sliders-vertical-symbolic",
        advanced_section,
    );

    let Sections { stack, fills, .. } = sections;
    crate::shell::settings(&stack, move || fills.iter().for_each(|fill| fill()))
}
