---
name: xylar-runtime
description: Implement or review XylarBlox runtime discovery, verified downloads, installation, repair, selection and client launches.
---

Read `docs/RUNTIMES.md` for current upstream identities and command contracts.
Check the upstream again when its release format or CLI affects the change.

Keep `src/runtime/releases.rs` metadata policy separate from transport and local
deployment. Prefer an upstream asset returned by the release API, with an exact
architecture match and published SHA-256 digest. Missing metadata is an error,
not permission to synthesize a URL or mark a runtime installed.

Use unique staging paths and the operation lock. The active receipt must point
to a verified local executable or a successfully queried Flatpak deployment.
Download cancellation or a failed upgrade must leave the active version usable.
Uninstall only an identified managed install; preserve runtime sign-ins/data.

Exercise architecture mismatch, bad digest, truncated download, cancellation,
missing dependency and failed activation. Keep fixture/test executables explicit
and out of the app's data models. For gameplay claims, run the actual installed
runtime and distinguish process startup from client readiness and a joined game.
