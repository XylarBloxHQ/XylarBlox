# Architecture and verified scope

Repository inspection on 2026-11-08 found only README.md and two original PNGs.
The WHITE and DARK logos supersede the older single-logo instruction. Neither
image is edited; both are embedded as Qt resources and displayed with aspect fit.

## Desktop decision

Rust owns configuration, validation, networking, accounts, launch plans, process
ownership, benchmarks, updates and diagnostics. Qt 6 Quick is the native desktop
renderer, through a narrow C ABI bridge. QML provides layout and interaction only.
There is no web browser, Node, npm, Electron, remote frontend or Cargo dependency.
Qt Quick renders on demand; Rust background jobs communicate through channels.
The bridge wakes to collect results once per second, slower in quiet mode. No
network polling happens in the background. Qt is dynamically linked, and must be
distributed according to its licenses. See THIRD_PARTY.md.

Qt was selected because Qt 6 and a C++ toolchain are installed here, while the
execution environment cannot resolve crates.io. This also makes an offline build
possible. The same Qt interface is portable; only Linux can be exercised here.

## Boundaries

* core: state, validated persistence, jobs and command routing.
* ui: Qt resources, QML, C ABI; never executes shell text.
* platform: data directories and executable lookup.
* client: official Roblox client for Windows/macOS: version service, package
  manifest, verified download/extract, signature check, activation, launch plan.
* roblox: public metadata APIs, strict place links and server IDs.
* accounts: public identity lookup and runtime profile selection; no cookies.
* runtime: private MacOBlox (Linux) deployment, client bridge and launch plan.
* performance: profile generation, transactional deployment, frame-time analysis.
* fastflags: typed subset of Roblox's published allowlist, export and validation.
* instances: owned child handles, exit status and explicit stop; no global kills.
* updater: configured release repository and browser handoff; no unsigned install.
* diagnostics: JSONL application events, system report, export.

## Authentication boundary

Roblox Open Cloud OAuth identifies a user but does not grant a Roblox player
session or general trading/account-switching APIs. A registered OAuth app and
its deployment are not present in this repository. XylarBlox therefore stores
only public account metadata; actual authentication stays in the Roblox client.
Selecting a public identity is explicitly not advertised as signing in. On Linux
each profile has its own Darling prefix (separate sign-in); Windows/macOS use the
client's current session.

## Runtime boundary

`runtime/releases` validates upstream publisher, architecture, artifact size and
published digest. `net/download` handles cancellable transfers and actual byte
counts. `runtime/managed` stages, verifies and activates packages; `inventory`
queries installed state; `process` collects package-manager output with timeouts.
The only Linux runtime is narezy/MacOBlox, whose Flatpak includes Darling. A child-scoped private Flatpak installation contains the engine;
our headless bridge calls its core without opening GTK. Rust orchestrates client
installation/import, configuration and owned process monitoring. The packaged
Python interpreter supplies the upstream API boundary and strict archive staging.
No undocumented game-link CLI is fabricated. See RUNTIMES.md.

`core` is split into configuration, account/library commands, launch orchestration,
runtime operations, tuning, utilities and snapshot construction. UI pages are
separate QML components. Theme, navigation, buttons and SVG icons are shared.
No Cargo dependencies were added. A locally available lucide-static distribution
provided the vendored icons; no npm runtime is included in the application.

Windows/macOS do not use winget, Homebrew or Roblox's installer. `client` reads
Roblox's version service and package manifest, downloads through `net/download`,
checks MD5/size, inflates with XylarBlox's own DEFLATE reader (`net/inflate`) and
verifies Authenticode (Windows) or codesign (macOS) before activation. Download
and extraction are tested on Linux with fixtures and live online tests; the
signature check and the player launch itself need the target OS.

## Reliability

All persistent JSON is bounded and parsed strictly. Settings are validated before
commit, with same-directory replacement, a last-good backup and rollback. Client
configuration writes use the selected private runtime target or an explicit
target selected by the user. A separate
backup records whether the target originally existed, so rollback removes a newly
created file or restores the original bytes. Launch errors remain visible and
history records requests, not invented evidence of a completed play session.

Public API requests run on worker threads using system curl, TLS verification,
timeouts and bounded response size. No secrets are passed as command arguments.
Offline and rate-limit failures are visible. Third-party assets are not bundled.
The desktop executable holds an operating-system file lock on its data directory
to prevent multiple launcher processes from racing on settings. It is released
by the OS on exit. Diagnostic memory snapshots refresh while their page is open;
the remaining pages do not require continuous redraw or network polling.

