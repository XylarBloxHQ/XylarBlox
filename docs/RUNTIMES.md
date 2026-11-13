# Runtime integration contracts

Inspected 2026-11-09. These are external software integrations; compatibility is
upstream-dependent. No Roblox player binaries are bundled in the XylarBlox
package: each platform downloads the official player from Roblox at runtime.

| Platform | Roblox client | Where it lives |
|---|---|---|
| Windows | Official `WindowsPlayer`, deployed by XylarBlox | `<data>/roblox/versions/<build>` |
| macOS | Official `MacPlayer` (`RobloxPlayer.app`), deployed by XylarBlox | `<data>/roblox/versions/<build>` |
| Linux | Official `MacPlayer` inside the private MacOBlox/Darling engine | `<data>/runtime-data/macoblox/client` |

Cordial is no longer supported (removed in 0.4). Settings schema 1 migrates to
schema 2 on first start; `settings.json.bak` keeps the previous file. Old Cordial
files are only deleted from **Settings → Roblox → Old Cordial files**, after a
confirmation, and only when `<data>/runtimes/cordial/installed.json` is the
receipt XylarBlox wrote for that install. External Cordial installs are never
touched.

## Windows and macOS: official client inside XylarBlox

Version: `GET https://clientsettingscdn.roblox.com/v2/client-version/{WindowsPlayer|MacPlayer}`
returns `version` and `clientVersionUpload` (`version-<16 hex>`), validated
before use.

Windows: `https://setup.rbxcdn.com/<upload>-rbxPkgManifest.txt` (format `v0`)
lists each package with its MD5, compressed and uncompressed sizes. Every listed
package must map to a known folder (the published Roblox layout), otherwise the
install stops. Each package is downloaded over HTTPS from `setup.rbxcdn.com`
with its exact size enforced, MD5-checked, then extracted by XylarBlox's own
ZIP/DEFLATE reader with CRC-32 and size checks and path confinement (no `..`,
drive letters, NUL or links). `RobloxPlayerInstaller.exe` is never run.
`AppSettings.xml` is written as Roblox's bootstrapper does. Before activation,
`RobloxPlayerBeta.exe` must carry a valid Authenticode signature from Roblox
Corporation (`Get-AuthenticodeSignature`).

macOS: `https://setup.rbxcdn.com/mac/<upload>-RobloxPlayer.zip` (about 160 MB,
no published digest) is extracted the same way; only `RobloxPlayer.app` is kept.
Before activation, `codesign --verify --deep --strict` must pass with identifier
`com.roblox.RobloxPlayer` and authority `Developer ID Application: Roblox
Corporation`. The bundle is never modified.

Activation: work happens in a staging directory; only a verified build is
renamed into `versions/<upload>`, then `installed.json` (target, version,
upload, time) is written atomically. Download, checksum, signature, disk or
cancel failures leave the previous version active. `ClientSettings/
ClientAppSettings.json` and XylarBlox's original-settings backup are carried to
the new build. The new and previous builds are kept; older ones are pruned.

Updates: checked at start-up and before a launch when the last check is older
than ten minutes. With **Update automatically** on (default), a newer build is
installed immediately (after Roblox closes, if it is running). If the version
service is unreachable, the installed build launches and the status bar says so.
Progress shows real bytes received from the current transfer.

Launch: Windows runs `RobloxPlayerBeta.exe --app` in the version directory,
adding `--deeplink roblox://experiences/start?placeId=<id>[&gameInstanceId=<uuid>]`
for a specific experience or server; the process is tracked in Sessions. macOS
runs `/usr/bin/open -a <RobloxPlayer.app> [roblox://…]`; `open` returns at once,
so that window is not tracked.


## MacOBlox

Source: https://github.com/narezy/MacOBlox (the only Linux runtime). It publishes an x86_64 `.flatpak` bundle containing Darling, with app
ID `xyz.narez.MacOBlox`, and documents `flatpak install --user <bundle>`.
The inspected release is v0.13; **the app must query current release metadata**.
The source fallback is documented there, but XylarBlox does not execute an
unreviewed system-wide bootstrap script when a verified bundle is unavailable.

This is a Linux/Darling integration, never the macOS backend. XylarBlox 0.3+
uses only its packaged backend `macoblox.core`, through a small headless Python
adapter executed by the package's Python interpreter. The GTK launcher is never
imported or opened. The adapter checks the known engine API and supplies the
package's documented rootless-Darling/shim environment.

The `.flatpak` and GNOME dependencies are installed in
`<data>/runtimes/macoblox/flatpak` with child-scoped `FLATPAK_USER_DIR`.
The normal user/system Flatpak repositories and desktop app list are unchanged.
Flatpak itself remains a host dependency, installed only through the separately
confirmed dependency operation. Flathub's signed remote is added to the private
repository, with signature verification left enabled.

Darling prefixes live in `<data>/prefixes/m-<hash>` (short enough for Unix
sockets). Darling must create a prefix itself: it then writes the prefix's
`private/etc/passwd` and creates its overlay `<prefix>.workdir` beside it. So
the sandbox receives the parent `<data>/prefixes`, never the prefix as a bind
root, and XylarBlox never pre-creates the prefix. Prefixes created in advance by
0.3/0.4 builds skipped that setup; launchd then never started shellspawn
("Error connecting to shellspawn … No such file or directory"). On launch such
an incomplete prefix is renamed to `<prefix>.incomplete-<id>`, never deleted.

Roblox and its backups live in `<data>/runtime-data/macoblox/client/macoblox`.
Each saved identity has a private config/cache below
`<data>/runtime-data/macoblox/profiles/<profile>` and its own Darling prefix. Engine logs are kept in each
profile's `logs` subdirectory. Identity labels do not authenticate the player: sign in in the real Roblox window. The client is shared
between profiles, so simultaneous update/removal is blocked while sessions run.
Runtime removal preserves `runtime-data` including sign-ins and game builds.

XylarBlox installs/updates the official Roblox macOS archive using the
upstream version service/CDN contract. The adapter enforces HTTPS redirects,
size/path/symlink limits, bundle identity and Mach-O format, stages extraction,
and retains the old bundle for rollback. Roblox's version endpoint supplies no
independent artifact digest; these checks are not advertised as a publisher
signature. Download progress reflects actual received bytes. No player binary
is modified. A small Python bridge is necessary to reuse the upstream Darling
engine; Rust still controls deployment, command validation and process ownership.

Existing 0.2 installations are displayed as requiring private migration, never
silently opened. Install privately, then choose **Import existing Roblox** to
copy its client files without changing the original. No old credentials/prefix
are imported. After private activation, **Remove previous app** is available
only for an owned, version-matching legacy receipt. It removes that app alone,
retaining its previous data. No other Flatpak is uninstalled.

Launch invokes `RobloxSession` directly and uses no undocumented game-link CLI.
Join experiences from Roblox home: upstream exposes no verified direct link API.
`--die-with-parent` confines the private sandbox lifecycle to XylarBlox; closing
XylarBlox stops these MacOBlox sessions.
Stderr is bounded/redacted and failed exits become visible in Sessions and the
status bar. Known game-log failures are mapped to fixed diagnostics, without
copying raw authentication data into launcher logs.

### Start-up, compatibility library and automatic repair

Darling (as packaged in MacOBlox v0.13) has no `machdep.cpu.brand_string`
sysctl. Roblox reads it into an uninitialised buffer and passes the bytes to
`RobloxCrashHandler` as `--annotation=CPUMake=…`. When the bytes are not valid
UTF-8, Darling's `NSProcessInfo` returns a nil argument; the upstream shim's
constructor triggers `+[NSView initialize]` → `NSUserDefaults parseArguments`,
which throws "Cannot set nil objects nor nil keys", and Roblox exits with
"Failed to initialize crash reporter". On this machine that happened on 15 of
16 starts, with the private engine and with the external upstream app alike
(same report: narezy/MacOBlox#9). The `eglCreateWindowSurface … 0x300b` line
logged before it also appears in sessions that run normally; it is not the
cause of the exit.

XylarBlox loads its own small library, `libXylarCompat.dylib`
(`src/runtime/compat/xylar_compat.c`, built by `tools/build-compat-dylib.sh`),
next to the upstream shim. It interposes `sysctlbyname` and, only when Darling
fails that one sysctl, answers with the host CPU name read from `/proc/cpuinfo`
(printable ASCII, at most 120 characters) or an empty string. All other calls
go to Darling unchanged. Roblox and the upstream shim are not modified. Rust
writes the library to `<data>/runtime-data/macoblox/compat` before each launch
(replacing it only when the bytes differ). The adapter adds it to the
`DYLD_INSERT_LIBRARIES` line of upstream's launch script only when that line is
exactly the reviewed one; otherwise the launch continues without it and the
log says so.

The adapter reports start-up steps from real engine-log milestones: preparing
Darling, starting Roblox, shim loaded in Roblox, `NSApplication run`, and the
crash reporter's own start line ("Roblox is open"). Engine-log lines are
streamed with credential-bearing lines removed (twice: in the adapter and in
Rust) and shown under the progress bar. If Roblox exits before it opened and the
log contains the crash-reporter failure, the adapter starts it again
automatically, at most three attempts in total, and the panel says so. Any other
exit is reported at once with a fixed explanation.

## Deployment rules

Metadata comes from GitHub's release API over verified TLS. SHA-256 from that API
checks artifact identity/integrity; it is not advertised as an independent
publisher signature. Flatpak's own signature checks are never disabled. Unknown
digests or architecture mismatches block activation.

XylarBlox maintains receipts for installs it owns, displays detected
external installs separately, and never removes arbitrary configured executables.
Dependency actions present their exact command and need explicit in-app consent.
No application action calls sudo with an inferred password or passes --delete-data
to remove a runtime's credentials, game builds or user settings.

Sources: upstream README/install documentation, release pages and expanded asset
lists; MacOBlox `core.py`; Roblox's live version service, package manifest and
CDN. Offline contract tests use fixtures in `tests/fixtures`. Online tests
(`cargo test --release --no-default-features --test online -- --ignored`)
download and verify the real current Windows and macOS builds; they are run
separately and their results recorded in VALIDATION.md.
