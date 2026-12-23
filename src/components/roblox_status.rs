use crate::state::{AppState, Client};

pub const PROPERTIES_THAT_DECIDE_STATUS: [&str; 11] = [
    "busy",
    "running",
    "running-client",
    "selected-client",
    "roblox-graphics-started",
    "task-description",
    "task-progress",
    "roblox-installed",
    "roblox-version",
    "studio-installed",
    "studio-version",
];

const XYLARBLOX_VERSION: &str = env!("CARGO_PKG_VERSION");

pub fn status_text(state: &AppState, client: Client) -> String {
    #[cfg(not(target_os = "linux"))]
    if !state.busy() {
        return if state.is_running(client) {
            format!("{} is running", client.name())
        } else {
            format!("Open the installed {} application", client.name())
        };
    }
    let is_opening = state.is_running(client) && !state.roblox_graphics_started();

    if state.busy() {
        let desc = state.task_description();
        let desc = if desc.is_empty() {
            "Starting…"
        } else {
            &desc
        };
        let percent = (state.task_progress() * 100.0).round();
        if percent > 0.0 {
            format!("{} ({percent}%)", desc)
        } else {
            format!("{}…", desc)
        }
    } else if is_opening {
        format!("Opening {}…", client.name())
    } else if state.is_installed(client) {
        format!(
            "{} {} • XylarBlox {}",
            client.name(),
            state.version_of(client),
            XYLARBLOX_VERSION
        )
    } else {
        format!("{} isn't installed", client.name())
    }
}
