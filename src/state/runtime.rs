use super::Choice;
use gtk::glib;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Default, Clone, PartialEq, Eq, glib::Boxed, Serialize, Deserialize)]
#[boxed_type(name = "XylarBloxProfileUsernames")]
#[serde(transparent)]
pub struct ProfileUsernames(pub BTreeMap<String, String>);

impl ProfileUsernames {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, glib::Enum, Serialize, Deserialize)]
#[enum_type(name = "XylarBloxRuntime")]
#[serde(rename_all = "snake_case")]
pub enum Runtime {
    Rosemary,
    Android,
    Yx,
}

impl Default for Runtime {
    fn default() -> Self {
        if cfg!(target_os = "linux") {
            Self::Yx
        } else {
            Self::Rosemary
        }
    }
}

impl Choice for Runtime {
    const ALL: &'static [Self] = &[Self::Yx];

    fn label(self) -> &'static str {
        match self {
            Self::Rosemary => "Rosemary",
            Self::Android => "Android",
            Self::Yx => "yx",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn yx_is_a_distinct_saved_runtime_choice() {
        assert_eq!(
            Runtime::at_position(Runtime::Yx.position()),
            Some(Runtime::Yx)
        );
        assert_eq!(serde_json::to_string(&Runtime::Yx).unwrap(), "\"yx\"");
        assert_eq!(Runtime::ALL, &[Runtime::Yx]);
        assert_eq!(
            Runtime::default(),
            if cfg!(target_os = "linux") {
                Runtime::Yx
            } else {
                Runtime::Rosemary
            }
        );
    }
}
