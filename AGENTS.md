# XylarBlox repository instructions

Preserve working behavior and the owner's README and logos. Qt Quick renders the
desktop; Rust owns integration, filesystem changes, validation and process plans.
There are no Cargo registry dependencies. Adding one needs a concrete reason and
an available build path; a higher crate count is not a quality improvement.

Before changing a runtime, read docs/RUNTIMES.md and its current upstream sources.
MacOBlox is a **Linux/Darling** backend. macOS uses Roblox.app. Cordial and
MacOBlox must never share invented command-line switches or installation paths.
MacOBlox is private engine infrastructure: deploy it only below XylarBlox's
runtime directory using a child-scoped FLATPAK_USER_DIR. Never install it into
the normal user/system Flatpak repository and never open its GTK launcher. Use
the packaged backend core through our headless adapter; keep client files and
profile prefixes inside XylarBlox data. Preserve old installations/data until the
private replacement is ready. Legacy cleanup needs an owned matching receipt.

Keep presentation, command routing, transport, artifact verification and runtime
deployment separate. Split modules at responsibility boundaries. Reuse UI controls
and design tokens; use the vendored Lucide SVGs rather than Unicode icon glyphs.
Use real user data, measured progress and actionable errors. A spawned launcher
process does not prove a game started. A public identity is not an authenticated
Roblox account. No placeholder feed, synthetic FPS, timed install progress or
silent fallback to a different backend may enter the production interface.

Install into XylarBlox's managed directory or explicitly use the platform package
manager. Check release architecture, size and digest before activation. Preserve
the old version if download, validation or activation fails. Never bypass TLS,
checksum, package-signature or Roblox integrity checks. Dependency installation
requires explicit in-app consent to the concrete package-manager command. Do not
automatically execute upstream curl-to-shell installers.

Run fmt, Clippy with warnings denied, Rust unit/workflow tests and the native UI
smoke checks after relevant changes. Test failure paths as well as success. Test
fixtures belong in tests, never in production screens. Document online integration
tests separately from offline contract tests; list unavailable OS/runtime/network
conditions instead of claiming those cases passed. Rebuild the distributable and
locally installed copy when delivering a changed app.

Use .agents/skills/xylar-runtime and .agents/skills/xylar-desktop when their scoped
workflows apply. They do not authorize unrelated system or account changes.
