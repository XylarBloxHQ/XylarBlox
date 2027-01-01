pub mod path_icon;
pub mod person_details;
pub mod remote_picture;
pub mod sign_in_prompt;
pub mod units;

use crate::localization::tr_format;
use crate::state::{AppState, Client};
use adw::prelude::*;
use gtk::{gio, glib};
use path_icon::{Icon, path_icon};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

pub fn icon_button(icon: Icon, size: i32, tooltip: &str, class: &str) -> gtk::Button {
    let button = gtk::Button::builder()
        .child(&path_icon(icon, size))
        .tooltip_text(tooltip)
        .css_classes([class])
        .valign(gtk::Align::Center)
        .build();
    button.update_property(&[gtk::accessible::Property::Label(tooltip)]);
    button
}

pub fn label(text: &str, class: &str) -> gtk::Label {
    gtk::Label::builder()
        .label(text)
        .css_classes([class])
        .xalign(0.0)
        .ellipsize(gtk::pango::EllipsizeMode::End)
        .build()
}

pub fn message(text: &str) -> gtk::Label {
    gtk::Label::builder()
        .label(text)
        .css_classes(["message"])
        .wrap(true)
        .justify(gtk::Justification::Center)
        .halign(gtk::Align::Center)
        .valign(gtk::Align::Center)
        .vexpand(true)
        .build()
}

pub fn clear(container: &gtk::Box) {
    while let Some(child) = container.first_child() {
        container.remove(&child);
    }
}

pub fn say(widget: &impl IsA<gtk::Widget>, text: &str) {
    let toasts = widget
        .ancestor(adw::ToastOverlay::static_type())
        .and_downcast::<adw::ToastOverlay>();
    match toasts {
        Some(toasts) => {
            toasts.add_toast(adw::Toast::builder().title(text).use_markup(false).build())
        }
        None => eprintln!("{text}"),
    }
}

pub fn open_page(widget: &impl IsA<gtk::Widget>, address: &str) {
    let window = widget.root().and_downcast::<gtk::Window>();
    let widget = widget.clone().upcast::<gtk::Widget>();
    gtk::UriLauncher::new(address).launch(window.as_ref(), gio::Cancellable::NONE, move |opened| {
        if let Err(error) = opened {
            say(
                &widget,
                &tr_format!("The page couldn't be opened: {error}", error = error),
            );
        }
    });
}

pub fn while_shown(widget: &impl IsA<gtk::Widget>, period: Duration, action: impl Fn() + 'static) {
    let action = Rc::new(action);
    let timer: Rc<RefCell<Option<glib::SourceId>>> = Rc::default();
    let start = {
        let timer = timer.clone();
        move || {
            if timer.borrow().is_some() {
                return;
            }
            action();
            let action = action.clone();
            timer.replace(Some(glib::timeout_add_local(period, move || {
                action();
                glib::ControlFlow::Continue
            })));
        }
    };
    if widget.is_mapped() {
        start();
    }
    widget.connect_map(move |_| start());
    widget.connect_unmap(move |_| {
        if let Some(timer) = timer.take() {
            timer.remove();
        }
    });
}

pub fn follow_while_alive<W: IsA<gtk::Widget>>(
    widget: &W,
    state: &AppState,
    properties: &[&str],
    handler: impl Fn(&W, &AppState) + 'static,
) {
    handler(widget, state);
    let weak = widget.downgrade();
    let handlers = state.connect_properties_notify(properties, move |state| {
        if let Some(widget) = weak.upgrade() {
            handler(&widget, state);
        }
    });
    let state = state.clone();
    let handlers = RefCell::new(handlers);
    widget.connect_destroy(move |_| {
        for handler in handlers.take() {
            state.disconnect(handler);
        }
    });
}

pub fn can_join(state: &AppState) -> bool {
    state.can_play() && !state.busy() && !state.is_running(Client::Player)
}
