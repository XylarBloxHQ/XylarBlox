# Validation record — XylarBlox 0.4.0

2026-11-09, Linux x86_64 (Gentoo), Rust 1.98, Qt 6.11. Previous records are in
validation/0.1.0.md, validation/0.2.0.md and validation/0.3.0.md.

## Offline checks (no network needed)

- `cargo fmt --check`; Clippy with warnings denied, with and without the
  desktop feature; offline release build.
- 57 Rust tests (52 unit, 5 workflows). New in 0.4: Roblox package manifest
  parsing, ZIP/DEFLATE/CRC-32 and MD5 against reference vectors, path
  confinement (traversal, drive letters, links), a full Windows and macOS
  install pipeline from fixture archives, checksum/signature/cancel failures
  that keep the previous build, settings carry-over and pruning on update,
  Authenticode/codesign result policy, deep-link and launch-plan contracts,
  settings schema 1 → 2 migration, Cordial cleanup only with an owned receipt,
  launching without Roblox never spawning a process, start-up events and log
  lines parsed and redacted, the compatibility library is a Mach-O dylib and is
  restored when changed.
- 14 Python bridge tests, including one that found and fixed a real bug:
  an update into a bundle without `ClientSettings/` failed to restore the
  original-settings backup and rolled back. Launch tests cover loading the
  compatibility library, the five measured steps, redacted log lines, an
  automatic restart after a crash-reporter failure, stopping after three
  attempts, and no restart for other failures.
- Native tour (`tools/smoke.py`): every page and every Settings section in dark
  and light themes, the light pass at the 1000 × 680 minimum size, no QML
  warnings, no truncated button labels. It drives the real QML controls: welcome
  dialog, Install routing to the confirmation dialog without starting a
  download, auto-update toggle, sidebar labels toggle, invalid place link,
  rejected and accepted FastFlags, and the launch panel (step, repair note,
  progress value, log) rendered with a test-only session (validation screenshot
  `launch.png` in the smoke output folder).
- `tools/check-ui.py`: 34 QML actions all routed in Rust (including actions sent
  through the shared confirmation dialog), every referenced icon vendored.
- Screenshots: validation/ui-0.4-dark.png, ui-0.4-light.png, ui-0.4-labels.png.

## MacOBlox shellspawn failure (2026-11-09)

Reproduced on this machine with the private v0.13 engine: `darling shell` failed
with "Error connecting to shellspawn" for the existing prefix, for a pre-created
empty prefix, and for a prefix bound directly into the sandbox. It succeeded
(`darling shell /bin/echo` printed its output) when Darling created the prefix
inside a shared parent directory, including on the real
`<data>/prefixes/m-57506537f8afba9a` path, and on a later restart in a new
sandbox. Unit tests cover the sandbox arguments and the move-aside rule.
Starting Roblox itself after this fix was not run by the agent.

## MacOBlox crash-reporter failure (2026-11-09)

User report: "Exited (1) … EGL window surface (0x300b)". Diagnosis on this
machine (AMD Ryzen 7 5825U, X11/i3, private v0.13 engine, Roblox
0.746.0.7461264): `OBJC_PRINT_EXCEPTION_THROW` showed the exception in
`RobloxCrashHandler` inside `-[NSUserDefaults parseArguments]`; its command line
read from `/proc` contained `--annotation=CPUMake=` followed by invalid bytes;
`sysctl machdep.cpu.brand_string` inside Darling returned "unknown oid". 15 of
16 plain starts failed this way (also with the external upstream app). The EGL
line was present in the one successful start too.

With `libXylarCompat.dylib` loaded, the annotation read
`CPUMake=AMD Ryzen 7 5825U with Radeon Graphics`, no crash-reporter exception was
logged, all five start-up steps were reported, and Roblox ran (not signed in:
Roblox logged 401 responses) until the test's 60-second timeout stopped it.
Signing in and joining an experience were not tested by the agent.

## Themes

All 45 XylarJava community themes plus its built-ins are imported (53 total),
including the six new Mei Mei picture themes; a test checks every referenced
image is bundled.

## Online checks (live Roblox services, run separately)

`cargo test --offline --release --no-default-features --test online -- --ignored`
passed both tests in 23.5 s:

- Windows player: live version, `rbxPkgManifest.txt`, every package downloaded
  from setup.rbxcdn.com, size and MD5 checked, extracted with CRC checks into
  the documented layout, receipt written.
- macOS player: live `RobloxPlayer.zip`, extracted, bundle identifier and the
  `Developer ID Application: Roblox Corporation` signing authority present.

`xylarblox --client-check` returned 0.746.0.7461264 (version-2fc79d515be6449d).

## Not verified here

- Authenticode verification and launching `RobloxPlayerBeta.exe` (needs Windows).
- `codesign --verify` and `open -a RobloxPlayer.app` (needs macOS).
  On Linux the online tests substitute a structural check for these, so they do
  not prove activation on those systems or that a game starts.
- Linux MacOBlox: signing in and gameplay after the crash-reporter fix; other
  CPUs/GPUs and Wayland sessions. The `0x300b` EGL line is still logged at
  start-up; it did not stop Roblox here, but its effect on other drivers is not
  known.
- A spawned process is not proof a game started; Sessions shows process state only.
