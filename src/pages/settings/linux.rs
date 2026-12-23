use super::advanced::advanced_section;
use super::general::general_section;
use super::integration::integration_section;
use super::mods::mods_section;
use super::roblox_settings::roblox_settings_section;
use super::studio::studio_section;
use super::vr::vr_section;
use crate::state::AppState;
use crate::utils::{is_running_in_flatpak, scrollable};
use adw::prelude::*;

pub fn settings_page(state: &AppState) -> gtk::Widget {
    let stack = adw::ViewStack::new();
    stack.set_vexpand(true);

    stack.add_titled_with_icon(
        &scrollable(&general_section(state)),
        Some("general"),
        "General",
        "preferences-system-symbolic",
    );
    let roblox = stack.add_titled_with_icon(
        &scrollable(&roblox_settings_section(state)),
        Some("roblox"),
        "Roblox",
        "video-display-symbolic",
    );
    stack.add_titled_with_icon(
        &scrollable(&mods_section(state)),
        Some("mods"),
        "Mods",
        "application-x-addon-symbolic",
    );
    stack.add_titled_with_icon(
        &scrollable(&vr_section(state)),
        Some("vr"),
        "VR",
        "input-gaming-symbolic",
    );
    stack.add_titled_with_icon(
        &scrollable(&studio_section(state)),
        Some("studio"),
        "Studio",
        "applications-engineering-symbolic",
    );
    if !is_running_in_flatpak() {
        stack.add_titled_with_icon(
            &scrollable(&integration_section(state)),
            Some("integration"),
            "Integration",
            "view-app-grid-symbolic",
        );
    }
    let advanced_content = scrollable(&advanced_section(state));
    stack.add_titled_with_icon(
        &advanced_content,
        Some("advanced"),
        "Advanced",
        "preferences-other-symbolic",
    );

    let advanced_page = stack.page(&advanced_content);
    state
        .bind_property("advanced-settings-visible", &advanced_page, "visible")
        .sync_create()
        .build();

    state
        .bind_property("advanced-settings-visible", &roblox, "visible")
        .sync_create()
        .build();

    stack.set_hexpand(true);

    crate::shell::settings(&stack)
}
