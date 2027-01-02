#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
mod android_options;
mod app_font;
mod choice;
mod client;
mod discord_activity_name;
mod environment_variables;
mod fast_flags;
mod gamescope;
mod gamescope_presets;
mod graphics_api;
mod launch_mode;
mod mods;
mod process_priority;
mod roblox_people;
mod roblox_settings;
mod rosemary_options;
mod runtime;
mod server_history;

pub use android_options::{
    AndroidBackground, AndroidFramePacing, AndroidGraphics, AndroidSoundDelay, AndroidTitleBar,
};
pub use app_font::AppFont;
pub use choice::Choice;
pub use client::Client;
pub use discord_activity_name::DiscordActivityName;
pub use environment_variables::{EnvironmentVariable, EnvironmentVariables};
pub use fast_flags::{FastFlagValue, FastFlags};
pub use gamescope::{
    AUTOMATIC_SIZE, GamescopeWindow, MAX_MOTION_BLUR, NO_FPS_LIMIT, SHARPEST, Upscaler,
};
pub use gamescope_presets::{GamescopePreset, GamescopePresets, GamescopeValues};
pub use graphics_api::GraphicsApi;
pub use launch_mode::LaunchMode;
pub use mods::CursorStyle;
pub use process_priority::ProcessPriority;
pub use roblox_people::{Friendship, Person, Presence, RobloxPeople};
pub use roblox_settings::{
    PendingFrameRates, RobloxSetting, RobloxSettings, SettingKind, SettingValue,
};
pub use rosemary_options::{
    CommandKey, PresentationMode, Renderer, SwapInterval, TitleBar, VrRefreshRate,
};
pub use runtime::{ProfileUsernames, Runtime};
pub use server_history::{JoinedServer, PlayedGame, ServerHistory};

use crate::localization::{
    SYSTEM_LANGUAGE, language_names, tr, tr_format, translatable, use_language,
};
use std::error::Error;
use std::fs;
use std::io::ErrorKind;
use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use gtk::glib;
use gtk::prelude::*;
use gtk::subclass::prelude::*;
pub(crate) use imp::SavedSettings;
use serde::{Deserialize, Serialize};

pub const USE_MONITOR_REFRESH_RATE: u32 = 0;
pub const DEFAULT_VR_RENDER_SCALE: u32 = 70;
pub const DEFAULT_VKBASALT_SHARPNESS: u32 = 40;
pub const VR_RENDER_SCALE_RANGE: RangeInclusive<u32> = 40..=150;
pub const XYLARBLOX_RUNNER: &str = "XylarBlox";
pub const XYLARBLOX_PREFIX: &str = "XylarBlox";
pub const MAIN_ACCOUNT: &str = "Main";
#[cfg(not(target_os = "macos"))]
pub const LOCAL_ACCOUNT_FIELDS: [&str; 7] = [
    "account",
    "other_accounts",
    "android_account",
    "other_android_accounts",
    "yx_account",
    "other_yx_accounts",
    "profile_usernames",
];
pub const ROSEMARY_DEFAULT_PREFIX: &str = translatable("Rosemary default");
pub const SAME_RUNNER_AS_PLAYER: &str = translatable("Same as Player");
pub const AUTOMATIC_GPU: &str = translatable("Automatic");

const SAVE_DELAY_AFTER_LAST_CHANGE: Duration = Duration::from_millis(500);
const PROPERTIES_THAT_DECIDE_CAN_PLAY: [&str; 5] = [
    "roblox-installed",
    "studio-installed",
    "rosemary-installed",
    "runner",
    "runtime",
];

pub use crate::theme::Theme;

impl Choice for Theme {
    const ALL: &'static [Self] = Self::ALL;
    fn label(self) -> &'static str {
        self.label()
    }
}

pub const NO_PLACE: u64 = 0;

pub const LONGEST_LOG: usize = 4 * 1024 * 1024;

const LOG_CLEARED: &str = "log-cleared";
const LOG_APPENDED: &str = "log-appended";

macro_rules! value_or_default {
    () => {
        Default::default()
    };
    ($value:expr) => {
        $value
    };
}

macro_rules! app_state_properties {
    (
        saved_choices { $($choice:ident: $choice_value:ty,)* }
        saved {
            $($(#[$saved_attribute:meta])* $saved_field:ident: $saved_value:ty $(= $saved_default:expr)?,)*
        }
        unsaved { $($field:ident: $value:ty $(= $default:expr)?,)* }
        read_only { $($read_only_field:ident: $read_only_value:ty,)* }
        internal { $($internal_field:ident: $internal_value:ty,)* }
    ) => {
        #[derive(Default, glib::Properties)]
        #[properties(wrapper_type = super::AppState)]
        pub struct AppState {
            $(
                #[property(get, set, default)]
                $choice: RefCell<$choice_value>,
            )*
            $(
                #[property(get, set)]
                $saved_field: RefCell<$saved_value>,
            )*
            $(
                #[property(get, set $(, builder($default))?)]
                $field: RefCell<$value>,
            )*
            $(
                #[property(get)]
                pub $read_only_field: RefCell<$read_only_value>,
            )*
            $(pub $internal_field: $internal_value,)*
        }

        #[derive(Serialize, Deserialize)]
        #[serde(default)]
        pub struct SavedSettings {
            $(pub $choice: $choice_value,)*
            $($(#[$saved_attribute])* pub $saved_field: $saved_value,)*
        }

        impl Default for SavedSettings {
            fn default() -> Self {
                Self {
                    $($choice: Default::default(),)*
                    $($saved_field: value_or_default!($($saved_default)?),)*
                }
            }
        }

        impl SavedSettings {
            pub const FIELDS: &[&str] = &[$(stringify!($choice),)* $(stringify!($saved_field),)*];

            pub fn of(state: &AppState) -> Self {
                Self {
                    $($choice: state.$choice.borrow().clone(),)*
                    $($saved_field: state.$saved_field.borrow().clone(),)*
                }
            }

            pub fn apply_to(self, state: &AppState) {
                $(state.$choice.replace(self.$choice);)*
                $(state.$saved_field.replace(self.$saved_field);)*
            }
        }
    };
}

mod imp {
    use super::*;
    use glib::subclass::Signal;
    use std::cell::RefCell;
    use std::sync::OnceLock;

    app_state_properties! {
        saved_choices {
            theme: Theme,
            app_font: AppFont,
            launch_mode: LaunchMode,
            discord_activity_name: DiscordActivityName,
            runtime: Runtime,
            android_graphics: AndroidGraphics,
            android_frame_pacing: AndroidFramePacing,
            android_sound_delay: AndroidSoundDelay,
            android_title_bar: AndroidTitleBar,
            android_background: AndroidBackground,
            renderer: Renderer,
            presentation_mode: PresentationMode,
            opengl_swap_interval: SwapInterval,
            vr_refresh_rate: VrRefreshRate,
            title_bar: TitleBar,
            command_key: CommandKey,
            cursor_style: CursorStyle,
            process_priority: ProcessPriority,
            graphics_api: GraphicsApi,
            gamescope_upscaler: Upscaler,
            gamescope_window: GamescopeWindow,
        }
        saved {
            run_in_background: bool,
            discord_rich_presence: bool,
            discord_shows_game: bool = true,
            discord_shows_playtime: bool = true,
            discord_shows_game_link: bool = true,
            runner: String = XYLARBLOX_RUNNER.to_owned(),
            #[serde(skip_serializing_if = "String::is_empty")]
            custom_runner_path: String,
            language: String = SYSTEM_LANGUAGE.to_owned(),
            prefix: String = XYLARBLOX_PREFIX.to_owned(),
            gpu: String = AUTOMATIC_GPU.to_owned(),
            mangohud: bool,
            gamescope: bool,
            #[serde(skip_serializing_if = "gamescope::motion_blur_off")]
            gamescope_motion_blur: u32,
            gamescope_upscaling: bool,
            gamescope_game_width: u32 = 1280,
            gamescope_game_height: u32 = 720,
            gamescope_output_width: u32 = AUTOMATIC_SIZE,
            gamescope_output_height: u32 = AUTOMATIC_SIZE,
            gamescope_sharpness: u32 = 18,
            gamescope_limits_fps: bool,
            gamescope_fps_limit: u32 = 60,
            gamescope_unfocused_fps_limit: u32 = NO_FPS_LIMIT,
            gamescope_frees_mouse: bool,
            gamescope_adaptive_sync: bool,
            gamescope_scrolls_with_touchpad: bool,
            neural_rendering: bool,
            #[serde(skip_serializing_if = "String::is_empty")]
            gamescope_extra_options: String,
            gamescope_presets: GamescopePresets,
            refresh_rate: u32 = USE_MONITOR_REFRESH_RATE,
            #[serde(skip_serializing_if = "PendingFrameRates::is_empty")]
            pending_rosemary_fps: PendingFrameRates,
            show_menu_bar: bool = true,
            #[serde(rename = "ctrl_edit_shortcuts")]
            ctrl_for_edit_shortcuts: bool = true,
            plain_ctrl_click: bool = true,
            environment_variables: EnvironmentVariables,
            #[serde(skip_serializing_if = "String::is_empty")]
            launch_wrapper: String,
            fast_flags: FastFlags,
            android_fast_flags: FastFlags,
            yx_render_scale: u32 = 100,
            android_render_scale: u32 = 100,
            android_edge_smoothing: bool = true,
            android_gamepad: bool = true,
            android_mangohud: bool,
            android_low_delay: bool,
            android_lighter_graphics: bool,
            android_sharp_textures: bool,
            android_even_frames: bool,
            android_skip_splash: bool,
            android_fullscreen: bool,
            android_custom_size: bool,
            android_width: u32 = 1280,
            android_height: u32 = 720,
            android_custom_density: bool,
            android_density: u32 = 100,
            android_wheel_speed: u32 = 100,
            android_reverse_scroll: bool,
            android_drag_lock: bool,
            android_worker_nice: u32,
            android_auto_gamemode: bool,
            android_gl_vsync: bool,
            studio_runner: String = SAME_RUNNER_AS_PLAYER.to_owned(),
            studio_environment_variables: EnvironmentVariables,
            studio_launch_wrapper: String,
            studio_fast_flags: FastFlags,
            vr: bool,
            vr_mirror: bool = true,
            vr_render_scale: u32 = DEFAULT_VR_RENDER_SCALE,
            vr_zink: bool,
            old_character_sounds: bool,
            #[serde(skip_serializing_if = "String::is_empty")]
            custom_cursor: String,
            #[serde(skip_serializing_if = "String::is_empty")]
            custom_font: String,
            custom_mods: bool = true,
            hide_launcher_while_playing: bool,
            close_window_during_game: bool,
            automatic_repair: bool,
            session_reports: bool,
            open_after_exit: bool,
            show_playtime: bool = true,
            playtime_seconds: u64,
            notify_server_location: bool,
            cpu_core_limit: u32,
            memory_limit_mb: u32,
            close_after_leaving: bool,
            controller_deadzone: u32,
            video_memory_mb: u32,
            block_telemetry: bool,
            block_voice_chat: bool,
            #[serde(skip_serializing_if = "String::is_empty")]
            blocked_hosts: String,
            block_microphone: bool,
            notify_microphone: bool,
            private_clipboard: bool,
            hide_computer_name: bool,
            block_local_network: bool,
            require_vpn: bool,
            clear_old_logs: bool,
            account: String = MAIN_ACCOUNT.to_owned(),
            #[serde(skip_serializing_if = "Vec::is_empty")]
            other_accounts: Vec<String>,
            android_account: String = MAIN_ACCOUNT.to_owned(),
            #[serde(skip_serializing_if = "Vec::is_empty")]
            other_android_accounts: Vec<String>,
            yx_account: String = MAIN_ACCOUNT.to_owned(),
            #[serde(skip_serializing_if = "Vec::is_empty")]
            other_yx_accounts: Vec<String>,
            #[serde(skip_serializing_if = "ProfileUsernames::is_empty")]
            profile_usernames: ProfileUsernames,
            encrypt_session: bool,
            forbid_core_dumps: bool,
            isolate_files: bool,
            isolate_desktop: bool,
            lock_data_folders: bool,
            confirm_links: bool,
            skip_server_history: bool,
            clear_traces_after_playing: bool,
            sign_out_after_playing: bool,
            web_window: bool,
            web_compositing: bool,
            advanced_settings_visible: bool,
            #[serde(skip_serializing_if = "String::is_empty")]
            video_theme_file: String,
            #[serde(skip_serializing_if = "String::is_empty")]
            video_preset: String,
            performance_boost: bool = true,
            vkbasalt: bool,
            vkbasalt_sharpness: u32 = DEFAULT_VKBASALT_SHARPNESS,
            vkbasalt_antialiasing: bool = true,
            game_mode: bool,
            save_power_in_background: bool,
            compress_roblox: bool,
            fastest_power_plan: bool,
            custom_ui: bool,
            custom_ui_sign_in: bool,
            custom_ui_sidebar_collapsed: bool,
            custom_ui_large_cards: bool,
            #[serde(skip_serializing_if = "String::is_empty")]
            custom_ui_page: String,
        }
        unsaved {
            maintenance_result: String,
            last_report: String,
            transfer_name: String,
            transfer_done: u64,
            transfer_size: u64,
            theme_video: String,
            video_presets: Vec<String>,
            wallpaper_accent: String,
            page_position: f64,
            video_theme_problem: String,
            available_languages: Vec<String>,
            available_runners: Vec<String>,
            available_prefixes: Vec<String>,
            available_gpus: Vec<String>,
            darwin_base_installed: bool,
            newer_darwin_base: String,
            newer_xylarblox_rosemary: String,
            available_studio_runners: Vec<String>,
            roblox_settings: RobloxSettings,
            server_history: ServerHistory,
            signed_in: bool,
            signed_in_on_android: bool,
            microphone_in_use: bool,
            refused_hosts: Vec<String>,
            roblox_people: RobloxPeople,
            roblox_people_problem: String,
            roblox_menu_open: bool,
            available_update: String,
            update_status: String,
            vr_status: String,
            first_launch: bool,
            roblox_version: String,
            android_engine_version: String,
            android_update_status: String,
            android_update_ready: bool,
            studio_version: String,
            selected_client: Client = Client::default(),
            launch_problem_client: Client = Client::default(),
            launch_problem_after_opening: bool,
            accounts_playing_beside: Vec<String>,
            next_account: String,
            busy: bool,
            task_can_be_cancelled: bool,
            task_description: String,
            task_progress: f64,
            error_message: String,
            launch_problem: String,
            player_running: bool,
            studio_running: bool,
            player_graphics_started: bool,
            studio_graphics_started: bool,
            current_place: u64,
            player_stopping: bool,
            studio_stopping: bool,
            roblox_installed: bool,
            studio_installed: bool,
            rosemary_installed: bool,
        }
        read_only {
            running: bool,
            can_play: bool,
            can_open_studio: bool,
        }
        internal {
            pending_save: RefCell<Option<glib::SourceId>>,
            log: RefCell<String>,
        }
    }

    #[glib::object_subclass]
    impl ObjectSubclass for AppState {
        const NAME: &'static str = "XylarBloxAppState";
        type Type = super::AppState;
    }

    #[glib::derived_properties]
    impl ObjectImpl for AppState {
        fn signals() -> &'static [Signal] {
            static SIGNALS: OnceLock<Vec<Signal>> = OnceLock::new();
            SIGNALS.get_or_init(|| {
                vec![
                    Signal::builder(LOG_CLEARED).build(),
                    Signal::builder(LOG_APPENDED)
                        .param_types([String::static_type()])
                        .build(),
                ]
            })
        }
    }
}

glib::wrapper! {
    pub struct AppState(ObjectSubclass<imp::AppState>);
}

impl AppState {
    pub fn supports_even_frames(&self) -> bool {
        self.android_graphics() == AndroidGraphics::Vulkan
            && self.android_frame_pacing() == AndroidFramePacing::Automatic
    }

    pub fn load() -> Self {
        let LoadedSettings {
            mut settings,
            file_existed,
            problem,
            save_repaired_settings,
        } = read_saved_settings();
        use_language(&settings.language);
        #[cfg(target_os = "linux")]
        let migrated_runtime = settings.runtime != Runtime::Yx;
        #[cfg(not(target_os = "linux"))]
        let migrated_runtime = false;
        #[cfg(target_os = "linux")]
        {
            settings.runtime = Runtime::Yx;
        }
        settings.vr_render_scale = settings
            .vr_render_scale
            .clamp(*VR_RENDER_SCALE_RANGE.start(), *VR_RENDER_SCALE_RANGE.end());

        let state: Self = glib::Object::builder()
            .property("available-languages", language_names())
            .property("available-runners", vec![XYLARBLOX_RUNNER.to_owned()])
            .property(
                "available-prefixes",
                vec![
                    XYLARBLOX_PREFIX.to_owned(),
                    ROSEMARY_DEFAULT_PREFIX.to_owned(),
                ],
            )
            .property("available-gpus", gpus_until_listed(&settings.gpu))
            .property("first-launch", !file_existed)
            .build();
        settings.apply_to(state.imp());

        state.connect_notify_local(None, |state, property| {
            if SavedSettings::FIELDS.contains(&property.name().replace('-', "_").as_str()) {
                state.schedule_save();
            }
        });
        state.follow_properties(&["available-runners"], Self::offer_runners_to_studio);
        state.follow_properties(&PROPERTIES_THAT_DECIDE_CAN_PLAY, Self::update_can_play);

        if state.first_launch() || save_repaired_settings || migrated_runtime {
            state.schedule_save();
        }

        if let Some(problem) = problem {
            let state = state.clone();
            glib::idle_add_local_once(move || state.report_error(&problem));
        }

        state
    }

    pub fn connect_properties_notify(
        &self,
        properties: &[&str],
        handler: impl Fn(&Self) + 'static,
    ) -> Vec<glib::SignalHandlerId> {
        let handler = Rc::new(handler);
        properties
            .iter()
            .map(|property| {
                let handler = handler.clone();
                self.connect_notify_local(Some(property), move |state, _| handler(state))
            })
            .collect()
    }

    fn offer_runners_to_studio(&self) {
        let runners = std::iter::once(SAME_RUNNER_AS_PLAYER.to_owned())
            .chain(self.available_runners())
            .collect::<Vec<_>>();
        self.set_available_studio_runners(runners);
    }

    pub fn follow_properties(&self, properties: &[&str], handler: impl Fn(&Self) + 'static) {
        handler(self);
        self.connect_properties_notify(properties, handler);
    }

    pub fn transfer_fraction(&self) -> f64 {
        match self.transfer_size() {
            0 => 0.0,
            size => (self.transfer_done() as f64 / size as f64).min(1.0),
        }
    }

    pub fn show_transfer(&self, name: &str, done: u64, size: u64) {
        if self.transfer_name() != name {
            self.set_transfer_name(name);
        }
        self.set_transfer_size(size);
        self.set_transfer_done(done);
    }

    pub fn reset_custom_ui(&self) {
        let defaults = SavedSettings::default();
        self.set_custom_ui(defaults.custom_ui);
        self.set_custom_ui_sign_in(defaults.custom_ui_sign_in);
        self.set_custom_ui_sidebar_collapsed(defaults.custom_ui_sidebar_collapsed);
        self.set_custom_ui_large_cards(defaults.custom_ui_large_cards);
        self.set_custom_ui_page(defaults.custom_ui_page);
    }

    pub fn report_error(&self, message: &str) {
        eprintln!("{message}");
        self.set_error_message(message);
    }

    #[cfg(target_os = "linux")]
    pub fn report_launch_problem(&self, problem: &str) {
        eprintln!("{problem}");
        self.set_launch_problem(problem);
    }

    pub fn log(&self) -> String {
        self.imp().log.borrow().clone()
    }

    pub fn clear_log(&self) {
        self.imp().log.borrow_mut().clear();
        self.emit_by_name::<()>(LOG_CLEARED, &[]);
    }

    pub fn append_log(&self, text: &str) {
        {
            let mut log = self.imp().log.borrow_mut();
            log.push_str(text);
            if log.len() > LONGEST_LOG {
                drop_oldest_lines(&mut log, LONGEST_LOG / 2);
            }
        }
        self.emit_by_name::<()>(LOG_APPENDED, &[&text]);
    }

    pub fn connect_log_cleared(&self, handler: impl Fn(&Self) + 'static) -> glib::SignalHandlerId {
        self.connect_local(LOG_CLEARED, false, move |values| {
            let state = values[0]
                .get::<Self>()
                .expect("signal is emitted by AppState");
            handler(&state);
            None
        })
    }

    pub fn connect_log_appended(
        &self,
        handler: impl Fn(&Self, &str) + 'static,
    ) -> glib::SignalHandlerId {
        self.connect_local(LOG_APPENDED, false, move |values| {
            let state = values[0]
                .get::<Self>()
                .expect("signal is emitted by AppState");
            let text = values[1].get::<&str>().expect("log-appended carries text");
            handler(&state, text);
            None
        })
    }

    #[cfg(target_os = "linux")]
    pub fn snapshot(&self) -> SavedSettings {
        SavedSettings::of(self.imp())
    }

    #[cfg(target_os = "linux")]
    pub fn replace_before_exit(&self, settings: SavedSettings) {
        if let Some(pending) = self.imp().pending_save.take() {
            pending.remove();
        }
        settings.apply_to(self.imp());
    }

    pub fn save_pending_changes(&self) {
        if let Some(pending_save) = self.imp().pending_save.take() {
            pending_save.remove();
            self.save();
        }
    }

    pub fn is_installed(&self, client: Client) -> bool {
        match client {
            Client::Player => self.roblox_installed(),
            Client::Studio => self.studio_installed(),
        }
    }

    pub fn version_of(&self, client: Client) -> String {
        match client {
            Client::Player => self.roblox_version(),
            Client::Studio => self.studio_version(),
        }
    }

    pub fn can_start(&self, client: Client) -> bool {
        match client {
            Client::Player => self.can_play(),
            Client::Studio => self.can_open_studio(),
        }
    }

    pub fn is_running(&self, client: Client) -> bool {
        match client {
            Client::Player => self.player_running(),
            Client::Studio => self.studio_running(),
        }
    }

    pub fn is_stopping(&self, client: Client) -> bool {
        match client {
            Client::Player => self.player_stopping(),
            Client::Studio => self.studio_stopping(),
        }
    }

    pub fn has_graphics_started(&self, client: Client) -> bool {
        match client {
            Client::Player => self.player_graphics_started(),
            Client::Studio => self.studio_graphics_started(),
        }
    }

    pub fn set_client_running(&self, client: Client, running: bool) {
        match client {
            Client::Player => self.set_player_running(running),
            Client::Studio => self.set_studio_running(running),
        }
        self.imp()
            .running
            .replace(self.player_running() || self.studio_running());
        self.notify_running();
    }

    pub fn set_client_stopping(&self, client: Client, stopping: bool) {
        match client {
            Client::Player => self.set_player_stopping(stopping),
            Client::Studio => self.set_studio_stopping(stopping),
        }
    }

    pub fn set_client_graphics_started(&self, client: Client, started: bool) {
        match client {
            Client::Player => self.set_player_graphics_started(started),
            Client::Studio => self.set_studio_graphics_started(started),
        }
    }

    pub fn opening_client(&self) -> Option<Client> {
        Client::ALL.into_iter().find(|&client| {
            self.is_running(client)
                && !self.has_graphics_started(client)
                && !self.is_stopping(client)
        })
    }

    fn update_can_play(&self) {
        let runner_will_be_installed_on_play = self.runner() == XYLARBLOX_RUNNER;
        let runner_is_ready = self.rosemary_installed() || runner_will_be_installed_on_play;

        let independent_runtime = self.runtime() == Runtime::Android;
        #[cfg(target_os = "linux")]
        let independent_runtime = independent_runtime || self.runtime() == Runtime::Yx;
        let can_play = self.roblox_installed() && (runner_is_ready || independent_runtime);
        let could_play = self.imp().can_play.replace(can_play);
        if could_play != can_play {
            self.notify_can_play();
        }

        let can_open_studio = self.studio_installed()
            && runner_is_ready
            && !(cfg!(target_os = "linux") && self.runtime() == Runtime::Yx);
        let could_open_studio = self.imp().can_open_studio.replace(can_open_studio);
        if could_open_studio != can_open_studio {
            self.notify_can_open_studio();
        }
    }

    fn schedule_save(&self) {
        if let Some(previous_save) = self.imp().pending_save.take() {
            previous_save.remove();
        }

        let state = self.clone();
        let pending_save = glib::timeout_add_local_once(SAVE_DELAY_AFTER_LAST_CHANGE, move || {
            state.imp().pending_save.take();
            state.save();
        });

        self.imp().pending_save.replace(Some(pending_save));
    }

    fn save(&self) {
        if let Err(error) = write_saved_settings(&SavedSettings::of(self.imp())) {
            eprintln!(
                "Failed to save settings to {}: {error}",
                settings_path().display()
            );
        }
    }
}

fn drop_oldest_lines(log: &mut String, kept_length: usize) {
    let earliest_kept = log.len().saturating_sub(kept_length);
    let first_kept_line = log.as_bytes()[earliest_kept..]
        .iter()
        .position(|&byte| byte == b'\n')
        .map_or(log.len(), |line_end| earliest_kept + line_end + 1);
    log.drain(..first_kept_line);
}

fn gpus_until_listed(saved_gpu: &str) -> Vec<String> {
    let mut gpus = vec![AUTOMATIC_GPU.to_owned()];
    if saved_gpu != AUTOMATIC_GPU {
        gpus.push(saved_gpu.to_owned());
    }
    gpus
}

pub fn settings_path() -> PathBuf {
    glib::user_config_dir()
        .join("xylarblox")
        .join("config.toml")
}

enum SettingsProblem {
    Unparsable,
    InvalidValues(Vec<String>),
}

fn parse_settings(contents: &str) -> (SavedSettings, Option<SettingsProblem>) {
    let Ok(table) = toml::from_str::<toml::Table>(contents) else {
        return (SavedSettings::default(), Some(SettingsProblem::Unparsable));
    };
    let table = hidden_title_bar_as_hidden_menu_bar(table);
    let table = forced_opengl_as_renderer(table);
    let table = studio_copies_players_launch_options(table);
    if let Ok(settings) = table.clone().try_into::<SavedSettings>() {
        return (settings, None);
    }

    let (readable, unreadable): (toml::Table, toml::Table) =
        table.into_iter().partition(|(name, value)| {
            toml::Table::from_iter([(name.clone(), value.clone())])
                .try_into::<SavedSettings>()
                .is_ok()
        });
    let settings = readable.try_into().unwrap_or_default();
    let names = unreadable.keys().cloned().collect();
    (settings, Some(SettingsProblem::InvalidValues(names)))
}

fn hidden_title_bar_as_hidden_menu_bar(mut table: toml::Table) -> toml::Table {
    let title_bar_is_hidden =
        table.get("title_bar").and_then(toml::Value::as_str) == Some("hidden");
    if title_bar_is_hidden {
        table.insert("title_bar".to_owned(), "system".into());
        table.insert("show_menu_bar".to_owned(), false.into());
    }
    table
}

fn forced_opengl_as_renderer(mut table: toml::Table) -> toml::Table {
    let opengl_was_forced = table
        .remove("force_opengl")
        .is_some_and(|forced| forced.as_bool() == Some(true));
    if opengl_was_forced && !table.contains_key("renderer") {
        table.insert("renderer".to_owned(), "opengl".into());
    }
    table
}

fn studio_copies_players_launch_options(mut table: toml::Table) -> toml::Table {
    let studio_and_player_options = [
        ("studio_environment_variables", "environment_variables"),
        ("studio_launch_wrapper", "launch_wrapper"),
    ];
    for (studio_option, player_option) in studio_and_player_options {
        if !table.contains_key(studio_option)
            && let Some(players) = table.get(player_option).cloned()
        {
            table.insert(studio_option.to_owned(), players);
        }
    }
    table
}

struct LoadedSettings {
    settings: SavedSettings,
    file_existed: bool,
    problem: Option<String>,
    save_repaired_settings: bool,
}

impl SettingsProblem {
    fn explanation(&self, kept_copy: Option<&Path>) -> String {
        let what_happened = match self {
            Self::Unparsable => {
                tr("Your settings file was unreadable, so everything starts from the defaults.")
                    .to_owned()
            }
            Self::InvalidValues(names) => tr_format!(
                "These settings had unknown values and went back to their defaults: {names}.",
                names = names.join(", ")
            ),
        };
        match kept_copy {
            Some(copy) => tr_format!(
                "{what_happened} The old file is kept at {path}.",
                path = copy.display(),
                what_happened = what_happened
            ),
            None => what_happened,
        }
    }
}

fn settings_in(contents: Vec<u8>) -> (SavedSettings, Option<SettingsProblem>) {
    match String::from_utf8(contents) {
        Ok(contents) => parse_settings(&contents),
        Err(_) => (SavedSettings::default(), Some(SettingsProblem::Unparsable)),
    }
}

fn explanation_of_unopened_settings(
    path: &Path,
    error: &std::io::Error,
    kept_at: Option<&Path>,
) -> String {
    let what_happened = tr_format!(
        "{path} couldn't be opened ({error}), so everything starts from the defaults.",
        path = path.display(),
        error = error
    );
    match kept_at {
        Some(kept_at) => tr_format!(
            "{what_happened} The old file is kept at {path}.",
            path = kept_at.display(),
            what_happened = what_happened
        ),
        None => what_happened,
    }
}

fn set_aside_unopened_settings(path: &Path) -> Option<PathBuf> {
    let kept_at = path_for_damaged_settings(path);
    match fs::rename(path, &kept_at) {
        Ok(()) => Some(kept_at),
        Err(error) => {
            eprintln!("Couldn't set {} aside: {error}", path.display());
            None
        }
    }
}

fn path_for_damaged_settings(path: &Path) -> PathBuf {
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs());
    path.with_extension(format!("toml.damaged-{seconds}"))
}

fn keep_copy_of_damaged_settings(path: &Path) -> Option<PathBuf> {
    let copy = path_for_damaged_settings(path);
    match fs::copy(path, &copy) {
        Ok(_) => Some(copy),
        Err(error) => {
            eprintln!("Couldn't keep a copy of {}: {error}", path.display());
            None
        }
    }
}

pub fn saved_theme() -> Theme {
    fs::read_to_string(settings_path())
        .map(|settings| theme_in(&settings))
        .unwrap_or_default()
}

fn theme_in(settings: &str) -> Theme {
    toml::from_str::<toml::Table>(settings)
        .ok()
        .and_then(|mut settings| settings.remove("theme"))
        .and_then(|theme| theme.try_into().ok())
        .unwrap_or_default()
}

fn read_saved_settings() -> LoadedSettings {
    let path = settings_path();

    let contents = match fs::read(&path) {
        Ok(contents) => contents,
        Err(error) if error.kind() == ErrorKind::NotFound => {
            return LoadedSettings {
                settings: SavedSettings::default(),
                file_existed: false,
                problem: None,
                save_repaired_settings: false,
            };
        }
        Err(error) => {
            return LoadedSettings {
                settings: SavedSettings::default(),
                file_existed: true,
                problem: Some(explanation_of_unopened_settings(
                    &path,
                    &error,
                    set_aside_unopened_settings(&path).as_deref(),
                )),
                save_repaired_settings: false,
            };
        }
    };

    let (settings, problem) = settings_in(contents);
    let kept_copy = problem
        .as_ref()
        .and_then(|_| keep_copy_of_damaged_settings(&path));
    let problem = problem.map(|problem| problem.explanation(kept_copy.as_deref()));
    LoadedSettings {
        settings,
        file_existed: true,
        problem,
        save_repaired_settings: kept_copy.is_some(),
    }
}

fn write_saved_settings(settings: &SavedSettings) -> Result<(), Box<dyn Error>> {
    let path = settings_path();
    let unfinished_path = path.with_extension("toml.partial");

    if let Some(directory) = path.parent() {
        fs::create_dir_all(directory)?;
    }
    fs::write(&unfinished_path, toml::to_string_pretty(settings)?)?;
    fs::rename(&unfinished_path, &path)?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(target_os = "linux")]
    #[test]
    fn yx_does_not_offer_studio_through_rosemary() {
        let state: AppState = glib::Object::new();
        state.set_studio_installed(true);
        state.set_rosemary_installed(true);
        state.set_runtime(Runtime::Yx);
        state.update_can_play();
        assert!(!state.can_open_studio());

        state.set_runtime(Runtime::Rosemary);
        state.update_can_play();
        assert!(state.can_open_studio());
    }

    #[test]
    fn dropping_old_log_lines_keeps_only_whole_recent_ones() {
        let mut log = "old €uro\nmiddle\nnewest\n".to_owned();
        drop_oldest_lines(&mut log, 10);
        assert_eq!(log, "newest\n");

        let mut splits_a_character = "€€€\nkept\n".to_owned();
        drop_oldest_lines(&mut splits_a_character, 8);
        assert_eq!(splits_a_character, "kept\n");

        let mut one_long_line = "x".repeat(100);
        drop_oldest_lines(&mut one_long_line, 10);
        assert_eq!(one_long_line, "");
    }

    #[test]
    fn reads_a_valid_settings_file() {
        let (settings, problem) =
            parse_settings("runner = \"Butter\"\nmangohud = true\nrenderer = \"opengl\"\n");
        assert!(problem.is_none());
        assert_eq!(settings.runner, "Butter");
        assert!(settings.mangohud);
        assert_eq!(settings.renderer, Renderer::OpenGl);
    }

    #[test]
    fn settings_that_are_not_text_count_as_damaged() {
        let (settings, problem) = settings_in(b"runner = \"\xff\"\n".to_vec());
        assert!(matches!(problem, Some(SettingsProblem::Unparsable)));
        assert_eq!(settings.runner, XYLARBLOX_RUNNER);
    }

    #[test]
    fn settings_that_cannot_be_opened_are_set_aside_instead_of_overwritten() {
        let directory =
            std::env::temp_dir().join(format!("xylarblox-unopened-{}", std::process::id()));
        fs::create_dir_all(&directory).unwrap();
        let path = directory.join("config.toml");
        fs::write(&path, "runner = \"Butter\"\n").unwrap();

        let kept_at = set_aside_unopened_settings(&path).unwrap();

        assert!(!path.exists());
        assert_eq!(
            fs::read_to_string(&kept_at).unwrap(),
            "runner = \"Butter\"\n"
        );
        let explanation = explanation_of_unopened_settings(
            &path,
            &ErrorKind::PermissionDenied.into(),
            Some(&kept_at),
        );
        assert!(explanation.contains(&kept_at.display().to_string()));
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn android_customization_survives_reload_without_changing_old_profiles() {
        let (mut settings, issue) = parse_settings("android_gamepad = true");
        assert!(issue.is_none());
        assert_eq!(
            (settings.android_width, settings.android_height),
            (1280, 720)
        );
        assert_eq!(
            (settings.android_density, settings.android_wheel_speed),
            (100, 100)
        );
        assert!(!settings.android_custom_size && !settings.android_custom_density);
        assert!(!settings.android_auto_gamemode && !settings.android_gl_vsync);
        settings.android_custom_size = true;
        settings.android_width = 5120;
        settings.android_reverse_scroll = true;
        settings.android_worker_nice = 3;
        let (loaded, issue) = parse_settings(&toml::to_string_pretty(&settings).unwrap());
        assert!(issue.is_none());
        assert!(loaded.android_custom_size && loaded.android_reverse_scroll);
        assert_eq!(
            (loaded.android_width, loaded.android_worker_nice),
            (5120, 3)
        );
    }

    #[test]
    fn settings_default_to_runtime_presentation() {
        let settings = SavedSettings::default();
        assert_eq!(settings.presentation_mode, PresentationMode::Default);
        assert_eq!(settings.opengl_swap_interval, SwapInterval::Default);
    }

    #[test]
    fn saved_default_presentation_survives_reload() {
        let (settings, problem) =
            parse_settings("presentation_mode = \"default\"\nopengl_swap_interval = \"default\"\n");
        assert!(problem.is_none());
        assert_eq!(settings.presentation_mode, PresentationMode::Default);
        assert_eq!(settings.opengl_swap_interval, SwapInterval::Default);
    }

    #[test]
    fn missing_settings_get_their_defaults() {
        let (settings, problem) = parse_settings("mangohud = true\n");
        assert!(problem.is_none());
        assert_eq!(settings.runner, XYLARBLOX_RUNNER);
        assert_eq!(settings.prefix, XYLARBLOX_PREFIX);
        assert!(!settings.discord_rich_presence);
        assert_eq!(
            settings.discord_activity_name,
            DiscordActivityName::XylarBlox
        );
        assert_eq!(settings.app_font, AppFont::FromTheme);
        assert!(!settings.isolate_files);
        assert!(!settings.isolate_desktop);
        assert!(!settings.block_voice_chat);
        assert!(!settings.forbid_core_dumps);
        assert!(settings.blocked_hosts.is_empty());
        assert!(!settings.lock_data_folders);
        assert!(!settings.confirm_links);
        assert!(!settings.skip_server_history);
        assert!(!settings.clear_traces_after_playing);
        assert!(!settings.sign_out_after_playing);
        assert!(settings.vr_mirror);
        assert!(settings.show_menu_bar);
        assert_eq!(settings.vr_render_scale, DEFAULT_VR_RENDER_SCALE);
        assert!(settings.custom_mods);
        assert!(settings.show_playtime);
        assert!(settings.ctrl_for_edit_shortcuts);
    }

    #[test]
    fn ctrl_shortcuts_turn_on_for_settings_saved_with_the_old_default() {
        let (settings, problem) = parse_settings("ctrl_for_edit_shortcuts = false\n");
        assert!(problem.is_none());
        assert!(settings.ctrl_for_edit_shortcuts);

        let (settings, problem) = parse_settings("ctrl_edit_shortcuts = false\n");
        assert!(problem.is_none());
        assert!(!settings.ctrl_for_edit_shortcuts);
    }

    #[test]
    fn keeps_the_settings_it_understands_when_one_value_is_unknown() {
        let (settings, problem) =
            parse_settings("runner = \"Butter\"\nmangohud = true\nrenderer = \"vulkan\"\n");
        assert_eq!(settings.runner, "Butter");
        assert!(settings.mangohud);
        assert_eq!(settings.renderer, Renderer::default());
        assert!(
            matches!(problem, Some(SettingsProblem::InvalidValues(names)) if names == ["renderer"])
        );
    }

    #[test]
    fn falls_back_to_defaults_when_the_file_is_not_toml() {
        let (settings, problem) = parse_settings("this is = = not toml");
        assert!(matches!(problem, Some(SettingsProblem::Unparsable)));
        assert_eq!(settings.runner, XYLARBLOX_RUNNER);
        assert!(!settings.mangohud);
    }

    #[test]
    fn a_hidden_title_bar_becomes_a_system_title_bar_without_menus() {
        let (settings, problem) = parse_settings("title_bar = \"hidden\"\n");
        assert!(problem.is_none());
        assert_eq!(settings.title_bar, TitleBar::System);
        assert!(!settings.show_menu_bar);
    }

    #[test]
    fn studio_starts_with_the_players_launch_options() {
        let (settings, problem) = parse_settings(
            "launch_wrapper = \"gamemoderun\"\n\
             [[environment_variables]]\nname = \"A\"\nvalue = \"1\"\nenabled = true\n",
        );
        assert!(problem.is_none());
        assert_eq!(settings.studio_runner, SAME_RUNNER_AS_PLAYER);
        assert_eq!(settings.studio_launch_wrapper, "gamemoderun");
        assert_eq!(settings.studio_environment_variables.0[0].name, "A");
        assert!(settings.studio_fast_flags.0.is_empty());
    }

    #[test]
    fn studio_keeps_its_own_launch_options_once_saved() {
        let (settings, problem) = parse_settings(
            "launch_wrapper = \"gamemoderun\"\nstudio_launch_wrapper = \"\"\n\
             studio_runner = \"XylarBlox\"\nstudio_environment_variables = []\n",
        );
        assert!(problem.is_none());
        assert_eq!(settings.studio_runner, XYLARBLOX_RUNNER);
        assert_eq!(settings.studio_launch_wrapper, "");
        assert!(settings.studio_environment_variables.0.is_empty());
    }

    #[test]
    fn forced_opengl_becomes_the_opengl_renderer() {
        let (settings, problem) = parse_settings("force_opengl = true\n");
        assert!(problem.is_none());
        assert_eq!(settings.renderer, Renderer::OpenGl);

        let (settings, _) = parse_settings("force_opengl = true\nrenderer = \"metal\"\n");
        assert_eq!(settings.renderer, Renderer::Automatic);
    }

    #[test]
    fn the_old_default_renderer_becomes_automatic() {
        let (settings, problem) = parse_settings("renderer = \"metal\"\n");
        assert!(problem.is_none());
        assert_eq!(settings.renderer, Renderer::Automatic);

        let (settings, problem) = parse_settings("renderer = \"metal_through_vulkan\"\n");
        assert!(problem.is_none());
        assert_eq!(settings.renderer, Renderer::Metal);
    }

    #[test]
    fn saving_and_loading_keeps_every_setting() {
        let settings = SavedSettings {
            runner: "Butter".to_owned(),
            launch_wrapper: "gamemoderun".to_owned(),
            discord_activity_name: DiscordActivityName::Roblox,
            ..SavedSettings::default()
        };
        let (loaded, problem) = parse_settings(&toml::to_string_pretty(&settings).unwrap());
        assert!(problem.is_none());
        assert_eq!(loaded.runner, "Butter");
        assert_eq!(loaded.studio_launch_wrapper, "");
        assert_eq!(loaded.discord_activity_name, DiscordActivityName::Roblox);
    }

    #[test]
    fn the_saved_theme_is_known_before_everything_else_is_loaded() {
        assert_eq!(
            theme_in("gpu = \"x\"\ntheme = \"son_goku\""),
            Theme::SonGoku
        );
        assert_eq!(theme_in("theme = \"unknown\""), Theme::default());
        assert_eq!(theme_in("not settings"), Theme::default());
    }

    #[test]
    fn ignores_settings_it_does_not_know_about() {
        let (settings, problem) =
            parse_settings("mangohud = true\nsetting_from_a_newer_xylarblox = 1\n");
        assert!(problem.is_none());
        assert!(settings.mangohud);
    }
}
