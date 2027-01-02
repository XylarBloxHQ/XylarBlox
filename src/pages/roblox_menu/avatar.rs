use super::cards::{Card, card, grid};
use super::section::Section;
use super::{UNITS, column, scrolling, tab_strip};
use crate::backend::roblox_web::avatar::{self, Category, Item};
use crate::backend::roblox_web::{self, Session};
use crate::components::custom_ui::remote_picture::{RemotePicture, remote_picture};
use crate::components::custom_ui::sign_in_prompt::sign_in_prompt;
use crate::components::custom_ui::{follow_while_alive, message, open_page, say};
use crate::localization::tr;
use crate::state::AppState;
use adw::prelude::*;
use gtk::glib;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

const ROBLOX_EDITOR: &str = "https://www.roblox.com/my/avatar";
const WORN: &str = "worn";
const TIME_TO_RENDER: Duration = Duration::from_millis(1800);
const ONE_AT_A_TIME: [u64; 10] = [2, 11, 12, 17, 18, 27, 28, 29, 30, 31];
const HEADS: [u64; 2] = [17, 79];

#[derive(Clone, glib::Downgrade)]
pub struct Wardrobe(Rc<Inner>);

struct Inner {
    state: AppState,
    category: Cell<Category>,
    wearing: RefCell<Vec<Item>>,
    section: Section,
    preview: RemotePicture,
}

pub fn avatar(state: &AppState) -> gtk::Widget {
    let page = gtk::Stack::new();
    follow_while_alive(&page, state, &["roblox-people"], |page, state| {
        let is_loaded = state.roblox_people().is_loaded();
        let name = if is_loaded { "wardrobe" } else { "sign-in" };
        if page.visible_child_name().as_deref() == Some(name) {
            return;
        }
        if let Some(earlier) = page.visible_child() {
            page.remove(&earlier);
        }
        if is_loaded {
            page.add_named(&wardrobe(state), Some(name));
        } else {
            page.add_named(&sign_in_prompt(state), Some(name));
        }
    });
    page.upcast()
}

fn wardrobe(state: &AppState) -> gtk::Box {
    let preview = remote_picture("", UNITS.px(135.0), UNITS.px(180.0), "preview-picture");
    preview.show_everything();
    preview.set_valign(gtk::Align::Fill);
    preview.set_vexpand(true);
    let editor = gtk::Button::builder()
        .label(tr("Open Roblox's own editor"))
        .css_classes(["editor"])
        .build();
    editor.connect_clicked(|button| open_page(button, ROBLOX_EDITOR));
    let preview_panel = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .css_classes(["preview"])
        .build();
    preview_panel.append(&preview);
    preview_panel.append(&editor);

    let wardrobe = Wardrobe(Rc::new(Inner {
        state: state.clone(),
        category: Cell::new(Category::Wearing),
        wearing: RefCell::default(),
        section: Section::new(),
        preview,
    }));
    wardrobe.refresh_preview();
    wardrobe.show_category();

    let items = column();
    items.add_css_class("wardrobe");
    items.set_hexpand(true);
    items.append(&tab_strip(
        &Category::ALL.map(Category::label),
        glib::clone!(
            #[strong]
            wardrobe,
            move |position| {
                wardrobe.0.category.set(Category::ALL[position]);
                wardrobe.show_category();
            }
        ),
    ));
    items.append(&scrolling(&wardrobe.0.section.content));

    let page = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    page.append(&items);
    page.append(&preview_panel);
    page
}

impl Wardrobe {
    fn session(&self) -> Option<(Session, u64)> {
        Some((
            roblox_web::session(&self.0.state)?,
            self.0.state.roblox_people().me.id,
        ))
    }

    fn show_category(&self) {
        let Some((session, my_id)) = self.session() else {
            return;
        };
        let category = self.0.category.get();
        self.0.section.fill(
            move || {
                Ok((
                    avatar::wearing(my_id)?,
                    avatar::owned(&session, my_id, category)?,
                ))
            },
            glib::clone!(
                #[weak(rename_to = wardrobe)]
                self,
                move |content: &gtk::Box, (wearing, items): (Vec<Item>, Vec<Item>)| {
                    wardrobe.0.wearing.replace(wearing);
                    if items.is_empty() {
                        content.append(&message(tr("You don't have anything here yet.")));
                        return;
                    }
                    content.append(&grid(
                        items.into_iter().map(|item| wardrobe.item_card(item)),
                    ));
                }
            ),
        );
    }

    fn item_card(&self, item: Item) -> Card {
        let card = card(&self.0.state, &item.picture_url, &item.name, None);
        if self.is_wearing(&item) {
            card.button.add_css_class(WORN);
        }
        card.button.connect_clicked(glib::clone!(
            #[weak(rename_to = wardrobe)]
            self,
            move |_| {
                if item.worn_as.is_some() {
                    wardrobe.toggle(&item);
                } else {
                    wardrobe.wear_outfit(item.id);
                }
            }
        ));
        card
    }

    fn is_wearing(&self, item: &Item) -> bool {
        item.worn_as.is_some()
            && self
                .0
                .wearing
                .borrow()
                .iter()
                .any(|worn| worn.id == item.id)
    }

    fn toggle(&self, item: &Item) {
        let wanted = if self.is_wearing(item) {
            without(&self.0.wearing.borrow(), item)
        } else {
            with(&self.0.wearing.borrow(), item)
        };
        let sent = wanted.clone();
        self.change(
            move |session| avatar::wear(session, &sent),
            move |wardrobe| {
                wardrobe.0.wearing.replace(wanted);
            },
        );
    }

    fn wear_outfit(&self, outfit_id: u64) {
        self.change(
            move |session| avatar::wear_outfit(session, outfit_id),
            |_| {},
        );
    }

    fn change(
        &self,
        change: impl FnOnce(&Session) -> anyhow::Result<()> + Send + 'static,
        when_changed: impl FnOnce(&Self) + 'static,
    ) {
        let Some((session, _)) = self.session() else {
            return;
        };
        self.0.section.content.set_sensitive(false);
        roblox_web::ask(
            move || change(&session),
            glib::clone!(
                #[weak(rename_to = wardrobe)]
                self,
                move |changed| {
                    wardrobe.0.section.content.set_sensitive(true);
                    match changed {
                        Ok(()) => {
                            when_changed(&wardrobe);
                            wardrobe.show_category();
                            glib::timeout_add_local_once(
                                TIME_TO_RENDER,
                                glib::clone!(
                                    #[weak]
                                    wardrobe,
                                    move || wardrobe.refresh_preview()
                                ),
                            );
                        }
                        Err(error) => say(&wardrobe.0.section.content, &format!("{error:#}")),
                    }
                }
            ),
        );
    }

    fn refresh_preview(&self) {
        let my_id = self.0.state.roblox_people().me.id;
        let preview = &self.0.preview;
        roblox_web::ask(
            move || avatar::picture_url(my_id),
            glib::clone!(
                #[weak]
                preview,
                move |url: anyhow::Result<String>| match url {
                    Ok(url) => preview.show(&url),
                    Err(error) => eprintln!("Couldn't show your avatar: {error:#}"),
                }
            ),
        );
    }
}

fn type_of(item: &Item) -> Option<u64> {
    item.worn_as.as_ref()?["assetType"]["id"].as_u64()
}

fn without(wearing: &[Item], removed: &Item) -> Vec<Item> {
    wearing
        .iter()
        .filter(|worn| worn.id != removed.id)
        .cloned()
        .collect()
}

fn with(wearing: &[Item], added: &Item) -> Vec<Item> {
    let added_type = type_of(added);
    let takes_the_place_of = |worn: &Item| {
        let worn_type = type_of(worn);
        let both_are_heads = [added_type, worn_type]
            .iter()
            .all(|kind| kind.is_some_and(|kind| HEADS.contains(&kind)));
        both_are_heads
            || (added_type == worn_type
                && added_type.is_some_and(|kind| ONE_AT_A_TIME.contains(&kind)))
    };
    wearing
        .iter()
        .filter(|worn| !takes_the_place_of(worn))
        .cloned()
        .chain([added.clone()])
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn item(id: u64, kind: u64) -> Item {
        Item {
            id,
            name: String::new(),
            picture_url: String::new(),
            worn_as: Some(json!({ "id": id, "assetType": { "id": kind } })),
        }
    }

    fn ids(items: &[Item]) -> Vec<u64> {
        items.iter().map(|item| item.id).collect()
    }

    #[test]
    #[ignore = "requires a graphical display"]
    fn closing_the_wardrobe_releases_its_cards_and_preview() {
        adw::init().unwrap();
        let wardrobe = Wardrobe(Rc::new(Inner {
            state: glib::Object::new(),
            category: Cell::new(Category::Wearing),
            wearing: RefCell::default(),
            section: Section::new(),
            preview: remote_picture("", 32, 32, "preview-picture"),
        }));
        let card = wardrobe.item_card(item(1, 11));
        let picture = card.picture.downgrade();
        let preview = wardrobe.0.preview.downgrade();
        wardrobe.0.section.content.append(&grid([card]));
        assert!(picture.upgrade().is_some());
        drop(wardrobe);
        assert!(picture.upgrade().is_none());
        assert!(preview.upgrade().is_none());
    }

    #[test]
    fn a_new_shirt_replaces_the_old_one_but_hats_add_up() {
        let wearing = [item(1, 11), item(2, 8), item(3, 17)];
        assert_eq!(ids(&with(&wearing, &item(9, 11))), [2, 3, 9]);
        assert_eq!(ids(&with(&wearing, &item(9, 8))), [1, 2, 3, 9]);
        assert_eq!(ids(&with(&wearing, &item(9, 79))), [1, 2, 9]);
        assert_eq!(ids(&without(&wearing, &item(2, 8))), [1, 3]);
    }
}
