use crate::state::{AppState, Theme};
use adw::prelude::*;
use gtk::glib;

pub fn settings_page(state: &AppState) -> gtk::Widget {
    let stack = adw::ViewStack::builder()
        .hexpand(true)
        .vexpand(true)
        .build();
    let general = gtk::Box::new(gtk::Orientation::Vertical, 12);
    let group = adw::PreferencesGroup::builder().title("XylarBlox").build();
    group.add(&super::bound_rows::choice_row::<Theme>(
        state,
        "theme",
        "App theme",
    ));
    general.append(&group);
    #[cfg(target_os = "windows")]
    general.append(&super::performance::performance_group(state));
    general.append(&display_group());
    stack.add_titled_with_icon(
        &crate::utils::scrollable(&general),
        Some("general"),
        "General",
        "preferences-system-symbolic",
    );
    stack.add_titled_with_icon(
        &crate::utils::scrollable(&super::roblox_settings::roblox_settings_section(state)),
        Some("roblox"),
        "Roblox",
        "video-display-symbolic",
    );
    crate::shell::settings(&stack)
}

fn display_group() -> adw::PreferencesGroup {
    let group = adw::PreferencesGroup::builder().title("Displays").build();
    let content = gtk::ListBox::builder()
        .selection_mode(gtk::SelectionMode::None)
        .css_classes(["boxed-list"])
        .build();
    group.add(&content);
    if let Some(display) = gtk::gdk::Display::default() {
        let monitors = display.monitors();
        refresh_displays(&content, &monitors);
        monitors.connect_items_changed(glib::clone!(
            #[weak]
            content,
            move |monitors, _, _, _| {
                refresh_displays(&content, monitors);
            }
        ));
    }
    group
}

fn refresh_displays(content: &gtk::ListBox, monitors: &gtk::gio::ListModel) {
    while let Some(child) = content.first_child() {
        content.remove(&child);
    }
    for monitor in monitors.iter::<gtk::gdk::Monitor>().flatten() {
        let row = adw::ActionRow::builder()
            .title(monitor.model().as_deref().unwrap_or("Display"))
            .build();
        monitor
            .bind_property("refresh-rate", &row, "subtitle")
            .transform_to(|_, rate: i32| {
                Some(crate::fps::refresh_hz(rate).map_or_else(
                    || "Refresh rate unavailable".to_owned(),
                    |hz| format!("{hz:.2} Hz"),
                ))
            })
            .sync_create()
            .build();
        content.append(&row);
    }
}
