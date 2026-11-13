# Lunar comparison and implementation tracker

Inspected 2026-11-08: [public reference](https://www.lunar.gg/roblox), all three
linked product screenshots and its public comparison table. The product is on a
waitlist; its executable, authenticated screens and undocumented behavior are not
accessible. Public marketing promises are not proof of a supported Roblox API.

Status is recorded honestly; full Lunar parity is not achieved by this release.

| Capability | XylarBlox implementation | Remaining verification / limitation |
|---|---|---|
| Dashboard/navigation/cards | Eon-inspired original Qt Quick views, profile banner, launch panel and licensed Lucide icons | Offscreen regression at normal/minimum size; live desktop still requires access |
| Discovery | Public place lookup, native related-game recommendations and browser discovery | Top-playing charts, keyword game search and friend recommendations not implemented |
| Recent experiences | Local successful launch requests | Does not scrape private Roblox history |
| Favorites | Local saved library | Roblox cloud favorites require supported auth |
| Multiple accounts | Public identities, selected runtime profile | Official player sessions cannot be switched using Open Cloud OAuth |
| Simultaneous isolated sessions | MacOBlox profiles with separate Darling prefixes (Linux) | No Windows mutex bypass |
| Live presence | Owned child state in Settings → Sessions | Friend presence not implemented |
| Server selection | Public server query and job-ID launch | Ping is reported by Roblox, not measured locally |
| FPS | Roblox's in-game Maximum Frame Rate setting | No universal or guaranteed unlimited FPS |
| FastFlags | Strict typed published subset, import/export, backup/rollback | The client may ignore flags; upstream list can change |
| Graphics / performance | Balanced, Performance, Custom settings and explicit apply | Engine/platform dependent, no claimed speedup |
| Build pinning / mods | Not offered; previous build kept for rollback | No binary modifications or official client downgrade |
| Catalog / trades / values | Native catalog search/filter/pagination and official item/trade destinations | Valuation, native purchasing and trading not implemented |
| Avatar editor | Official Roblox avatar editor in browser | No native avatar rendering |
| Second-screen HUD | Removed in 0.4; session state is in Settings → Sessions | No invented FPS telemetry |
| Macros | Not implemented | Input recording/execution requires separate design and testing |
| Official installation / updates | Windows/macOS: XylarBlox downloads, verifies, activates and auto-updates the official client in its own folder | Download/extract verified live from Linux; Authenticode/codesign and launch need Windows/macOS |
| Linux runtime management | MacOBlox only: live release lookup, architecture/digest validation, private install/update/removal, automatic Roblox updates | Online migration and gameplay remain unverified in the sandbox |
| App updates | Check a configured GitHub release repository, open release page | Signing/release infrastructure is not provisioned |
| Diagnostics | System report, JSONL log, export | No credentials collected |
| Benchmarking | Import actual frame-time CSV, statistics and equivalent-run comparison | No synthetic in-game FPS figures |
| Settings / backups | Validated persistent settings, rollback, quiet mode | Cross-platform test matrix below |

## Research sources

* [Lunar](https://www.lunar.gg/roblox): feature discovery and UI reference only.
* [Roblox local flag policy](https://devforum.roblox.com/t/3966569): conservative allowlist baseline.
* [Roblox deep links](https://create.roblox.com/docs/production/promotion/deeplinks): official-client handoff.
* [Public games schema](https://prod.docsiteassets.roblox.com/assets/en-us/cloud/legacy/games/v1.json): recommendation requests and responses.
* [Public catalog schema](https://prod.docsiteassets.roblox.com/assets/en-us/cloud/legacy/catalog/v2.json): catalog search/filter/pagination.
* [OAuth reference](https://create.roblox.com/docs/cloud/auth/oauth2-reference): identity is not a player ticket.
* [MacOBlox](https://github.com/narezy/MacOBlox): Linux Darling engine and its `macoblox.core` API.
* Roblox client-version service and `setup.rbxcdn.com` package manifest: see RUNTIMES.md.

## Test matrix

Linux: build, Rust tests, native UI launch and smoke checks run locally.
Windows and macOS: client deployment code is cross-platform and its download,
manifest, checksum and extraction steps passed live online tests from Linux; the
Windows/macOS builds, signature checks and real player launch require those
operating systems. Runtime gameplay requires an installed runtime, network,
Roblox build and the user's session; the installed v0.13 client is present, but Flatpak execution is blocked in the
agent sandbox. Its existing logs confirm a graphics failure, not successful gameplay.
