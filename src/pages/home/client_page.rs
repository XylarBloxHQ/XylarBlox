#[cfg(target_os = "linux")]
use super::join_box::join_box;
use super::logs_button::logs_button;
use super::play_button::play_button;
use super::playtime_label::playtime_label;
use super::status_label::status_label;
#[cfg(not(target_os = "macos"))]
use crate::components::cancel_button::cancel_button;
use crate::components::icon::app_icon;
use crate::state::{AppState, Client};
use adw::prelude::*;

pub fn client_page(state: &AppState, client: Client) -> gtk::Widget {
    let logo = app_icon(client, 112);
    logo.set_halign(gtk::Align::Center);
    logo.add_css_class("home-logo");

    let title = gtk::Label::builder()
        .label(client.home_title())
        .css_classes(["title-1"])
        .build();

    let subtitle = status_label(state, client);

    let logs_button = logs_button(state);

    let play_button = play_button(state, client);

    let content = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(12)
        .halign(gtk::Align::Center)
        .valign(gtk::Align::Center)
        .vexpand(true)
        .build();
    content.add_css_class("client-surface");
    content.append(&logo);
    content.append(&title);
    content.append(&subtitle);
    if client == Client::Player {
        content.append(&playtime_label(state));
    }
    content.append(&play_button);
    content.append(&logs_button);
    #[cfg(not(target_os = "macos"))]
    content.append(&cancel_button(state));
    #[cfg(target_os = "linux")]
    {
        if client == Client::Player {
            content.append(&join_box(state));
        }
        content.upcast()
    }
    #[cfg(not(target_os = "linux"))]
    content.upcast()
}
