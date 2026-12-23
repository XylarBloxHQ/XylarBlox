# Cross-platform implementation report

This iteration introduces shared theme and navigation code and builds the existing application for Linux, Windows x64, macOS Intel and Apple Silicon. The requested redesign remains partially implemented.

## Architecture and files

The application uses Rust, GTK4, GSK and libadwaita. Linux launches the macOS Roblox client through Rosemary. Native macOS and Windows currently open an installed Player.

Added src/theme.rs, src/shell.rs, src/platform.rs, src/fps.rs and src/styles/mac_tahoe.css. Updated src/main.rs, src/state.rs, src/linux_app.rs, src/native.rs, src/components/header.rs, src/pages/settings/general.rs, src/pages/settings/roblox_settings/frame_rate.rs, src/backend/launch.rs, src/backend/live_log.rs, src/styles/monochrome.css and src/smoke.rs. A checkpoint of source and packaging code is saved under target/checkpoints/before-shared-themes.tgz.

## Themes

Monochrome is the default. Old grid and adwaita theme preferences deserialize to Monochrome. Mac Tahoe is selectable. Both platforms use the same CSS provider implementation and navigation header. Linux stores theme through the existing AppState settings persistence. Native desktops store it in xylarblox/native-theme.json. Theme names and serialization are tested.

Monochrome retains the existing black/gray palette and adds white rounded buttons and keyboard focus outlines. GTK animation settings suppress CSS transitions when animations are disabled at theme application time.

Mac Tahoe currently provides layered transparent fills, gradients, rounded geometry, edge highlights and shadows using GTK CSS/GSK. Its visual design uses original styling. Real background sampling, blur, saturation adaptation, optical refraction, pointer-driven lighting and morphing remain unimplemented. No WGSL shaders or wgpu dependency were added. GTK's old GLShader interface is deprecated and unsupported by its Vulkan renderer.
https://docs.gtk.org/gsk4/method.GLShader.compile.html

Theme rendering has no new permanent animation timer. The existing finite background drawing and page fade remain.

## UI and platform support

Linux and native desktops share the theme provider and navigation construction. Native desktops now have Home and Settings navigation with the same libadwaita ViewStack/ViewSwitcher widgets. Native window defaults are 980 by 700 while Linux retains its established layout.

Full Linux layout and page parity remain incomplete. Native Home and Settings still expose a reduced set of features. Server browser, accounts, mods, Studio and update management have not all been ported. Unsupported Linux controls are excluded from native compilation. Platform capabilities use cfg! and the Rosemary launch path checks its capability.

Windows ARM64 build support is unverified. Only Windows x64 was compiled.

## Performance

Native FPS writes and the process check run through gio::spawn_blocking and return their result to the UI asynchronously. This removes tasklist/pgrep execution and settings I/O from the save button's synchronous callback. Initial settings loading and opening Player still include synchronous work and need further review.

The Linux live log channel now holds at most 32 pending messages. A UI batch drains at most 32 messages so a continuous producer cannot indefinitely extend one drain operation. The log file remains the output source. The stored UI log and an unterminated line can still grow, so this change establishes a pending-message bound only.

Positive FPS validation is shared. Display refresh conversion from millihertz is explicit, including fractional rates such as 59.94 Hz. Native settings display detected monitor refresh rates from GDK when available. Hotplug changes are not yet tracked.

No before/after game benchmark was performed. No FPS, latency, CPU, GPU or memory percentage improvement is claimed.

## FPS status

Linux retains the repaired Rosemary guest-cadence configuration path documented in AUDIT_REPORT.md. Earlier real guest callback tests observed approximately 60.5, 120.5 and 144.5 callbacks per second. Those tests measure callback scheduling and require additional rendered-FPS verification.

macOS Intel and Apple Silicon continue to edit the existing FramerateCap XML property. Changing this property does not establish that the current Roblox version honors it or renders above 60 FPS. Separate Mac hardware tests remain mandatory. The request for a definitive macOS FPS repair remains unresolved.

Roblox exposes a Maximum Framerate setting, and reports describe client-side limits and macOS Default behavior. These sources do not establish a stable external runtime API for unlimited FPS.
https://devforum.roblox.com/t/introducing-the-maximum-framerate-setting/2995965
https://devforum.roblox.com/t/roblox-caps-fps-at-240-regardless-of-globalbasicsettings13xml-framerate-cap/4451048
https://devforum.roblox.com/t/roblox-fps-default-fps-cap-60-fps-limits-to-30-fps-instead-on-mac/4606320

## Packaging and crash

The supplied Intel crash report names a missing GTK library under /usr/local/opt/gtk4. macOS packaging now includes dependent libraries inside Contents/Frameworks and rewrites their load paths. It verifies architecture and dependency closure and applies an ad-hoc signature. Intel and ARM packages include libadwaita and its AppStream dependency. Runtime data and schemas use the existing bundle preparation path.

The output directory is target/dist. Files are XylarBlox-macOS-x86_64.zip, XylarBlox-macOS-arm64.zip and XylarBlox-Windows-x64.zip. macOS packages require macOS 15+ according to the linked dependencies. Native launch on the user's Mac remains unverified.

## Tests and limitations

Linux cargo check, cargo clippy --all-targets -- -D warnings, cargo test --release and the release build were run. The tests cover theme serialization and legacy values, platform capabilities, FPS parsing and refresh conversion, in addition to the existing suite. Native cross-builds linked for Intel, Apple Silicon and Windows x64.

Logs are target/redesign-check.log, target/redesign-clippy.log, target/redesign-tests.log, target/redesign-build.log, target/redesign-intel.log, target/redesign-arm.log and target/redesign-win.log. Packaging logs are target/redesign-package-*.log.

The isolated GTK screenshot smoke attempt failed to produce a render node. A later repeat encountered an occupied Broadway socket. Visual transition, focus and theme switching checks remain outstanding. Hardware process detection, refresh detection and actual Player FPS on all native targets remain outstanding. No claim of full regression coverage or definitive macOS FPS repair is made.

For verification on a Mac, extract the package and launch XylarBlox.app. Confirm Home and Settings, switch both themes, restart and check persistence. Close Player before saving a supported FPS target. Launch the same experience and record actual Roblox performance statistics, frame times and refresh configuration. Repeat on Intel and Apple Silicon. Validate display changes, reduced motion and long sessions independently.
