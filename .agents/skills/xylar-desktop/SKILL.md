---
name: xylar-desktop
description: Change XylarBlox Qt Quick screens, shared controls and Rust/UI command wiring while preserving launch and configuration workflows.
---

Use `src/ui/Theme.qml` and shared controls for color, spacing and typography.
Use `XIcon` with the vendored Lucide set. Preserve both original logo PNGs with
aspect-fit rendering. Keep operational details in the Runtime Manager and
diagnostics; keep the home screen focused on launch and the saved library.

Each action needs a Rust command, a visible loading/outcome state and an accurate
availability condition. Unsupported capabilities need an explanation, not an
enabled button that can only fail. Use real transfer bytes for download progress;
use an indeterminate indicator for processes without a trustworthy percentage.

Extract pages/components by responsibility rather than duplicating layouts. Keep
views responsive at the documented minimum window size, with keyboard focus,
readable errors, and working file dialogs. Re-run `tools/smoke.py` after changes
to object names or command wiring and inspect screenshots, not just process exit.

Record which checks were offscreen and which used a real desktop. Update the
installed executable only after the relevant Rust and native UI checks pass.
