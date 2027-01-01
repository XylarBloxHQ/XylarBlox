use super::Choice;
use gtk::glib;
use serde::{Deserialize, Serialize};

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, glib::Enum, Serialize, Deserialize)]
#[enum_type(name = "XylarBloxDiscordActivityName")]
#[serde(rename_all = "snake_case")]
pub enum DiscordActivityName {
    #[default]
    XylarBlox,
    Roblox,
}

impl Choice for DiscordActivityName {
    const ALL: &'static [Self] = &[Self::XylarBlox, Self::Roblox];

    fn label(self) -> &'static str {
        match self {
            Self::XylarBlox => "XylarBlox",
            Self::Roblox => "Roblox",
        }
    }
}
