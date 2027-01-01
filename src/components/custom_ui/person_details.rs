use super::path_icon::{Icon, path_icon};
use super::remote_picture::remote_picture;
use super::{can_join, label, open_page, say};
use crate::backend::roblox_web::people::{self, Change};
use crate::backend::{self, roblox_web};
use crate::localization::{tr, tr_format};
use crate::state::{AppState, Client, Friendship, Person};
use adw::prelude::*;
use gtk::glib;

const PICTURE_SIZE: i32 = 220;

pub fn profile_page(person: &Person) -> String {
    format!("https://www.roblox.com/users/{}/profile", person.id)
}

pub fn show_details(anchor: &impl IsA<gtk::Widget>, state: &AppState, person: &Person) {
    let content = gtk::Box::new(gtk::Orientation::Vertical, 8);
    content.append(&remote_picture(
        &person.avatar_url,
        PICTURE_SIZE,
        PICTURE_SIZE,
        "avatar-large",
    ));
    content.append(&label(&person.display_name, "person-name"));
    content.append(&label(&format!("@{}", person.name), "person-handle"));
    if person.friendship == Friendship::Friend {
        content.append(&label(person.presence.label(), "person-presence"));
    }
    let popover = popover_on(anchor, &content);

    if let Some((place_id, job_id)) = person.presence.server() {
        let join = action(tr("Join"));
        join.set_sensitive(can_join(state));
        if state.is_running(Client::Player) {
            join.set_tooltip_text(Some(tr("Close the game you're in first")));
        }
        let job_id = job_id.to_owned();
        join.connect_clicked(glib::clone!(
            #[strong]
            state,
            #[weak]
            popover,
            move |_| {
                popover.popdown();
                backend::rejoin_server(&state, place_id, &job_id);
            }
        ));
        content.append(&join);
    }
    let profile = action(tr("Open profile"));
    let page = profile_page(person);
    profile.connect_clicked(glib::clone!(
        #[weak]
        popover,
        move |button| {
            open_page(button, &page);
            popover.popdown();
        }
    ));
    content.append(&profile);
    popover.popup();
}

pub fn friendship_button(state: &AppState, person: &Person, icon_size: i32) -> gtk::Button {
    let content = gtk::Box::builder().halign(gtk::Align::Center).build();
    let button = gtk::Button::builder()
        .child(&content)
        .css_classes(["friendship"])
        .valign(gtk::Align::Center)
        .build();
    show_friendship(&button, person.friendship, icon_size);

    let person = person.clone();
    let friendship = std::rc::Rc::new(std::cell::Cell::new(person.friendship));
    button.connect_clicked(glib::clone!(
        #[strong]
        state,
        move |button| match friendship.get() {
            Friendship::Stranger => change(
                button,
                &state,
                person.id,
                Change::SendRequest,
                Friendship::RequestSent,
                &friendship,
                icon_size,
            ),
            Friendship::RequestReceived => change(
                button,
                &state,
                person.id,
                Change::Accept,
                Friendship::Friend,
                &friendship,
                icon_size,
            ),
            Friendship::Friend => {
                let content = gtk::Box::new(gtk::Orientation::Vertical, 8);
                content.append(&label(
                    &tr_format!(
                        "Remove {friend} from your friends?",
                        friend = person.display_name
                    ),
                    "person-name",
                ));
                let remove = action(tr("Remove friend"));
                remove.add_css_class("dangerous");
                content.append(&remove);
                let popover = popover_on(button, &content);
                remove.connect_clicked(glib::clone!(
                    #[strong]
                    state,
                    #[strong]
                    friendship,
                    #[weak]
                    button,
                    #[weak]
                    popover,
                    move |_| {
                        popover.popdown();
                        change(
                            &button,
                            &state,
                            person.id,
                            Change::Unfriend,
                            Friendship::Stranger,
                            &friendship,
                            icon_size,
                        );
                    }
                ));
                popover.popup();
            }
            Friendship::RequestSent => {}
        }
    ));
    button
}

fn change(
    button: &gtk::Button,
    state: &AppState,
    person_id: u64,
    change: Change,
    outcome: Friendship,
    friendship: &std::rc::Rc<std::cell::Cell<Friendship>>,
    icon_size: i32,
) {
    let Some(session) = roblox_web::session(state) else {
        return;
    };
    button.set_sensitive(false);
    let button = button.clone();
    let friendship = friendship.clone();
    let state = state.clone();
    roblox_web::ask(
        move || people::change(&session, person_id, change),
        move |changed| {
            button.set_sensitive(true);
            match changed {
                Ok(()) => {
                    friendship.set(outcome);
                    show_friendship(&button, outcome, icon_size);
                    roblox_web::refresh_people(&state);
                }
                Err(error) => say(&button, &format!("{error:#}")),
            }
        },
    );
}

fn show_friendship(button: &gtk::Button, friendship: Friendship, icon_size: i32) {
    let Some(content) = button.child().and_downcast::<gtk::Box>() else {
        return;
    };
    super::clear(&content);
    let (icon, text) = match friendship {
        Friendship::Friend => (Some(Icon::PersonAdded), tr("Friended")),
        Friendship::RequestSent => (Some(Icon::Pending), tr("Request Sent")),
        Friendship::RequestReceived => (Some(Icon::PersonAdded), tr("Accept")),
        Friendship::Stranger => (None, tr("Send Friend Request")),
    };
    if let Some(icon) = icon {
        content.append(&path_icon(icon, icon_size));
    }
    content.append(&label(text, "friendship-label"));
    button.set_can_target(friendship != Friendship::RequestSent);
    button.set_focusable(friendship != Friendship::RequestSent);
    if friendship == Friendship::Stranger {
        button.add_css_class("stranger");
    } else {
        button.remove_css_class("stranger");
    }
}

pub fn action(text: &str) -> gtk::Button {
    gtk::Button::builder()
        .label(text)
        .css_classes(["primary"])
        .build()
}

fn detach(popover: &gtk::Popover) {
    if popover.parent().is_some() {
        popover.unparent();
    }
}

fn popover_on(anchor: &impl IsA<gtk::Widget>, content: &gtk::Box) -> gtk::Popover {
    let popover = gtk::Popover::builder()
        .child(content)
        .css_classes(["details"])
        .build();
    popover.set_parent(anchor);
    popover.connect_closed(|popover| {
        let popover = popover.clone();
        glib::idle_add_local_once(move || detach(&popover));
    });
    anchor.connect_destroy(glib::clone!(
        #[weak]
        popover,
        move |_| detach(&popover)
    ));
    popover
}
