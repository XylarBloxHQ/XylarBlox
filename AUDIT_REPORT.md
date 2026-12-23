# XylarBlox technical audit

Work performed inside the requested project directory. Installed user logs and settings were excluded at the user's request.

## Diagnosis and evidence

The launcher edits Roblox's FramerateCap XML property. Its presentation settings independently control Rosemary's OpenGL swap interval or Metal/Vulkan presentation mode. The game scheduler lives in Roblox and Rosemary, outside the GTK launcher.

The inspected distributed Rosemary fork v0.5.0-xylarblox.9 clamps CADisplayLink scheduling against the reported display refresh period in crates/appkit/src/displaylink.rs. Its display lookup falls back to 60 Hz. crates/sdl3/src/lib.rs accepts the documented ROSEMARY_SCREEN_REFRESH_RATE override. The original launcher did not connect a high Player FPS selection to that scheduling input. Disabling swap synchronization alone leaves this scheduler constraint in place.

A checksum-verified Rosemary binary and a compiled Mach-O probe exercised real display-link callbacks in an isolated prefix with SDL's dummy display. The integration test used XylarBlox's settings change function, XML lookup, and launch environment construction.

| Player setting | Guest display period | Observed callbacks per second |
| --- | --- | --- |
| Default (-1) | 16.6667 ms | 60.50 |
| 120 | 8.3333 ms | 120.50 |
| 144 | 6.9444 ms | 144.50 |

Observations cover approximately two seconds per case. They measure display-link scheduling. Actual Roblox rendered FPS, GPU load, tearing and physical display behavior remain unverified. The user's particular 60 FPS session could also involve synchronization, client limits, wrappers or environment overrides. Its exact cause remains unconfirmed without session evidence.

Source references
- https://github.com/XylarBloxHQ/rosemary-fork/blob/v0.5.0-xylarblox.9/crates/appkit/src/displaylink.rs
- https://github.com/XylarBloxHQ/rosemary-fork/blob/v0.5.0-xylarblox.9/crates/sdl3/src/lib.rs
- https://github.com/XylarBloxHQ/rosemary-fork/blob/v0.5.0-xylarblox.9/docs/usage.md

## Changes

### Themes and buttons

- Removed the `Theme` enum and the saved `theme` setting. Monochrome is always applied, and existing `theme = "..."` keys are ignored as unknown settings instead of failing the load.
- Deleted the Grid backdrop module and stylesheet. `line_field_backdrop` is the window's only background.
- Removed the theme row from Settings.
- Reworked the single Monochrome stylesheet so main buttons, tabs, dialog buttons and spin buttons use white surfaces, dark text, visible hover, pressed, focus, disabled and suggested/destructive states. Every page shares the same stylesheet.
- Added CSS transitions to buttons, tabs, list rows, entries, switches, check boxes, scrollbars, popovers, cards and status dots. Switching pages fades the incoming page over 160 ms with an ease-out curve; the fade is skipped when GTK animations are disabled.
- The line-field backdrop still allocates its pixel buffer only when the widget maps and stops its timer once the intro finishes. Idle CPU measured 0.00% over five seconds on the running Linux build.
- Page construction was measured at about 3.9 ms for Home and Servers and 31 ms for Settings. A lazy-settings experiment was attempted and reverted because replacing the visible ViewStack child crashed libadwaita; the eager, stable build is kept.

### FPS, VSync and presentation

- Player caps above 60 generate the corresponding `ROSEMARY_SCREEN_REFRESH_RATE` override only in automatic refresh mode. Explicit refresh settings, inherited overrides and configured environment variables retain precedence. VR keeps its existing cadence.
- Default presentation delegates to the runtime. Explicit Immediate, FIFO, FIFO relaxed, Mailbox and OpenGL swap-interval selections remain available.
- Launch logs record the selected XML cap and effective presentation/refresh variables.

### Ultra Performance preset

- Added an opt-in `ultra_performance` setting, shown in Settings → FastFlags → Performance preset.
- When enabled, `src/backend/performance.rs` merges 13 allowlisted FastFlags over the user's flags at Player launch: texture quality override at level 1, all four CSG level-of-detail distances at 0, graphics quality locked to 1, 1x MSAA, no grass, stopped grass motion, paused voxel lighting updates and a gray sky.
- The preset wins over conflicting user flags and is recorded in `roblox.log`. It is not written into the saved FastFlags list, so turning it off restores the user's values.
- The preset applies only to the Linux Player path, the one that runs the Android client through Rosemary.
- Names and value ranges were checked against Roblox's public FastFlag allowlist and a Sober FastFlags reference. Flag names outside that allowlist are not used.

### macOS packaging

- `build/macos/dependencies.py` now walks the Mach-O dependency closure, picks libraries from the build cellar by formula and architecture, copies every non-system dylib, rewrites all dependency paths to `@executable_path/../Frameworks` or `@loader_path`, rewrites dylib IDs, and rejects mixed architectures, unresolved paths, absolute Homebrew paths and macOS versions higher than the executable's deployment target.
- `build/macos/package.py` builds the `.app`, bundles `share/glib-2.0/schemas` with a compiled `gschemas.compiled`, `share/icons/hicolor`, `etc/fonts/fonts.conf`, licenses and notices, computes `LSMinimumSystemVersion` from the real `LC_BUILD_VERSION` commands, and ad-hoc signs with native `codesign` or `rcodesign`.
- `build/macos/verify.py` re-checks an extracted ZIP: single architecture, closure completeness, install names, schemas, fonts and plist minimum version.
- `src/native.rs` sets `GTK_DATA_PREFIX`, `XDG_DATA_DIRS`, `GSETTINGS_BACKEND=memory`, `GSETTINGS_SCHEMA_DIR`, `FONTCONFIG_PATH` and `FONTCONFIG_FILE` from the bundle before GTK initializes.
- `build/macos/build.sh` selects a 15.0 deployment target for arm64 (Homebrew's arm64 bottles) and 14.0 for x86_64 (Homebrew's Intel bottles).
- `.github/workflows/macos.yml` builds and tests on both `macos-15` (arm64) and `macos-15-intel` (x86_64), runs `verify.py`, launches the packaged app in smoke mode and uploads the screenshot and ZIP.

### Runtime smoke testing

- Added `src/smoke.rs`, shared by the Linux and native apps. With `XYLARBLOX_SMOKE_TEST=1` it optionally switches pages (`XYLARBLOX_SMOKE_PAGE`), saves a PNG (`XYLARBLOX_SCREENSHOT`) through a `WidgetPaintable` snapshot and quits after two seconds.

## Files modified or added

- `src/main.rs`, `src/linux_app.rs`, `src/native.rs`, `src/smoke.rs`
- `src/state.rs`, `src/xylarblox.rs`, `src/components/line_field_backdrop.rs`, `src/pages/settings/general.rs`, `src/pages/settings/mod.rs`, `src/pages/settings/fast_flags.rs`, `src/styles/monochrome.css`
- `src/backend.rs`, `src/backend/performance.rs`, `src/backend/launch.rs`
- Deleted `src/components/grid_backdrop.rs` and `src/styles/grid.css`
- `src/backend.rs`, `src/backend/launch.rs`, `src/backend/roblox_settings.rs`, `src/backend/roblox_settings/file.rs`, `src/backend/fast_flags.rs`, `src/state/rosemary_options.rs`, `src/pages/settings/rosemary_options.rs`, `src/pages/settings/roblox_settings/frame_rate.rs`
- `build/macos/dependencies.py`, `build/macos/package.py`, `build/macos/verify.py`, `build/macos/build.sh`, `build/windows/package.py`
- `.github/workflows/macos.yml`, `tests/display_link_probe.c`, `tests/rosemary_cadence.sh`, `Cargo.toml`, `build.rs`, and this report

## Verification

- `cargo test --release --locked -p xylarblox`: 122 passed, 0 failed, 1 ignored (the real Rosemary cadence integration test).
- `cargo fmt --check` and `cargo clippy --all-targets --locked -p xylarblox -- -D warnings`: clean.
- `cargo test --workspace` cannot build `web-window` on this host because `javascriptcoregtk-6.0` development files are absent. The main launcher package builds and tests.
- macOS release builds and checks succeed for `x86_64-apple-darwin` and `aarch64-apple-darwin`. The Windows release build and check succeed for `x86_64-pc-windows-gnullvm`.
- Linux release app starts on Wayland, renders Home and Settings, and screenshots both pages after the animation and preset changes. Both smoke runs exit 0 with no CSS parse errors. Idle CPU was 0.00% over five seconds before this round; PSS was about 139 MB and RSS about 259 MB, including GTK and Vulkan driver mappings.
- Intel bundle: 40 Mach-O files (executable plus 39 dylibs), all x86_64, minimum macOS 14.0. No `/usr/local`, `/opt/homebrew`, `Cellar` or `@@HOMEBREW_PREFIX@@` references remain in load commands; every dylib ID is `@loader_path/<name>`.
- Apple Silicon bundle: 45 Mach-O files (executable plus 44 dylibs), all arm64, minimum macOS 15.0. Same path and architecture checks pass.
- Both ZIPs pass `build/macos/verify.py` after extraction. `Info.plist` reports the matching architecture and minimum version. `_CodeSignature/CodeResources` exists and every Mach-O has an ad-hoc code signature.
- `target/dist/XylarBlox-Windows-x64.zip` was rebuilt with the platform panel and a complete GTK DLL closure. It was not launched on Windows in this environment.

## Deliverables and limitations

- `target/release/xylarblox` is the Linux release executable.
- `target/dist/XylarBlox-macOS-x86_64.zip` (about 13 MB) is a self-contained Intel bundle for macOS 14+. It needs Rosetta on Apple Silicon.
- `target/dist/XylarBlox-macOS-arm64.zip` (about 11 MB) is a self-contained Apple Silicon bundle for macOS 15+.
- Both bundles are ad-hoc signed but not notarized. Gatekeeper may quarantine a downloaded copy; use right-click Open or remove `com.apple.quarantine`. They do not depend on Homebrew at runtime.
- `target/dist/XylarBlox-Windows-x64.zip` is rebuilt with the bundled GTK runtime.
- No physical macOS machine was available in this environment. The bundles were validated statically and the new CI workflow is prepared to launch them on real Intel and ARM runners, but that workflow has not run yet here. Linux-only testing cannot declare macOS startup fixed.
- `rcodesign verify` on Linux reports its own known CMS bug. Signature presence and structure were verified instead.
- The Intel and ARM bundles are separate single-architecture builds, not a universal binary.
- The real Rosemary cadence integration test was not rerun this session because its runner is a macOS executable; its logic is covered by unit tests and the earlier probe measurements.
- The Ultra Performance preset's effect on real frame rate was not measured. It is opt-in, aggressive and can cause visible pop-in, a gray sky and a locked graphics slider while enabled.
- Native Windows and macOS runtime testing, physical GPU testing and notarization remain outstanding. The native desktop interface still has fewer features than the Linux launcher.
- Unlimited FPS is unresolved. The supported setting remains a finite requested cap.

## Reproduction

Build the launcher with `cargo build --release --locked -p xylarblox`. Run `cargo test --release --locked -p xylarblox`.

On macOS, run `bash build/macos/build.sh` after installing GTK4 and pkgconf with Homebrew. It tests, builds, packages, extracts and verifies the ZIP.

Run `bash tests/rosemary_cadence.sh /absolute/path/to/rosemary` on a suitable host for the real runtime callback test.

For a physical Player test, close Roblox, select 120 or 144 in its settings page and leave guest refresh automatic. Launch the same experience and inspect the log entries for FramerateCap and ROSEMARY_SCREEN_REFRESH_RATE. Use Roblox performance statistics or MangoHud to record actual FPS and frame times. Keep the scene and graphics settings fixed. Repeat on Wayland and X11 for each available renderer. Hardware synchronization may constrain visible presentation even when the display-link timer runs faster.
