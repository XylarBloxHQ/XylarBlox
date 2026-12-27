#[cfg(target_os = "linux")]
mod about;
#[cfg(target_os = "linux")]
mod account;
#[cfg(target_os = "linux")]
mod advanced;
mod bound_rows;
#[cfg(target_os = "linux")]
mod butter_access;
#[cfg(target_os = "linux")]
mod controller_access;
#[cfg(target_os = "linux")]
mod custom_flags;
#[cfg(target_os = "linux")]
mod discord_access;
#[cfg(target_os = "linux")]
mod discord_status;
#[cfg(target_os = "linux")]
mod environment_variables;
#[cfg(target_os = "linux")]
mod experimental;
#[cfg(target_os = "linux")]
mod fast_flag_allowlist;
#[cfg(target_os = "linux")]
mod fast_flags;
#[cfg(target_os = "linux")]
mod game_mode;
#[cfg(target_os = "linux")]
mod gamescope;
#[cfg(target_os = "linux")]
mod gamescope_presets;
#[cfg(target_os = "linux")]
mod general;
#[cfg(target_os = "linux")]
mod integration;
#[cfg(target_os = "linux")]
mod launch_wrapper;
#[cfg(target_os = "linux")]
mod mangohud;
#[cfg(target_os = "linux")]
mod mods;
#[cfg(any(target_os = "linux", target_os = "windows"))]
mod performance;
#[cfg(target_os = "linux")]
mod privacy;
#[cfg(target_os = "linux")]
mod resolution_row;
mod roblox_settings;
#[cfg(target_os = "linux")]
pub use roblox_settings::roblox_settings_section;
#[cfg(target_os = "linux")]
mod rosemary_options;
#[cfg(target_os = "linux")]
mod rosemary_runtime;
#[cfg(target_os = "linux")]
mod session;
#[cfg(target_os = "linux")]
mod studio;
#[cfg(target_os = "linux")]
mod support;
#[cfg(target_os = "linux")]
mod updates;
#[cfg(target_os = "linux")]
mod vr;
#[cfg(target_os = "linux")]
mod vr_access;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub use linux::settings_page;
#[cfg(not(target_os = "linux"))]
mod native;
#[cfg(not(target_os = "linux"))]
pub use native::settings_page;
