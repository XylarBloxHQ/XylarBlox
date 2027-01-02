use super::cards::{card, grid};
use super::games::{joins_game, show_sorts};
use super::section::Section;
use super::{Page, column, scrolling};
use crate::backend::roblox_web::{self, experiences};
use crate::components::custom_ui::person_details::show_details;
use crate::components::custom_ui::{clear, follow_while_alive, label};
use crate::localization::{tr, tr_format};
use crate::state::{AppState, PlayedGame};
use adw::prelude::*;
use gtk::glib;
use std::collections::HashMap;

const MOST_RECENT_GAMES: usize = 6;
const MOST_ONLINE_FRIENDS: usize = 12;
const SHOWN_SORTS: usize = 2;

pub fn home(state: &AppState) -> gtk::Widget {
    let content = column();
    content.append(&recent_games(state));
    content.append(&friends_online(state));

    let popular = Section::new();
    let state = state.clone();
    popular.fill(experiences::popular, move |content, sorts| {
        show_sorts(content, &state, &sorts[..sorts.len().min(SHOWN_SORTS)]);
    });
    content.append(&popular.content);
    scrolling(&content).upcast()
}

fn recent_games(state: &AppState) -> gtk::Box {
    let section = column();
    follow_while_alive(&section, state, &["server-history"], |section, state| {
        clear(section);
        let history = state.server_history();
        let recent: Vec<&PlayedGame> = history.pinned_first().take(MOST_RECENT_GAMES).collect();
        if recent.is_empty() {
            return;
        }
        section.append(&label(tr("Continue"), "section-title"));
        let mut cards = HashMap::new();
        let mut buttons = Vec::new();
        for game in &recent {
            let card = card(state, "", &game.title(), None);
            joins_game(&card.button, state, game.place_id);
            cards.insert(game.place_id, card.picture.downgrade());
            buttons.push(card);
        }
        let place_ids: Vec<u64> = recent.iter().map(|game| game.place_id).collect();
        section.append(&grid(buttons));
        roblox_web::ask(
            move || experiences::icons_of_places(&place_ids),
            move |icons| {
                for (place_id, url) in icons.unwrap_or_default() {
                    if let Some(picture) = cards.get(&place_id).and_then(glib::WeakRef::upgrade) {
                        picture.show(&url);
                    }
                }
            },
        );
    });
    section
}

fn friends_online(state: &AppState) -> gtk::Box {
    let section = column();
    follow_while_alive(&section, state, &["roblox-people"], |section, state| {
        clear(section);
        let people = state.roblox_people();
        let online: Vec<_> = people
            .friends
            .iter()
            .filter(|friend| friend.presence.is_online())
            .collect();
        if online.is_empty() {
            return;
        }
        let title = gtk::Button::builder()
            .label(tr_format!("Friends online ({count})", count = online.len()))
            .css_classes(["section-link"])
            .halign(gtk::Align::Start)
            .build();
        title.connect_clicked(glib::clone!(
            #[strong]
            state,
            move |_| Page::Friends.show(&state)
        ));
        section.append(&title);
        section.append(&grid(online.into_iter().take(MOST_ONLINE_FRIENDS).map(
            |friend| {
                let card = card(
                    state,
                    &friend.avatar_url,
                    &friend.display_name,
                    Some(friend.presence.label()),
                );
                let friend = friend.clone();
                card.button.connect_clicked(glib::clone!(
                    #[strong]
                    state,
                    move |button| show_details(button, &state, &friend)
                ));
                card
            },
        )));
    });
    section
}
