use super::background::run_quietly;
use super::bloxstrap_rpc::{Overrides, PresenceUpdate};
use super::discord_ipc::{DiscordActivity, DiscordClient, Image, Link, RichPresence};
use super::game_activity::GameEvent;
use super::game_details::{self, GameDetails};
use crate::state::{AppState, Client, DiscordActivityName};
use gtk::glib;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const DISCORD_CLIENT_ID: &str = "1586466507272233074";
const XYLARBLOX_ICON_URL: &str = "https://raw.githubusercontent.com/XylarBloxHQ/XylarBlox/main/data/icons/hicolor/512x512/apps/org.xylarblox.XylarBlox.png?logo=2";
const XYLARBLOX_ICON_TEXT: &str = "XylarBlox";
const REFRESH_GAME_DETAILS_EVERY: Duration = Duration::from_secs(60);
const SHORTEST_TIME_BETWEEN_RPC_UPDATES: Duration = Duration::from_secs(1);
const WAIT_FOR_JOIN_REPORT: Duration = Duration::from_secs(10);
const PROPERTIES_THAT_DECIDE_PRESENCE: [&str; 7] = [
    "running",
    "roblox-menu-open",
    "discord-rich-presence",
    "discord-activity-name",
    "discord-shows-game",
    "discord-shows-playtime",
    "discord-shows-game-link",
];
const CHOOSING_A_GAME: &str = "Choosing a game";
const PLAYING_A_HIDDEN_GAME: &str = "Playing Roblox";
const BUILDING_IN_STUDIO: &str = "Building in Roblox Studio";
const SECONDS_IN_AN_HOUR: u64 = 60 * 60;
const SHORTEST_DISCORD_TEXT: usize = 2;
const LONGEST_DISCORD_TEXT: usize = 128;
const INVISIBLE_PADDING: char = '\u{2800}';
const VERIFIED_BADGE: &str = " ☑️";

struct CurrentGame {
    place_id: u64,
    universe_id: Option<u64>,
    joined_at: i64,
    details: Option<GameDetails>,
    overrides: Overrides,
    session: Rc<()>,
    details_pending: bool,
    refreshing_details: Option<glib::SourceId>,
}

impl CurrentGame {
    fn new(place_id: u64) -> Self {
        Self {
            place_id,
            universe_id: None,
            joined_at: now_in_seconds(),
            details: None,
            overrides: Overrides::default(),
            session: Rc::new(()),
            details_pending: false,
            refreshing_details: None,
        }
    }

    fn begin_details_request(&mut self) -> Option<Rc<()>> {
        if self.details_pending {
            return None;
        }
        self.details_pending = true;
        Some(self.session.clone())
    }

    fn finish_details_request(&mut self, session: &Rc<()>) -> bool {
        if !Rc::ptr_eq(&self.session, session) {
            return false;
        }
        self.details_pending = false;
        true
    }
}

#[derive(Default)]
struct Presence {
    discord: Option<DiscordClient>,
    roblox_started_at: Option<i64>,
    game: Option<CurrentGame>,
    shown_presence: Option<DiscordActivity>,
    last_rpc_update_at: Option<Instant>,
    asset_urls: HashMap<u64, String>,
    requested_assets: HashSet<u64>,
}

type SharedPresence = Rc<RefCell<Presence>>;

pub fn follower(state: &AppState) -> impl Fn(&AppState, &[GameEvent]) + 'static {
    let presence = SharedPresence::default();

    state.connect_player_running_notify(glib::clone!(
        #[strong]
        presence,
        move |state| {
            if !state.is_running(Client::Player) {
                leave_game(&presence);
            }
        }
    ));
    state.connect_properties_notify(
        &PROPERTIES_THAT_DECIDE_PRESENCE,
        glib::clone!(
            #[strong]
            presence,
            move |state| {
                follow_roblox(state, &presence);
                show(state, &presence);
            }
        ),
    );

    move |state, events| follow_game(state, &presence, events)
}

fn follow_game(state: &AppState, presence: &SharedPresence, events: &[GameEvent]) {
    let mut changed = false;
    for event in events {
        match event {
            GameEvent::Joining { place_id, .. } => join_game(state, presence, *place_id),
            GameEvent::JoinReported { universe_id } => {
                learn_universe(state, presence, *universe_id);
            }
            GameEvent::Connected { .. } | GameEvent::OpeningGame | GameEvent::ShowingRobloxHome => {
                continue;
            }
            GameEvent::Left => leave_game(presence),
            GameEvent::PresenceUpdated(update) => {
                update_presence(state, presence, update.clone());
            }
        }
        changed = true;
    }
    if changed {
        show(state, presence);
    }
}

fn follow_roblox(state: &AppState, presence: &SharedPresence) {
    if !state.running() {
        leave_game(presence);
        presence.borrow_mut().roblox_started_at = None;
        return;
    }

    presence
        .borrow_mut()
        .roblox_started_at
        .get_or_insert_with(now_in_seconds);

    update_refresh_timer(state, presence);
    fetch_missing_assets(state, presence);

    let place_missing_details = presence
        .borrow()
        .game
        .as_ref()
        .filter(|game| game.details.is_none())
        .map(|game| game.place_id);
    if let Some(place_id) = place_missing_details {
        fetch_details(state, presence, place_id);
    }
}

fn join_game(state: &AppState, presence: &SharedPresence, place_id: u64) {
    let is_already_in_this_place = presence
        .borrow()
        .game
        .as_ref()
        .is_some_and(|game| game.place_id == place_id);
    if is_already_in_this_place {
        return;
    }
    leave_game(presence);
    presence.borrow_mut().game = Some(CurrentGame::new(place_id));
    update_refresh_timer(state, presence);
    if !shares_the_game(state) {
        return;
    }

    let session = presence.borrow().game.as_ref().unwrap().session.clone();
    glib::timeout_add_local_once(
        WAIT_FOR_JOIN_REPORT,
        glib::clone!(
            #[strong]
            state,
            #[strong]
            presence,
            move || {
                let join_report_never_came = presence.borrow().game.as_ref().is_some_and(|game| {
                    Rc::ptr_eq(&game.session, &session)
                        && game.universe_id.is_none()
                        && game.details.is_none()
                });
                if join_report_never_came {
                    fetch_details(&state, &presence, place_id);
                }
            }
        ),
    );
}

fn update_refresh_timer(state: &AppState, presence: &SharedPresence) {
    let enabled = shares_the_game(state);
    let mut current = presence.borrow_mut();
    let Some(game) = current.game.as_mut() else {
        return;
    };
    if !enabled {
        if let Some(timer) = game.refreshing_details.take() {
            timer.remove();
        }
        return;
    }
    if game.refreshing_details.is_some() {
        return;
    }
    let place_id = game.place_id;
    game.refreshing_details = Some(glib::timeout_add_local(
        REFRESH_GAME_DETAILS_EVERY,
        glib::clone!(
            #[strong]
            state,
            #[strong]
            presence,
            move || {
                fetch_details(&state, &presence, place_id);
                glib::ControlFlow::Continue
            }
        ),
    ));
}

fn learn_universe(state: &AppState, presence: &SharedPresence, universe_id: u64) {
    let place_missing_details = {
        let mut presence = presence.borrow_mut();
        let Some(game) = presence.game.as_mut() else {
            return;
        };
        game.universe_id = Some(universe_id);
        game.details.is_none().then_some(game.place_id)
    };
    if let Some(place_id) = place_missing_details {
        fetch_details(state, presence, place_id);
    }
}

fn leave_game(presence: &SharedPresence) {
    let left_game = {
        let mut presence = presence.borrow_mut();
        presence.asset_urls.clear();
        presence.requested_assets.clear();
        presence.game.take()
    };
    if let Some(timer) = left_game.and_then(|game| game.refreshing_details) {
        timer.remove();
    }
}

fn update_presence(state: &AppState, presence: &SharedPresence, update: PresenceUpdate) {
    {
        let mut presence = presence.borrow_mut();
        let now = Instant::now();
        let is_too_soon = presence
            .last_rpc_update_at
            .is_some_and(|last| now.duration_since(last) <= SHORTEST_TIME_BETWEEN_RPC_UPDATES);
        let Some(game) = presence.game.as_mut().filter(|_| !is_too_soon) else {
            return;
        };
        game.overrides.apply(update);
        presence.last_rpc_update_at = Some(now);
    }
    fetch_missing_assets(state, presence);
}

fn fetch_missing_assets(state: &AppState, presence: &SharedPresence) {
    if !shares_the_game(state) {
        return;
    }

    let (session, missing): (_, Vec<u64>) = {
        let mut presence = presence.borrow_mut();
        let Some(game) = presence.game.as_ref() else {
            return;
        };
        let session = game.session.clone();
        let wanted: Vec<u64> = game.overrides.asset_ids().collect();
        let missing = wanted
            .into_iter()
            .filter(|asset_id| {
                !presence.asset_urls.contains_key(asset_id)
                    && presence.requested_assets.insert(*asset_id)
            })
            .collect();
        (session, missing)
    };

    for asset_id in missing {
        let state = state.clone();
        let presence = presence.clone();
        let session = session.clone();
        run_quietly(
            move || game_details::asset_image_url(asset_id),
            move |url| {
                if !presence
                    .borrow()
                    .game
                    .as_ref()
                    .is_some_and(|game| Rc::ptr_eq(&game.session, &session))
                {
                    return;
                }
                match url {
                    Ok(Some(url)) => {
                        presence.borrow_mut().asset_urls.insert(asset_id, url);
                    }
                    Ok(None) => {}
                    Err(error) => {
                        eprintln!("Couldn't get the image of asset {asset_id}: {error:#}");
                        presence.borrow_mut().requested_assets.remove(&asset_id);
                    }
                }
                show(&state, &presence);
            },
        );
    }
}

fn fetch_details(state: &AppState, presence: &SharedPresence, place_id: u64) {
    if !shares_the_game(state) {
        return;
    }

    let (session, universe_id) = {
        let mut current = presence.borrow_mut();
        let Some(game) = current
            .game
            .as_mut()
            .filter(|game| game.place_id == place_id)
        else {
            return;
        };
        let Some(session) = game.begin_details_request() else {
            return;
        };
        (session, game.universe_id)
    };

    let state = state.clone();
    let presence = presence.clone();
    run_quietly(
        move || match universe_id {
            Some(universe_id) => game_details::fetch_universe(universe_id),
            None => game_details::fetch(place_id),
        },
        move |details| {
            let mut current = presence.borrow_mut();
            let Some(game) = current
                .game
                .as_mut()
                .filter(|game| Rc::ptr_eq(&game.session, &session))
            else {
                return;
            };
            game.finish_details_request(&session);
            let fetched = match details {
                Ok(details) => details,
                Err(error) => {
                    eprintln!("Couldn't get the details of place {place_id}: {error:#}");
                    return;
                }
            };

            let previous_icon_url = game
                .details
                .take()
                .and_then(|previous_details| previous_details.icon_url);
            game.details = Some(GameDetails {
                icon_url: fetched.icon_url.or(previous_icon_url),
                ..fetched
            });
            drop(current);
            show(&state, &presence);
        },
    );
}

fn show(state: &AppState, presence: &SharedPresence) {
    let mut presence = presence.borrow_mut();
    let has_something_to_show = state.running() || state.roblox_menu_open();
    let wants_presence = state.discord_rich_presence() && has_something_to_show;
    let activity = wants_presence.then(|| {
        let playtime = state
            .discord_shows_playtime()
            .then(|| played_so_far(state, presence.roblox_started_at));
        let details = match &presence.game {
            Some(game) if state.discord_shows_game() => playing_presence(
                game,
                &presence.asset_urls,
                playtime,
                state.discord_shows_game_link(),
            ),
            Some(game) => {
                presence_without_a_game(PLAYING_A_HIDDEN_GAME, Some(game.joined_at), playtime)
            }
            None if state.is_running(Client::Studio) => {
                presence_without_a_game(BUILDING_IN_STUDIO, presence.roblox_started_at, playtime)
            }
            None => presence_without_a_game(CHOOSING_A_GAME, presence.roblox_started_at, playtime),
        };
        DiscordActivity {
            name: (state.discord_activity_name() == DiscordActivityName::Roblox)
                .then_some(Client::Player.name()),
            presence: details,
        }
    });

    if presence.shown_presence == activity {
        return;
    }
    presence.shown_presence = activity.clone();
    presence
        .discord
        .get_or_insert_with(|| DiscordClient::start(DISCORD_CLIENT_ID))
        .show(activity);
}

fn shares_the_game(state: &AppState) -> bool {
    state.discord_rich_presence() && state.discord_shows_game()
}

fn played_so_far(state: &AppState, roblox_started_at: Option<i64>) -> String {
    let this_session = roblox_started_at
        .filter(|_| state.is_running(Client::Player))
        .and_then(|started_at| u64::try_from(now_in_seconds() - started_at).ok())
        .unwrap_or_default();
    playtime_text(state.playtime_seconds() + this_session)
}

fn playtime_text(seconds: u64) -> String {
    let hours = seconds / SECONDS_IN_AN_HOUR;
    if hours == 0 {
        "Under 1 hour played".to_owned()
    } else if hours == 1 {
        "1 hour played".to_owned()
    } else {
        format!("{hours} hours played")
    }
}

fn presence_without_a_game(
    details: &str,
    started_at: Option<i64>,
    playtime: Option<String>,
) -> RichPresence {
    RichPresence {
        details: details.to_owned(),
        state: playtime,
        started_at,
        ended_at: None,
        large_image: Some(xylarblox_icon()),
        small_image: None,
        link: None,
    }
}

fn playing_presence(
    game: &CurrentGame,
    asset_urls: &HashMap<u64, String>,
    playtime: Option<String>,
    shows_link: bool,
) -> RichPresence {
    let presence = game.overrides.over(game_presence(game), asset_urls);
    let state = [presence.state, playtime]
        .into_iter()
        .flatten()
        .filter(|text| !text.is_empty())
        .collect::<Vec<_>>()
        .join(" • ");
    RichPresence {
        details: discord_text(&presence.details),
        state: (!state.is_empty()).then(|| discord_text(&state)),
        large_image: presence.large_image.map(fitted_image),
        small_image: presence.small_image.map(fitted_image),
        link: presence.link.filter(|_| shows_link),
        ..presence
    }
}

fn fitted_image(image: Image) -> Image {
    Image {
        text: discord_text(&image.text),
        ..image
    }
}

fn game_presence(game: &CurrentGame) -> RichPresence {
    let game_page = Link {
        label: "View this game".to_owned(),
        url: format!("https://www.roblox.com/games/{}", game.place_id),
    };

    let Some(details) = &game.details else {
        return RichPresence {
            details: "In a game".to_owned(),
            state: None,
            started_at: Some(game.joined_at),
            ended_at: None,
            large_image: Some(xylarblox_icon()),
            small_image: None,
            link: Some(game_page),
        };
    };

    let game_name = discord_text(&details.name);
    let (large_image, small_image) = match &details.icon_url {
        Some(icon_url) => (
            Image {
                url: icon_url.clone(),
                text: game_name.clone(),
            },
            Some(xylarblox_icon()),
        ),
        None => (xylarblox_icon(), None),
    };

    RichPresence {
        details: game_name,
        state: Some(discord_text(&made_by(details))),
        started_at: Some(game.joined_at),
        ended_at: None,
        large_image: Some(large_image),
        small_image,
        link: Some(game_page),
    }
}

fn made_by(details: &GameDetails) -> String {
    let badge = if details.creator_is_verified {
        VERIFIED_BADGE
    } else {
        ""
    };
    format!("by {}{badge}", details.creator)
}

fn xylarblox_icon() -> Image {
    Image {
        url: XYLARBLOX_ICON_URL.to_owned(),
        text: XYLARBLOX_ICON_TEXT.to_owned(),
    }
}

fn discord_text(text: &str) -> String {
    let mut text: String = text.chars().take(LONGEST_DISCORD_TEXT).collect();
    while text.chars().count() < SHORTEST_DISCORD_TEXT {
        text.push(INVISIBLE_PADDING);
    }
    text
}

fn now_in_seconds() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|since_epoch| i64::try_from(since_epoch.as_secs()).ok())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn simultaneous_refresh_events_start_only_one_request() {
        let mut game = CurrentGame::new(123);
        let session = game.begin_details_request().unwrap();
        for _ in 0..50 {
            assert!(game.begin_details_request().is_none());
        }
        assert!(game.finish_details_request(&session));
        assert!(game.begin_details_request().is_some());
    }

    #[test]
    fn returning_to_the_same_place_rejects_the_previous_session_response() {
        let mut previous = CurrentGame::new(123);
        let old_request = previous.begin_details_request().unwrap();
        let mut current = CurrentGame::new(123);
        let current_request = current.begin_details_request().unwrap();
        assert!(!current.finish_details_request(&old_request));
        assert!(current.begin_details_request().is_none());
        assert!(current.finish_details_request(&current_request));
        assert!(current.begin_details_request().is_some());
    }

    #[test]
    fn a_game_shows_its_name_creator_and_hours_and_the_link_only_when_wanted() {
        let mut game = CurrentGame::new(123);
        game.details = Some(GameDetails {
            name: "Brookhaven RP".to_owned(),
            creator: "Wolfpaq".to_owned(),
            creator_is_verified: false,
            icon_url: None,
        });
        let hours = Some(playtime_text(34 * SECONDS_IN_AN_HOUR));
        let everything = playing_presence(&game, &HashMap::new(), hours, true);
        assert_eq!(everything.details, "Brookhaven RP");
        assert_eq!(
            everything.state.as_deref(),
            Some("by Wolfpaq • 34 hours played")
        );
        assert!(everything.link.is_some());

        let less = playing_presence(&game, &HashMap::new(), None, false);
        assert_eq!(less.state.as_deref(), Some("by Wolfpaq"));
        assert!(less.link.is_none());
    }

    #[test]
    fn hours_are_counted_in_plain_english() {
        assert_eq!(playtime_text(59 * 60), "Under 1 hour played");
        assert_eq!(playtime_text(SECONDS_IN_AN_HOUR), "1 hour played");
        assert_eq!(playtime_text(SECONDS_IN_AN_HOUR * 2), "2 hours played");
    }

    #[test]
    fn disabled_presence_keeps_game_identity_without_a_refresh_timer() {
        let state: AppState = glib::Object::new();
        assert!(!state.discord_rich_presence());
        let presence = SharedPresence::default();
        join_game(&state, &presence, 123);
        learn_universe(&state, &presence, 456);
        let current = presence.borrow();
        let game = current.game.as_ref().unwrap();
        assert_eq!(game.place_id, 123);
        assert_eq!(game.universe_id, Some(456));
        assert!(game.refreshing_details.is_none());
        assert!(!game.details_pending);
    }

    #[test]
    fn refresh_timer_stops_when_disabled_and_is_not_duplicated_when_enabled() {
        let context = glib::MainContext::default();
        let _owner = context.acquire().unwrap();
        let state: AppState = glib::Object::new();
        let presence = SharedPresence::default();
        presence.borrow_mut().game = Some(CurrentGame::new(123));
        state.set_discord_shows_game(true);
        state.set_discord_rich_presence(true);
        update_refresh_timer(&state, &presence);
        let timer = presence
            .borrow()
            .game
            .as_ref()
            .unwrap()
            .refreshing_details
            .as_ref()
            .unwrap()
            .as_raw();
        update_refresh_timer(&state, &presence);
        assert_eq!(
            presence
                .borrow()
                .game
                .as_ref()
                .unwrap()
                .refreshing_details
                .as_ref()
                .unwrap()
                .as_raw(),
            timer
        );
        state.set_discord_rich_presence(false);
        update_refresh_timer(&state, &presence);
        assert!(
            presence
                .borrow()
                .game
                .as_ref()
                .unwrap()
                .refreshing_details
                .is_none()
        );
        state.set_discord_rich_presence(true);
        update_refresh_timer(&state, &presence);
        assert!(
            presence
                .borrow()
                .game
                .as_ref()
                .unwrap()
                .refreshing_details
                .is_some()
        );
        leave_game(&presence);
        assert!(presence.borrow().game.is_none());
    }
}
