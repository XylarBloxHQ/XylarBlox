use crate::state::Client;
use std::path::PathBuf;

pub enum StudioTarget {
    StartPage,
    Link(String),
    PlaceFile(PathBuf),
}

pub enum LaunchRequest {
    Roblox { link: Option<String> },
    Studio(StudioTarget),
}

const SIGN_IN_LINK_PREFIXES: [&str; 2] = ["roblox://single-sign-on/", "roblox-studio-auth:"];

const PLACE_ID_FIELDS: [&str; 3] = ["placeid=", "placeid%3d", "placeid:"];

impl LaunchRequest {
    pub fn sign_in_link(&self) -> Option<&str> {
        let link = self.link()?;
        SIGN_IN_LINK_PREFIXES
            .iter()
            .any(|prefix| link.starts_with(prefix))
            .then_some(link)
    }

    pub fn link(&self) -> Option<&str> {
        match self {
            Self::Roblox { link } => link.as_deref(),
            Self::Studio(StudioTarget::Link(link)) => Some(link),
            Self::Studio(_) => None,
        }
    }

    pub fn has_target(&self) -> bool {
        !matches!(
            self,
            Self::Roblox { link: None } | Self::Studio(StudioTarget::StartPage)
        )
    }

    pub fn destination(&self) -> String {
        match self.link().and_then(place_id_in) {
            Some(place_id) => format!("game {place_id} in {}", self.client().name()),
            None => self.client().name().to_owned(),
        }
    }

    pub fn client(&self) -> Client {
        match self {
            Self::Roblox { .. } => Client::Player,
            Self::Studio(_) => Client::Studio,
        }
    }
}

fn place_id_in(link: &str) -> Option<String> {
    let link = link.to_ascii_lowercase();
    PLACE_ID_FIELDS.iter().find_map(|field| {
        let (_, value) = link.split_once(field)?;
        let place_id: String = value.chars().take_while(char::is_ascii_digit).collect();
        (!place_id.is_empty()).then_some(place_id)
    })
}

#[cfg(test)]
mod sign_in_tests {
    use super::*;

    fn roblox(link: &str) -> LaunchRequest {
        LaunchRequest::Roblox {
            link: Some(link.to_owned()),
        }
    }

    #[test]
    fn names_the_game_without_showing_the_rest_of_the_link() {
        let website_link = "roblox-player:1+launchmode:play+gameinfo:SECRET+placelauncherurl:https%3A%2F%2Fwww.roblox.com%2FGame%2FPlaceLauncher.ashx%3Frequest%3DRequestGame%26placeId%3D1818%26isPlayTogetherGame%3Dfalse";
        for link in ["roblox://experiences/start?placeId=1818", website_link] {
            assert_eq!(roblox(link).destination(), "game 1818 in Roblox");
        }
        assert_eq!(roblox("roblox://home").destination(), "Roblox");
    }

    #[test]
    fn only_a_new_target_replaces_what_is_already_open() {
        let start_page = LaunchRequest::Studio(StudioTarget::StartPage);
        let home = LaunchRequest::Roblox { link: None };

        assert!(roblox("roblox://placeId=1").has_target());
        assert!(!home.has_target());
        assert!(!start_page.has_target());
    }

    #[test]
    fn only_links_that_finish_a_sign_in_are_sign_in_links() {
        let player = "roblox://single-sign-on/login?code=abc";
        let studio = LaunchRequest::Studio(StudioTarget::Link(
            "roblox-studio-auth:/?code=abc".to_owned(),
        ));

        assert_eq!(roblox(player).sign_in_link(), Some(player));
        assert!(studio.sign_in_link().is_some());
        assert!(
            roblox("roblox://experiences/start?placeId=1")
                .sign_in_link()
                .is_none()
        );
        assert!(
            LaunchRequest::Roblox { link: None }
                .sign_in_link()
                .is_none()
        );
    }
}
