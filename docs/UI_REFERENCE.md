# UI direction — 0.4

The owner selected [Eon Launcher](https://github.com/EonOGFN/Eon-Launcher) as the
visual reference on 2026-11-08. Inspected its MainWindow and PlayPage views:
navy window, broad profile banner, compact action panels, prominent launch action.
This replaces Lunar as the visual direction, while the existing functionality
tracker remains separate.

XylarBlox implements this direction in original Qt Quick components: shared navy
palette, blue launch buttons, a profile greeting, the original transparent Xylar
logo, library cards and quieter supporting controls.

0.4 reorganises the same features into seven destinations: Home (install/play
card with real progress, recently played), Discover, Library, Accounts,
Marketplace, Settings (Roblox, Graphics, FastFlags, Sessions, Benchmarks, App)
and Diagnostics. The sidebar shows icons only by default with the name as a
tooltip; Settings → App → **Show labels in the sidebar** adds the names. One
modal style (`XDialog`) is used for every confirmation, one toggle (`XSwitch`)
and one segmented control for in-page tabs. No eyebrow labels, numbered
section headers or decorative copy. Saved identities and games provide the content; there is no fabricated
news feed, game count, download percentage or authentication status.

[Eon's license](https://github.com/EonOGFN/Eon-Launcher/blob/master/LICENSE.md)
does not authorize code reuse in this project. No Eon code, fonts, artwork or
branding is included. XylarBlox retains its own logos and the existing licensed
Lucide icon set. Both dark and light themes use the same layout/component system.
