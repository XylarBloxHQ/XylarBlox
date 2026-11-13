# Build and run

The README is the owner's project description. This document describes the
actual development build. Version 0.2.0 adds managed runtime installation and a UI overhaul; it does not claim full
Lunar parity. See FEATURE_PARITY.md for gaps and integration limits.

## Requirements

* Rust 1.89+ with Cargo (tested with 1.98.1).
* CMake 3.21+, a C++17 compiler and Qt 6.5+ development libraries for Core,
  Gui, Qml, Quick and QuickControls2. Quick Controls Basic, Quick Layouts and
  Quick Dialogs QML modules and the Qt SVG image-format plugin must be installed at runtime.
* curl 7.76+ for HTTPS requests, using the operating system trust store.
* Linux desktop builds need Qt's platform dependencies, including libxcb-cursor
  for X11 or the Qt Wayland plugin for Wayland.

No Rust crates, Node, npm or browser runtime need downloading.

```sh
cargo build --release --offline
./target/release/xylarblox
# or
./run.sh
```

`QT_ROOT` or `CMAKE_PREFIX_PATH` can point to an existing Qt SDK. On Windows use
a Qt kit with the same C++ ABI as your Rust target (MSVC or MinGW); start from
the matching developer terminal. Put Qt's bin directory in PATH. macOS can
point QT_ROOT at its installed Qt prefix. The CMake bridge and Rust adapters
are portable, but Windows/macOS builds and Roblox integration were not run here.

## Darling compatibility library

`assets/runtime/libXylarCompat.dylib` is committed so normal builds need no
Mach-O toolchain. After changing `src/runtime/compat/xylar_compat.c`, rebuild it
with `tools/build-compat-dylib.sh` (clang with the x86_64-apple-macos11 target,
and `rust-lld` from the Rust toolchain or `LLD=/path/to/lld`).

## Validation

```sh
cargo fmt --all -- --check
cargo clippy --offline --all-targets -- -D warnings
cargo test --offline
python3 tools/check-ui.py
python3 tools/smoke.py target/release/xylarblox /tmp/xylarblox-screenshots
```

The last command renders all 12 native pages in both themes, invokes the QML
settings action, and checks persistence using temporary storage. Offscreen
software rendering is an automated smoke test, not hardware/desktop validation.
Rust workflow tests use temporary files and an explicit fake runtime executable
to check arguments/ownership. They never imply a successful Roblox game session.

The backend can also be built and tested without Qt:

```sh
cargo test --no-default-features --offline
cargo run --no-default-features --offline -- --diagnostics
```

## Linux package

```sh
./tools/package-linux.sh
# Extract dist/XylarBlox-linux-<architecture>.tar.gz and optionally run install.sh.
```

The package contains the app and its docs, not Qt, Roblox or a Linux runtime.
Its installer copies XylarBlox under ~/.local/opt and creates a user desktop
entry. Install Qt 6 Quick and curl separately. Source licensing remains for the
owner to choose; see THIRD_PARTY.md before redistributing a packaged release.

## Storage and CLI

Linux uses `$XDG_DATA_HOME/xylarblox` (default ~/.local/share/xylarblox), macOS
uses ~/Library/Application Support/XylarBlox, and Windows uses LocalAppData.
Set `XYLARBLOX_DATA_DIR` to an isolated directory for testing. No credentials
are stored. settings.json.bak holds the last-good launcher configuration.
Client configuration backup lives next to its target as *.json.xylar-backup.

```sh
xylarblox --client-check        # latest Roblox build for this platform
xylarblox --runtime-check       # latest MacOBlox release (Linux)
xylarblox --runtime-inventory
xylarblox --diagnostics
xylarblox --validate-flags /absolute/flags.json
xylarblox --benchmark /absolute/capture.csv
```

Frame-time CSV accepts `frame_time_ms`, MangoHud `frametime` or PresentMon
`msBetweenPresents`. Decimal values are milliseconds, with at least 60 samples.
Use equivalent hardware, drivers, runtime/client, scene, resolution, settings and
capture duration. Change only the variable being tested and repeat runs. Capture
conditions are user-supplied; XylarBlox cannot independently verify them.

## Installing and updating Roblox

Home → **Install Roblox** (or Settings → Roblox). Windows and macOS download the
official client from Roblox into `<data>/roblox`, verify checksums and Roblox's
code signature, then activate it. Linux first shows the exact MacOBlox release,
size and source (and, if Flatpak is missing, the exact package-manager command)
and installs only after confirmation; MacOBlox lives in a private Flatpak
repository below XylarBlox data and its GTK launcher is never opened.
**Update automatically** (on by default) installs new Roblox builds at start-up
or before a launch. Progress uses received bytes; steps without a measurable
amount show an indeterminate bar. See RUNTIMES.md for the full contract.

Do not close the app by force during an install. The normal close flow asks,
requests cancellation and waits for the worker; the previous version stays.

## Offline validation tools

Run `cargo test --offline`, `cargo clippy --offline --all-targets -- -D warnings`,
`python3 tools/test-macoblox-bridge.py`, `python3 tools/check-ui.py` and
`python3 tools/smoke.py`. Online tests against Roblox's live CDN are separate:
`cargo test --offline --release --no-default-features --test online -- --ignored`.
For launcher overhead, use `python3 tools/measure-idle.py report.json`; its
optional argument is the JSON report path, not an executable path.
