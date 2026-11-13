pub mod accounts;
pub mod client;
pub mod core;
pub mod diagnostics;
pub mod fastflags;
pub mod instances;
pub mod json;
pub mod net;
pub mod performance;
pub mod platform;
pub mod roblox;
pub mod runtime;
#[cfg(feature = "desktop")]
pub mod ui;
pub mod updater;

pub type Result<T> = std::result::Result<T, String>;
