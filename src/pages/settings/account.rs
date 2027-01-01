use crate::backend;
use crate::backend::roblox_web::{self, images, people};
use crate::localization::{tr, tr_format};
use crate::state::{AppState, MAIN_ACCOUNT, Runtime, XYLARBLOX_PREFIX};
use adw::prelude::*;
use gtk::glib;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

const CANCEL_RESPONSE: &str = "cancel";
const REMOVE_RESPONSE: &str = "remove";
const SIGN_OUT_RESPONSE: &str = "sign-out";
const PROPERTIES_THAT_DECIDE_SIGN_OUT: [&str; 7] = [
    "signed-in",
    "signed-in-on-android",
    "android-account",
    "encrypt-session",
    "runtime",
    "running",
    "busy",
];
const PROFILES_PROPERTIES: [&str; 14] = [
    "account",
    "other-accounts",
    "android-account",
    "other-android-accounts",
    "yx-account",
    "other-yx-accounts",
    "running",
    "running-client",
    "busy",
    "prefix",
    "runtime",
    "profile-usernames",
    "next-account",
    "stopping",
];

pub fn accounts_section(state: &AppState) -> gtk::Box {
    let section = gtk::Box::new(gtk::Orientation::Vertical, 12);
    section.append(&sign_in_group(state));
    section.append(&profiles_group(state));
    section
}

fn sign_in_group(state: &AppState) -> adw::PreferencesGroup {
    let sign_in_button = gtk::Button::builder()
        .label(tr("Sign in to Roblox"))
        .valign(gtk::Align::Center)
        .build();
    sign_in_button.connect_clicked(glib::clone!(
        #[strong]
        state,
        move |_| backend::sign_in_to_profile(&state)
    ));
    let sign_out_button = gtk::Button::builder()
        .label(tr("Sign out"))
        .css_classes(["destructive-action"])
        .valign(gtk::Align::Center)
        .build();
    sign_out_button.connect_clicked(glib::clone!(
        #[strong]
        state,
        move |button| confirm_sign_out(button, &state)
    ));

    let row = adw::ActionRow::builder().use_markup(false).build();
    let avatar = adw::Avatar::builder()
        .size(40)
        .show_initials(true)
        .css_classes(["profile-avatar"])
        .build();
    row.add_prefix(&avatar);
    row.add_suffix(&sign_in_button);
    row.add_suffix(&sign_out_button);
    state.follow_properties(
        &PROPERTIES_THAT_DECIDE_SIGN_OUT,
        glib::clone!(
            #[weak]
            row,
            #[weak]
            sign_out_button,
            #[weak]
            sign_in_button,
            move |state| {
                show_account(&row, &sign_out_button, state);
                sign_in_button.set_sensitive(!state.running() && !state.busy());
                sign_out_button.set_visible(state.runtime() != Runtime::Yx);
            }
        ),
    );
    state.follow_properties(
        &[
            "account",
            "android-account",
            "yx-account",
            "runtime",
            "profile-usernames",
        ],
        glib::clone!(
            #[weak]
            row,
            #[weak]
            avatar,
            move |state| show_identity(&row, &avatar, state)
        ),
    );
    row.connect_map(glib::clone!(
        #[strong]
        state,
        move |_| backend::identify_current_account(&state)
    ));
    state.follow_properties(
        &[
            "signed-in",
            "signed-in-on-android",
            "account",
            "android-account",
            "yx-account",
            "runtime",
        ],
        glib::clone!(
            #[weak]
            row,
            move |state| {
                if row.is_mapped() {
                    backend::identify_current_account(state);
                }
            }
        ),
    );

    let group = adw::PreferencesGroup::builder()
        .title(tr("Account"))
        .build();
    group.add(&row);
    group
}

fn profile_label(state: &AppState, profile: &str) -> String {
    let username = backend::account_username(state, profile);
    if profile == MAIN_ACCOUNT {
        return username.map_or_else(
            || tr("Primary profile").to_owned(),
            |name| format!("@{name}"),
        );
    }
    username.map_or_else(|| profile.to_owned(), |name| format!("{profile} · @{name}"))
}

fn show_identity(row: &adw::ActionRow, avatar: &adw::Avatar, state: &AppState) {
    let profile = backend::current_account(state);
    let label = profile_label(state, &profile);
    row.set_title(&label);
    avatar.set_text(Some(label.trim_start_matches('@')));
    avatar.set_custom_image(None::<&gtk::gdk::Paintable>);
    let Some(username) = backend::account_username(state, &profile) else {
        return;
    };
    let query = username.clone();
    let runtime = state.runtime();
    roblox_web::ask(
        move || people::headshot_for_username(&query),
        glib::clone!(
            #[weak]
            avatar,
            #[weak]
            state,
            move |result: anyhow::Result<Option<String>>| {
                let Ok(Some(url)) = result else { return };
                images::show(
                    &url,
                    glib::clone!(
                        #[weak]
                        avatar,
                        #[weak]
                        state,
                        move |texture| {
                            if state.runtime() == runtime
                                && backend::current_account(&state) == profile
                                && backend::account_username(&state, &profile).as_deref()
                                    == Some(username.as_str())
                            {
                                avatar.set_custom_image(Some(texture));
                            }
                        }
                    ),
                );
            }
        ),
    );
}

fn profiles_group(state: &AppState) -> adw::PreferencesGroup {
    let group = adw::PreferencesGroup::builder()
        .title(tr("Roblox profiles"))
        .build();
    let add = new_account_row(state);
    group.add(&account_choice_row(state));
    group.add(&add);
    group.add(&remove_account_row(state));
    group.add(&accounts_beside_row(state));
    state.follow_properties(
        &["runtime", "prefix"],
        glib::clone!(
            #[weak]
            group,
            #[weak]
            add,
            move |state| {
                let available = has_accounts(state);
                group.set_description(Some(if available {
                    tr("Add a profile with a name you recognize, then open Roblox and sign in to that account.")
                } else {
                    tr("Rosemary profiles require the XylarBlox prefix.")
                }));
                add.set_visible(available);
            }
        ),
    );
    group
}

fn accounts_beside_row(state: &AppState) -> adw::ExpanderRow {
    let expander = adw::ExpanderRow::builder()
        .title(tr("Play side by side"))
        .subtitle(tr(
            "Start Roblox, then open your other accounts in windows of their own",
        ))
        .build();
    let shown = Rc::new(RefCell::new(Vec::<adw::ActionRow>::new()));
    state.follow_properties(
        &[
            "account",
            "other-accounts",
            "android-account",
            "other-android-accounts",
            "yx-account",
            "other-yx-accounts",
            "profile-usernames",
            "accounts-playing-beside",
            "running",
            "player-stopping",
            "busy",
            "prefix",
            "runtime",
        ],
        glib::clone!(
            #[weak]
            expander,
            move |state| {
                for row in shown.take() {
                    expander.remove(&row);
                }
                let rows: Vec<adw::ActionRow> = backend::accounts_beside(state)
                    .iter()
                    .map(|account| account_beside_row(state, account))
                    .collect();
                for row in &rows {
                    expander.add_row(row);
                }
                expander.set_visible(!rows.is_empty() && state.running() && has_accounts(state));
                shown.replace(rows);
            }
        ),
    );
    expander
}

fn account_beside_row(state: &AppState, account: &str) -> adw::ActionRow {
    let is_open = state
        .accounts_playing_beside()
        .iter()
        .any(|open| open == account);
    let button = gtk::Button::builder()
        .label(if is_open {
            tr("Close")
        } else {
            tr("Open window")
        })
        .valign(gtk::Align::Center)
        .sensitive(is_open || backend::can_play_beside(state))
        .build();
    let name = account.to_owned();
    button.connect_clicked(glib::clone!(
        #[strong]
        state,
        move |button| {
            button.set_sensitive(false);
            if is_open {
                backend::stop_playing_beside(&name);
            } else {
                backend::play_beside(&state, &name);
            }
        }
    ));
    let row = adw::ActionRow::builder()
        .title(profile_label(state, account))
        .use_markup(false)
        .build();
    row.add_suffix(&button);
    row
}

fn account_choice_row(state: &AppState) -> adw::ComboRow {
    let row = adw::ComboRow::builder()
        .title(tr("Play as"))
        .subtitle(tr("Each account keeps its own sign-in"))
        .build();
    let is_refreshing = Rc::new(Cell::new(false));
    let open = gtk::Button::builder()
        .label(tr("Open window"))
        .valign(gtk::Align::Center)
        .build();
    open.connect_clicked(glib::clone!(
        #[strong]
        state,
        move |_| backend::play_beside(&state, &state.next_account())
    ));
    row.add_suffix(&open);
    row.connect_selected_notify(glib::clone!(
        #[strong]
        state,
        #[strong]
        is_refreshing,
        move |row| {
            if is_refreshing.get() {
                return;
            }
            if let Some(name) = backend::account_names(&state).get(row.selected() as usize) {
                if state.running() {
                    state.set_next_account(name.as_str());
                } else {
                    backend::switch_account(&state, name);
                }
            }
        }
    ));
    let mut properties = PROFILES_PROPERTIES.to_vec();
    properties.push("accounts-playing-beside");
    state.follow_properties(
        &properties,
        glib::clone!(
            #[weak]
            row,
            #[weak]
            open,
            move |state| {
                let names = backend::account_names(state);
                let labels: Vec<_> = names
                    .iter()
                    .map(|name| profile_label(state, name))
                    .collect();
                let labels: Vec<_> = labels.iter().map(String::as_str).collect();
                let active = backend::current_account(state);
                let next = state.next_account();
                let selected = if state.running() && names.contains(&next) {
                    &next
                } else {
                    &active
                };
                let current = names.iter().position(|name| name == selected);
                is_refreshing.set(true);
                row.set_model(Some(&gtk::StringList::new(&labels)));
                row.set_selected(current.map_or(gtk::INVALID_LIST_POSITION, |at| at as u32));
                is_refreshing.set(false);
                row.set_visible(has_accounts(state));
                row.set_sensitive(can_change_accounts(state) || backend::can_play_beside(state));
                row.set_title(tr(if state.running() {
                    "Profile for the next window"
                } else {
                    "Play as"
                }));
                open.set_visible(state.running());
                open.set_sensitive(
                    backend::can_play_beside(state)
                        && selected != &active
                        && !state.accounts_playing_beside().contains(selected),
                );
            }
        ),
    );
    row
}

fn new_account_row(state: &AppState) -> adw::ButtonRow {
    let row = adw::ButtonRow::builder().title(tr("Add profile")).build();
    row.connect_activated(glib::clone!(
        #[strong]
        state,
        move |row| profile_dialog(row, &state)
    ));
    state.follow_properties(
        &PROFILES_PROPERTIES,
        glib::clone!(
            #[weak]
            row,
            move |state| row.set_sensitive(can_change_accounts(state))
        ),
    );
    row
}

fn profile_dialog(parent: &adw::ButtonRow, state: &AppState) {
    let name = gtk::Entry::builder()
        .placeholder_text(tr("Profile name"))
        .build();
    let username = gtk::Entry::builder()
        .placeholder_text(tr("Roblox username (optional)"))
        .build();
    let fields = gtk::Box::new(gtk::Orientation::Vertical, 8);
    fields.append(&name);
    fields.append(&username);
    let dialog = adw::AlertDialog::builder()
        .heading(tr("Add profile"))
        .extra_child(&fields)
        .build();
    dialog.add_response("cancel", tr("Cancel"));
    dialog.add_response("save", tr("Save"));
    dialog.set_default_response(Some("save"));
    dialog.set_response_appearance("save", adw::ResponseAppearance::Suggested);
    dialog.set_response_enabled("save", false);
    name.connect_changed(glib::clone!(
        #[weak]
        dialog,
        move |entry| dialog.set_response_enabled("save", !entry.text().trim().is_empty()),
    ));
    let runtime = state.runtime();
    dialog.connect_response(
        Some("save"),
        glib::clone!(
            #[strong]
            state,
            move |_, _| {
                if state.runtime() != runtime {
                    return;
                }
                let entered = name.text();
                let profile = entered.trim();
                let existed = backend::account_names(&state)
                    .iter()
                    .any(|name| name == profile);
                backend::add_account(&state, profile);
                if !existed
                    && backend::account_names(&state)
                        .iter()
                        .any(|name| name == profile)
                {
                    backend::set_account_username(&state, profile, &username.text());
                }
            }
        ),
    );
    dialog.present(Some(parent));
}

fn remove_account_row(state: &AppState) -> adw::ButtonRow {
    let row = adw::ButtonRow::new();
    row.add_css_class("destructive-action");
    row.connect_activated(glib::clone!(
        #[strong]
        state,
        move |row| confirm_removal(row, &state)
    ));
    state.follow_properties(
        &PROFILES_PROPERTIES,
        glib::clone!(
            #[weak]
            row,
            move |state| {
                let account = backend::current_account(state);
                row.set_title(&tr_format!("Remove {account}", account = account));
                row.set_visible(
                    account != MAIN_ACCOUNT && !account.is_empty() && has_accounts(state),
                );
                row.set_sensitive(can_change_accounts(state));
            }
        ),
    );
    row
}

fn has_accounts(state: &AppState) -> bool {
    state.runtime() != Runtime::Rosemary || state.prefix() == XYLARBLOX_PREFIX
}

fn can_change_accounts(state: &AppState) -> bool {
    !state.running() && !state.busy() && has_accounts(state)
}

fn confirm_removal(row: &adw::ButtonRow, state: &AppState) {
    let dialog = adw::AlertDialog::builder()
        .heading(tr_format!(
            "Remove {account}?",
            account = backend::current_account(state)
        ))
        .body(tr(
            "Its saved session is erased from this computer. The Roblox account itself stays.",
        ))
        .build();
    dialog.add_response(CANCEL_RESPONSE, tr("Cancel"));
    dialog.add_response(REMOVE_RESPONSE, tr("Remove"));
    dialog.set_response_appearance(REMOVE_RESPONSE, adw::ResponseAppearance::Destructive);
    dialog.set_close_response(CANCEL_RESPONSE);
    dialog.connect_response(
        Some(REMOVE_RESPONSE),
        glib::clone!(
            #[strong]
            state,
            move |_, _| backend::remove_current_account(&state)
        ),
    );
    dialog.present(Some(row));
}

fn show_account(row: &adw::ActionRow, sign_out_button: &gtk::Button, state: &AppState) {
    if state.runtime() == Runtime::Yx {
        row.set_subtitle(tr("yx uses its own sign-in. Manage it inside Roblox."));
        sign_out_button.set_sensitive(false);
        return;
    }
    let plays_on_android = state.runtime() == Runtime::Android;
    let signed_in = if plays_on_android {
        state.signed_in_on_android()
    } else {
        state.signed_in()
    };
    row.set_subtitle(if signed_in {
        tr("You're signed in. The session never leaves this computer")
    } else if plays_on_android
        && !state.encrypt_session()
        && backend::current_account(state) == MAIN_ACCOUNT
    {
        tr("The Android runtime keeps this sign-in. Sign out from inside Roblox")
    } else {
        tr("Signed out")
    });
    sign_out_button.set_sensitive(signed_in && !state.running() && !state.busy());
}

fn confirm_sign_out(button: &gtk::Button, state: &AppState) {
    let dialog = adw::AlertDialog::builder()
        .heading(tr("Leave your Roblox account?"))
        .body(tr(
            "The saved session is erased, so Roblox asks you to sign in next time.",
        ))
        .build();
    dialog.add_response(CANCEL_RESPONSE, tr("Cancel"));
    dialog.add_response(SIGN_OUT_RESPONSE, tr("Sign out"));
    dialog.set_response_appearance(SIGN_OUT_RESPONSE, adw::ResponseAppearance::Destructive);
    dialog.set_close_response(CANCEL_RESPONSE);

    dialog.connect_response(
        Some(SIGN_OUT_RESPONSE),
        glib::clone!(
            #[strong]
            state,
            move |_, _| backend::sign_out(&state)
        ),
    );
    dialog.present(Some(button));
}
