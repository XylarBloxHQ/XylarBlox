#![cfg_attr(windows, windows_subsystem = "windows")]

mod fps;
mod platform;
#[cfg(any(windows, test))]
mod process;
mod shell;
mod theme;
const APP_ID: &str = "org.xylarblox.XylarBlox";
#[cfg(target_os = "linux")]
mod backend;
#[cfg(any(target_os = "windows", target_os = "macos"))]
#[path = "backend/native.rs"]
mod backend;
#[cfg(target_os = "linux")]
mod command_line;
mod components;
#[path = "backend/roblox_settings/document.rs"]
mod document;
#[cfg(target_os = "linux")]
mod linux_app;
#[cfg(any(target_os = "windows", target_os = "macos"))]
mod native;
mod pages;
#[path = "backend/roblox_settings/file.rs"]
mod settings_file;
mod smoke;
mod state;
mod utils;
#[cfg(target_os = "linux")]
mod xylarblox;

fn main() -> gtk::glib::ExitCode {
    #[cfg(target_os = "linux")]
    return linux_app::run();

    #[cfg(any(target_os = "windows", target_os = "macos"))]
    return native::run();
}
