use super::choices::FRAME_RATES;
use super::rows::saved_number;
use crate::backend;
use crate::localization::{tr, tr_format, translatable};
use crate::state::{AppState, RobloxSetting, SettingValue};
use adw::prelude::*;
use gtk::glib;
use std::cell::Cell;
use std::rc::Rc;

const SETTING: RobloxSetting = RobloxSetting::integer("FramerateCap");
const CUSTOM_LABEL: &str = translatable("Custom");
const CUSTOM_HINT: &str = translatable("Enter confirms");
const INVALID_HINT: &str = translatable("Use a whole number between 1 and 2147483647");
const MILLIHERTZ_PER_HERTZ: f64 = 1000.0;
const FRAMES_LEFT_FOR_ADAPTIVE_SYNC: i64 = 3;
const INVALID_STYLE: &str = "error";

#[derive(Clone, glib::Downgrade)]
pub struct Widgets {
    preset_row: adw::ComboRow,
    custom_row: adw::ActionRow,
    entry: gtk::Entry,
}

struct Preset {
    frame_rate: i64,
    label: String,
}

struct Progress {
    presets: Vec<Preset>,
    custom_was_picked: Cell<bool>,
    last_saved: Cell<Option<i64>>,
    is_selecting_saved_value: Cell<bool>,
}

#[derive(Debug, PartialEq, Eq)]
enum Commit {
    Nothing,
    Reject,
    Apply(i64),
}

pub fn frame_rate_rows(
    state: &AppState,
    extra_presets: &[(i64, &str)],
) -> (adw::ComboRow, adw::ActionRow) {
    let presets = presets_for(fastest_screen(), extra_presets);
    let labels: Vec<&str> = presets
        .iter()
        .map(|preset| preset.label.as_str())
        .chain([tr(CUSTOM_LABEL)])
        .collect();
    let preset_row = adw::ComboRow::builder()
        .title(tr("FPS cap"))
        .subtitle(tr(
            "Requested Player FPS. The client and presentation mode determine the achievable rate.",
        ))
        .model(&gtk::StringList::new(&labels))
        .build();

    let entry = gtk::Entry::builder()
        .placeholder_text("FPS")
        .input_purpose(gtk::InputPurpose::Digits)
        .width_chars(10)
        .xalign(1.0)
        .valign(gtk::Align::Center)
        .build();
    let custom_row = adw::ActionRow::builder()
        .title(tr("Your FPS cap"))
        .subtitle(tr(CUSTOM_HINT))
        .activatable_widget(&entry)
        .build();
    custom_row.add_suffix(&entry);

    let widgets = Widgets {
        preset_row: preset_row.clone(),
        custom_row: custom_row.clone(),
        entry: entry.clone(),
    };
    let progress = Rc::new(Progress {
        presets,
        custom_was_picked: Cell::default(),
        last_saved: Cell::default(),
        is_selecting_saved_value: Cell::default(),
    });

    state.follow_properties(
        &[
            "roblox-settings",
            "running",
            "busy",
            "runtime",
            "prefix",
            "environment-variables",
            "pending-rosemary-fps",
        ],
        glib::clone!(
            #[weak]
            widgets,
            #[strong]
            progress,
            move |state| show(state, &widgets, &progress)
        ),
    );

    preset_row.connect_selected_notify(glib::clone!(
        #[strong]
        state,
        #[weak]
        widgets,
        #[strong]
        progress,
        move |row| {
            if progress.is_selecting_saved_value.get() {
                return;
            }
            let frame_rate = progress
                .presets
                .get(row.selected() as usize)
                .map(|preset| preset.frame_rate);
            progress.custom_was_picked.set(frame_rate.is_none());
            if let Some(frame_rate) = frame_rate {
                save(&state, frame_rate);
            }
            show(&state, &widgets, &progress);
            if progress.custom_was_picked.get() {
                focus_once_the_menu_is_closed(&widgets.entry);
            }
        }
    ));

    entry.connect_changed(glib::clone!(
        #[weak]
        widgets,
        move |_| show_validity(&widgets, true)
    ));
    entry.connect_activate(glib::clone!(
        #[strong]
        state,
        #[weak]
        widgets,
        #[strong]
        progress,
        move |_| commit(&state, &widgets, &progress)
    ));
    let focus = gtk::EventControllerFocus::new();
    focus.connect_leave(glib::clone!(
        #[strong]
        state,
        #[weak]
        widgets,
        #[strong]
        progress,
        move |_| commit(&state, &widgets, &progress)
    ));
    entry.add_controller(focus);

    (preset_row, custom_row)
}

fn focus_once_the_menu_is_closed(entry: &gtk::Entry) {
    let entry = entry.downgrade();
    glib::idle_add_local_once(move || {
        if let Some(entry) = entry.upgrade() {
            entry.grab_focus();
        }
    });
}

fn is_rosemary(state: &AppState) -> bool {
    cfg!(target_os = "linux") && state.runtime() == crate::state::Runtime::Rosemary
}

fn current_frame_rate(state: &AppState) -> Option<i64> {
    #[cfg(target_os = "linux")]
    if is_rosemary(state) {
        return backend::pending_frame_rate(state)
            .or_else(|| saved_number(state, SETTING))
            .or(Some(-1));
    }
    saved_number(state, SETTING)
}

fn save(state: &AppState, fps: i64) {
    if current_frame_rate(state) != Some(fps) {
        backend::change_roblox_setting(state, SETTING, SettingValue::Integer(fps));
    }
}

fn show(state: &AppState, widgets: &Widgets, progress: &Progress) {
    let saved = current_frame_rate(state);
    let is_editable = saved.is_some() && !state.running() && !state.busy();
    widgets.preset_row.set_sensitive(is_editable);
    widgets.custom_row.set_sensitive(is_editable);

    if progress.last_saved.replace(saved) != saved {
        progress.custom_was_picked.set(false);
        widgets
            .entry
            .set_text(&custom_text(&progress.presets, saved));
    }

    let shows_custom = saved.is_some_and(|saved| {
        progress.custom_was_picked.get() || preset_position(&progress.presets, saved).is_none()
    });
    if let Some(saved) = saved {
        let position = preset_position(&progress.presets, saved)
            .filter(|_| !shows_custom)
            .unwrap_or(progress.presets.len());
        progress.is_selecting_saved_value.set(true);
        widgets.preset_row.set_selected(position as u32);
        progress.is_selecting_saved_value.set(false);
    }
    widgets
        .custom_row
        .set_visible(is_rosemary(state) || shows_custom);
}

fn commit(state: &AppState, widgets: &Widgets, progress: &Progress) {
    if state.running() || state.busy() {
        return;
    }
    let saved = current_frame_rate(state);
    let text = widgets.entry.text();
    match commit_of(&progress.presets, &text, saved) {
        Commit::Nothing => {
            if text.trim().is_empty() {
                widgets
                    .entry
                    .set_text(&custom_text(&progress.presets, saved));
            }
        }
        Commit::Reject => show_validity(widgets, false),
        Commit::Apply(frame_rate) => {
            progress.custom_was_picked.set(false);
            save(state, frame_rate);
            widgets
                .entry
                .set_text(&custom_text(&progress.presets, current_frame_rate(state)));
            show(state, widgets, progress);
        }
    }
}

fn commit_of(presets: &[Preset], text: &str, saved: Option<i64>) -> Commit {
    let text = text.trim();
    let is_untouched_custom_value =
        !custom_text(presets, saved).is_empty() && text == custom_text(presets, saved);
    if saved.is_none() || text.is_empty() || is_untouched_custom_value {
        return Commit::Nothing;
    }
    parse_frame_rate(text).map_or(Commit::Reject, Commit::Apply)
}

fn parse_frame_rate(text: &str) -> Option<i64> {
    crate::fps::positive_limit(text)
}

fn preset_position(presets: &[Preset], frame_rate: i64) -> Option<usize> {
    presets
        .iter()
        .position(|preset| preset.frame_rate == frame_rate)
}

fn custom_text(presets: &[Preset], saved: Option<i64>) -> String {
    saved
        .filter(|&saved| preset_position(presets, saved).is_none())
        .map(|saved| saved.to_string())
        .unwrap_or_default()
}

fn presets_for(screen: Option<i64>, extra_presets: &[(i64, &str)]) -> Vec<Preset> {
    let mut presets: Vec<Preset> = FRAME_RATES
        .iter()
        .chain(extra_presets)
        .map(|&(frame_rate, label)| Preset {
            frame_rate,
            label: tr(label).to_owned(),
        })
        .collect();
    let Some(screen) = screen else {
        return presets;
    };
    let below = screen - FRAMES_LEFT_FOR_ADAPTIVE_SYNC;
    for (frame_rate, label) in [
        (screen, tr_format!("Your screen ({fps})", fps = screen)),
        (below, tr_format!("Adaptive sync ({fps})", fps = below)),
    ] {
        if frame_rate > 0 && preset_position(&presets, frame_rate).is_none() {
            presets.push(Preset { frame_rate, label });
        }
    }
    presets
}

fn fastest_screen() -> Option<i64> {
    gtk::gdk::Display::default()?
        .monitors()
        .iter::<gtk::gdk::Monitor>()
        .flatten()
        .map(|monitor| (f64::from(monitor.refresh_rate()) / MILLIHERTZ_PER_HERTZ).round() as i64)
        .max()
        .filter(|&rate| rate > 0)
}

fn show_validity(widgets: &Widgets, is_valid: bool) {
    if is_valid {
        widgets.entry.remove_css_class(INVALID_STYLE);
        widgets.custom_row.set_subtitle(tr(CUSTOM_HINT));
    } else {
        widgets.entry.add_css_class(INVALID_STYLE);
        widgets.custom_row.set_subtitle(tr(INVALID_HINT));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(target_os = "linux")]
    #[test]
    fn rosemary_accepts_custom_fps_before_the_first_game_without_expert_options() {
        let state: AppState = glib::Object::new();
        assert!(!state.advanced_settings_visible());
        state.set_runtime(crate::state::Runtime::Rosemary);
        assert!(is_rosemary(&state));
        assert_eq!(current_frame_rate(&state), Some(-1));
        assert_eq!(
            commit_of(&presets_for(None, &[]), "173", current_frame_rate(&state)),
            Commit::Apply(173)
        );
        state.set_runtime(crate::state::Runtime::Android);
        assert!(!is_rosemary(&state));
        assert_eq!(current_frame_rate(&state), None);
    }

    #[test]
    fn accepts_only_positive_whole_numbers_that_fit_the_setting() {
        for (text, frame_rate) in [("1", 1), ("500", 500), ("2147483647", 2_147_483_647)] {
            assert_eq!(parse_frame_rate(text), Some(frame_rate), "{text}");
        }
        for text in [
            "",
            "0",
            "-1",
            "+60",
            "60.5",
            "1e3",
            "6 0",
            "fast",
            "2147483648",
        ] {
            assert_eq!(parse_frame_rate(text), None, "{text}");
        }
    }

    #[test]
    fn applies_what_was_typed_even_when_it_is_a_preset() {
        let presets = presets_for(None, &[]);
        assert_eq!(commit_of(&presets, " 500 ", Some(60)), Commit::Apply(500));
        assert_eq!(commit_of(&presets, "144", Some(500)), Commit::Apply(144));
        assert_eq!(commit_of(&presets, "60", Some(60)), Commit::Apply(60));
        assert_eq!(commit_of(&presets, "fast", Some(60)), Commit::Reject);
    }

    #[test]
    fn leaves_the_file_alone_when_nothing_new_was_typed() {
        let presets = presets_for(None, &[]);
        assert_eq!(commit_of(&presets, "", Some(60)), Commit::Nothing);
        assert_eq!(commit_of(&presets, "500", Some(500)), Commit::Nothing);
        assert_eq!(commit_of(&presets, "-5", Some(-5)), Commit::Nothing);
        assert_eq!(commit_of(&presets, "500", None), Commit::Nothing);
    }

    #[test]
    fn fills_the_text_box_only_for_values_outside_the_presets() {
        let presets = presets_for(None, &[]);
        assert_eq!(custom_text(&presets, Some(500)), "500");
        assert_eq!(custom_text(&presets, Some(-1)), "");
        assert_eq!(custom_text(&presets, Some(144)), "");
        assert_eq!(custom_text(&presets, None), "");
    }

    #[test]
    fn the_screen_adds_only_the_rates_that_are_missing() {
        let rates = |screen| -> Vec<i64> {
            presets_for(screen, &[])
                .iter()
                .skip(FRAME_RATES.len())
                .map(|preset| preset.frame_rate)
                .collect()
        };
        assert_eq!(rates(Some(144)), [141]);
        assert_eq!(rates(Some(170)), [170, 167]);
        assert!(rates(None).is_empty());
    }
}
