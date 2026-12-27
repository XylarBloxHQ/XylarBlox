const GAME_PAGE_PATH: &str = "/games/";
const SHARE_PAGE_PATHS: [&str; 2] = ["/share?", "/share-links?"];
const ROBLOX_SCHEME: &str = "roblox://";
const URL_PATH_ENDINGS: [char; 3] = ['/', '?', '#'];
const PARAMETER_BOUNDARIES: [char; 3] = ['?', '&', '#'];
const PLACE_ID_PARAMETER: &str = "placeId";
const PRIVATE_SERVER_PARAMETERS: [&str; 2] = ["privateServerLinkCode", "linkCode"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JoinTarget {
    Game(u64),
    Link(String),
}

pub fn join_target_in(text: &str) -> Option<JoinTarget> {
    let text = text.trim();
    if text.starts_with(ROBLOX_SCHEME) {
        return Some(JoinTarget::Link(text.to_owned()));
    }
    if SHARE_PAGE_PATHS.iter().any(|path| text.contains(path)) {
        return shared_link(text).map(JoinTarget::Link);
    }

    let place_id = place_id_in(text)?;
    match PRIVATE_SERVER_PARAMETERS
        .iter()
        .find_map(|name| parameter(text, name))
    {
        Some(link_code) => is_code(link_code).then(|| {
            JoinTarget::Link(format!(
                "{ROBLOX_SCHEME}placeId={place_id}&linkCode={link_code}"
            ))
        }),
        None => Some(JoinTarget::Game(place_id)),
    }
}

fn place_id_in(text: &str) -> Option<u64> {
    let in_path = match text.split_once(GAME_PAGE_PATH) {
        Some((_, after_games)) => after_games.split(URL_PATH_ENDINGS).next()?,
        None => text,
    };
    in_path
        .parse()
        .ok()
        .or_else(|| parameter(text, PLACE_ID_PARAMETER)?.parse().ok())
}

fn shared_link(text: &str) -> Option<String> {
    let code = parameter(text, "code").filter(|code| is_code(code))?;
    let kind = parameter(text, "type").filter(|kind| is_code(kind))?;
    Some(format!(
        "{ROBLOX_SCHEME}navigation/share_links?code={code}&type={kind}"
    ))
}

fn parameter<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    text.split(PARAMETER_BOUNDARIES)
        .skip(1)
        .filter_map(|parameter| parameter.split_once('='))
        .find(|(found, _)| found.eq_ignore_ascii_case(name))
        .map(|(_, value)| value)
}

fn is_code(text: &str) -> bool {
    !text.is_empty()
        && text
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || matches!(character, '-' | '_'))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn link(uri: &str) -> Option<JoinTarget> {
        Some(JoinTarget::Link(uri.to_owned()))
    }

    #[test]
    fn game_ids_and_game_pages_join_the_game() {
        for text in [
            " 1818 ",
            "https://www.roblox.com/games/1818",
            "https://www.roblox.com/games/1818/Crossroads?x=1#!/about",
            "https://www.roblox.com/de/games/1818/Crossroads",
            "https://www.roblox.com/games/start?placeId=1818",
        ] {
            assert_eq!(join_target_in(text), Some(JoinTarget::Game(1818)), "{text}");
        }
    }

    #[test]
    fn private_server_links_never_fall_back_to_a_public_server() {
        assert_eq!(
            join_target_in(
                "https://www.roblox.com/games/1818/Crossroads?privateServerLinkCode=12_ab-3"
            ),
            link("roblox://placeId=1818&linkCode=12_ab-3")
        );
        for damaged in ["", "a%20b"] {
            assert_eq!(
                join_target_in(&format!(
                    "https://www.roblox.com/games/1818?privateServerLinkCode={damaged}"
                )),
                None
            );
        }
    }

    #[test]
    fn share_links_are_handed_to_roblox() {
        assert_eq!(
            join_target_in("https://www.roblox.com/share?code=abc123&type=Server"),
            link("roblox://navigation/share_links?code=abc123&type=Server")
        );
        assert_eq!(
            join_target_in("https://www.roblox.com/share?type=Server"),
            None
        );
    }

    #[test]
    fn roblox_links_are_kept_and_other_text_is_refused() {
        let roblox_link = "roblox://experiences/start?placeId=1818";
        assert_eq!(join_target_in(roblox_link), link(roblox_link));
        for text in ["", "Crossroads", "https://www.roblox.com/home", "-5"] {
            assert_eq!(join_target_in(text), None, "{text}");
        }
    }
}
