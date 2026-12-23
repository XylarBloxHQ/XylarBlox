use super::Choice;
use gtk::glib;
use serde::{Deserialize, Serialize};

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, glib::Enum, Serialize, Deserialize)]
#[enum_type(name = "XylarBloxLaunchMode")]
#[serde(rename_all = "snake_case")]
pub enum LaunchMode {
    #[default]
    OpenXylarBlox,
    LaunchRoblox,
}

impl Choice for LaunchMode {
    const ALL: &'static [Self] = &[Self::OpenXylarBlox, Self::LaunchRoblox];

    fn label(self) -> &'static str {
        match self {
            Self::OpenXylarBlox => "Open XylarBlox",
            Self::LaunchRoblox => "Launch Roblox",
        }
    }
}
