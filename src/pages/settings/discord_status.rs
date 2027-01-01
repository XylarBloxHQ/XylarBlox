use super::bound_rows::{choice_row, show_when, switch_row};
#[cfg(target_os = "linux")]
use super::discord_access::ask_for_discord_access_when_turned_on;
use crate::localization::tr;
use crate::state::{AppState, DiscordActivityName};
use adw::prelude::*;

pub fn discord_group(state: &AppState) -> adw::PreferencesGroup {
    let share = switch_row(
        state,
        "discord-rich-presence",
        tr("Show XylarBlox on Discord"),
    );
    share.set_subtitle(tr(
        "Off unless you turn it on. Needs the Discord app, not the website",
    ));
    #[cfg(target_os = "linux")]
    ask_for_discord_access_when_turned_on(&share);

    let group = adw::PreferencesGroup::builder().title("Discord").build();
    group.add(&share);

    let name =
        choice_row::<DiscordActivityName>(state, "discord-activity-name", tr("Activity name"));
    show_when(&name, state, "discord-rich-presence", |is_on: bool| is_on);
    group.add(&name);

    for (property, title, subtitle) in [
        (
            "discord-shows-game",
            tr("Game you're playing"),
            tr("Its name, creator and picture. Off shows only \"Playing Roblox\""),
        ),
        (
            "discord-shows-playtime",
            tr("Hours played"),
            tr("Your total time in Roblox through XylarBlox"),
        ),
        (
            "discord-shows-game-link",
            tr("Link to the game"),
            tr("A button that opens the game's page on Roblox"),
        ),
    ] {
        let row = switch_row(state, property, title);
        row.set_subtitle(subtitle);
        show_when(&row, state, "discord-rich-presence", |is_on: bool| is_on);
        if property == "discord-shows-game-link" {
            state
                .bind_property("discord-shows-game", &row, "sensitive")
                .sync_create()
                .build();
        }
        group.add(&row);
    }

    group
}
