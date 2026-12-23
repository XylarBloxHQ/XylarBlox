use adw::prelude::*;
use anyhow::bail;
use gtk::glib;
use std::process::Command;

pub fn ensure_player_closed() -> anyhow::Result<()> {
    let running = if cfg!(target_os = "windows") {
        let output = Command::new("tasklist.exe")
            .args([
                "/FI",
                "IMAGENAME eq RobloxPlayerBeta.exe",
                "/FO",
                "CSV",
                "/NH",
            ])
            .output()?;
        anyhow::ensure!(
            output.status.success(),
            "Could not check running applications"
        );
        String::from_utf8_lossy(&output.stdout)
            .to_ascii_lowercase()
            .contains("\"robloxplayerbeta.exe\"")
    } else {
        let status = Command::new("pgrep")
            .args(["-x", "RobloxPlayer"])
            .status()?;
        match status.code() {
            Some(0) => true,
            Some(1) => false,
            _ => bail!("Could not check running applications"),
        }
    };
    anyhow::ensure!(!running, "Close Roblox Player before saving its settings.");
    Ok(())
}

#[cfg(target_os = "macos")]
fn prepare_bundle() {
    let Ok(executable) = std::env::current_exe() else {
        return;
    };
    let Some(macos) = executable.parent() else {
        return;
    };
    let Some(contents) = macos.parent() else {
        return;
    };
    let resources = contents.join("Resources");
    let share = resources.join("share");
    if !share.is_dir() {
        return;
    }
    let mut directories = vec![share.clone()];
    directories.extend(
        std::env::split_paths(&glib::getenv("XDG_DATA_DIRS").unwrap_or_default())
            .filter(|path| !path.as_os_str().is_empty()),
    );
    let directories = std::env::join_paths(directories).unwrap_or_default();
    let fonts = resources.join("etc/fonts");
    let schemas = share.join("glib-2.0/schemas");

    unsafe {
        let _ = glib::setenv("GTK_DATA_PREFIX", &resources, true);
        let _ = glib::setenv("XDG_DATA_DIRS", &directories, true);
        let _ = glib::setenv("GSETTINGS_BACKEND", "memory", true);
        if schemas.is_dir() {
            let _ = glib::setenv("GSETTINGS_SCHEMA_DIR", &schemas, true);
        }
        if fonts.join("fonts.conf").is_file() {
            let _ = glib::setenv("FONTCONFIG_PATH", &fonts, true);
            let _ = glib::setenv("FONTCONFIG_FILE", fonts.join("fonts.conf"), true);
        }
    }
}

pub fn run() -> glib::ExitCode {
    #[cfg(target_os = "macos")]
    prepare_bundle();
    let app = adw::Application::builder()
        .application_id(crate::APP_ID)
        .build();
    app.connect_activate(|app| {
        if let Some(window) = app.active_window() {
            window.present();
            return;
        }
        let state = crate::state::AppState::load();
        let theme_file = glib::user_config_dir().join("xylarblox/native-theme.json");
        let saved_theme = std::fs::read_to_string(crate::state::settings_path())
            .ok()
            .and_then(|text| text.parse::<toml::Table>().ok())
            .is_some_and(|table| table.contains_key("theme"));
        if !saved_theme
            && let Ok(bytes) = std::fs::read(theme_file)
            && let Ok(theme) = serde_json::from_slice::<crate::theme::Theme>(&bytes)
        {
            state.set_theme(theme);
        }
        crate::utils::register_bundled_fonts();
        crate::backend::reload_roblox_settings(&state);
        let history_file = glib::user_config_dir().join("xylarblox/server-history.json");
        if let Ok(bytes) = std::fs::read(history_file)
            && let Ok(history) = serde_json::from_slice::<crate::state::ServerHistory>(&bytes)
        {
            state.set_server_history(history);
        }
        let provider = crate::theme::install();
        state.follow_properties(&["theme"], move |state| {
            crate::theme::apply(&provider, state.theme())
        });
        let pages = adw::ViewStack::new();
        pages.add_titled_with_icon(
            &crate::pages::home::home_page(&state),
            Some("home"),
            "Home",
            "go-home-symbolic",
        );
        pages.add_titled_with_icon(
            &crate::pages::servers::servers_page(&state),
            Some("servers"),
            "Servers",
            "network-server-symbolic",
        );
        pages.add_titled_with_icon(
            &crate::pages::settings::settings_page(&state),
            Some("settings"),
            "Settings",
            "emblem-system-symbolic",
        );
        pages.connect_visible_child_notify(|pages| {
            if let Some(page) = pages.visible_child() {
                crate::shell::animate_page(&page);
            }
        });
        let toolbar = adw::ToolbarView::new();
        toolbar.add_top_bar(&crate::shell::navigation(&pages, &state));
        toolbar.set_content(Some(&pages));
        let window = adw::ApplicationWindow::builder()
            .application(app)
            .title("XylarBlox")
            .default_width(800)
            .default_height(600)
            .content(&crate::shell::surface(&toolbar, &state))
            .build();
        state.connect_error_message_notify(glib::clone!(
            #[weak]
            window,
            move |state| {
                let dialog = adw::AlertDialog::builder()
                    .heading("XylarBlox")
                    .body(state.error_message())
                    .build();
                dialog.add_response("close", "Close");
                dialog.present(Some(&window));
            }
        ));
        app.connect_shutdown(glib::clone!(
            #[strong]
            state,
            move |_| state.save_pending_changes()
        ));
        #[cfg(target_os = "windows")]
        crate::backend::initialize_performance(&state);
        crate::backend::monitor(&window, &state);
        window.present();
        crate::smoke::schedule_if_requested(app, &state);
    });
    app.run()
}
