use super::bound_rows::switch_row;
use crate::state::AppState;
use adw::prelude::*;

#[cfg(target_os = "linux")]
const BOOST_SUBTITLE: &str = "Keeps Roblox's threads ready between frames for more FPS. Uses more CPU, so turn it off to save battery";
#[cfg(not(target_os = "linux"))]
const BOOST_SUBTITLE: &str =
    "Asks Windows to run Roblox on the fastest graphics card, unless you already chose one";

pub fn performance_group(state: &AppState) -> adw::PreferencesGroup {
    let group = adw::PreferencesGroup::builder()
        .title("Performance")
        .description("Changes apply the next time Roblox starts.")
        .build();

    let boost_row = switch_row(state, "performance-boost", "Performance boost");
    boost_row.set_subtitle(BOOST_SUBTITLE);
    group.add(&boost_row);

    let ultra_performance_row = switch_row(state, "ultra-performance", "Ultra Performance");
    ultra_performance_row.set_subtitle(
        "Much simpler graphics: lowest textures and graphics level, no grass, no antialiasing and a gray sky. Overrides conflicting FastFlags",
    );
    group.add(&ultra_performance_row);

    group
}
