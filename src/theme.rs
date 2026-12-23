use gtk::glib;
use serde::{Deserialize, Serialize};

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, glib::Enum, Serialize, Deserialize)]
#[enum_type(name = "XylarBloxTheme")]
pub enum Theme {
    #[default]
    #[serde(rename = "monochrome", alias = "adwaita", alias = "grid")]
    Monochrome,
    #[serde(rename = "mac_tahoe")]
    MacTahoe,
    #[serde(rename = "noctalia")]
    Noctalia,
}

impl Theme {
    pub fn label(self) -> &'static str {
        match self {
            Self::Monochrome => "Monochrome",
            Self::MacTahoe => "Mac Tahoe",
            Self::Noctalia => "Noctalia",
        }
    }
}

pub struct ThemeProvider {
    css: gtk::CssProvider,
    selected: std::cell::Cell<Theme>,
}

pub fn install() -> std::rc::Rc<ThemeProvider> {
    let provider = std::rc::Rc::new(ThemeProvider {
        css: gtk::CssProvider::new(),
        selected: std::cell::Cell::new(Theme::default()),
    });
    if let Some(display) = gtk::gdk::Display::default() {
        gtk::style_context_add_provider_for_display(
            &display,
            &provider.css,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
    if let Some(settings) = gtk::Settings::default() {
        let weak = std::rc::Rc::downgrade(&provider);
        settings.connect_gtk_enable_animations_notify(move |_| {
            if let Some(provider) = weak.upgrade() {
                apply(&provider, provider.selected.get());
            }
        });
    }
    provider
}

pub fn apply(provider: &ThemeProvider, theme: Theme) {
    provider.selected.set(theme);
    adw::StyleManager::default().set_color_scheme(if theme == Theme::MacTahoe {
        adw::ColorScheme::ForceLight
    } else {
        adw::ColorScheme::ForceDark
    });
    let mut css = include_str!("styles/monochrome.css").to_owned();
    if theme == Theme::MacTahoe {
        css.push_str(include_str!("styles/mac_tahoe.css"));
    }
    if theme == Theme::Noctalia {
        css.push_str(include_str!("styles/noctalia.css"));
    }
    css.push_str(include_str!("styles/play_hover.css"));
    if gtk::Settings::default().is_some_and(|s| !s.is_gtk_enable_animations()) {
        css.push_str(
            "* { transition: none; animation: none; }
             .client-surface button.play-launch.pill:not(.flat):not(.link):not(.tab),
             .client-surface button.play-launch.pill label,
             .client-surface button.play-launch.pill image { transition: none; }",
        );
    }
    css.push_str(include_str!("styles/window_controls.css"));
    provider.css.load_from_string(&css);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn themes_preserve_legacy_preferences_and_roundtrip() {
        for name in ["monochrome", "grid", "adwaita"] {
            assert_eq!(
                serde_json::from_str::<Theme>(&format!("\"{name}\"")).unwrap(),
                Theme::Monochrome
            );
        }
        for theme in [Theme::Monochrome, Theme::MacTahoe, Theme::Noctalia] {
            assert_eq!(
                serde_json::from_str::<Theme>(&serde_json::to_string(&theme).unwrap()).unwrap(),
                theme
            );
        }
    }
}
