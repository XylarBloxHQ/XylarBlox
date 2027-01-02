mod client_page;
#[cfg(target_os = "linux")]
mod join_box;
mod logs_button;
#[cfg_attr(target_os = "macos", path = "macos_play_button.rs")]
mod play_button;
mod playtime_label;
mod status_label;

use crate::state::{AppState, Client};
use adw::prelude::*;
use client_page::client_page;
use gtk::glib;

pub fn home_page(state: &AppState) -> gtk::Widget {
    #[cfg(target_os = "linux")]
    state.set_selected_client(Client::Player);
    let clients = adw::ViewStack::builder().vexpand(true).build();
    for client in Client::ALL {
        if cfg!(target_os = "linux") && client == Client::Studio {
            continue;
        }
        clients.add_titled(
            &client_page(state, client),
            Some(client.page_name()),
            client.short_name(),
        );
    }
    clients.set_visible_child_name(state.selected_client().page_name());
    clients.connect_visible_child_name_notify(glib::clone!(
        #[weak]
        state,
        move |clients| {
            let shown_client = clients
                .visible_child_name()
                .and_then(|name| Client::with_page_name(&name));
            if let Some(client) = shown_client {
                state.set_selected_client(client);
            }
        }
    ));

    #[cfg(not(target_os = "linux"))]
    let switcher = adw::InlineViewSwitcher::builder()
        .stack(&clients)
        .halign(gtk::Align::Center)
        .build();

    let content = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .css_classes(["launcher-home"])
        .build();
    #[cfg(not(target_os = "linux"))]
    {
        let lens = crate::components::glass_lens::wrap(&switcher, state, 10.0);
        lens.set_margin_top(16);
        lens.set_halign(gtk::Align::Center);
        content.append(&lens);
    }
    content.append(&clients);

    content.upcast()
}
