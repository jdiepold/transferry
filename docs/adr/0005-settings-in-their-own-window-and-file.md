# 5. Settings in their own window and file

- Status: accepted
- Date: 2026-12-10

## Context

Some behaviour was fixed in code although people expect to choose it: how many transfers run at once, where
downloads go, the SSH keep-alive interval and whether the app is light or dark. More such choices will follow
(conflict defaults, hidden files, size units). They need a place in the UI and a place on disk.

## Decision

Settings open in a window of their own, as macOS users expect from ⌘, (Ctrl+, on Windows and Linux): a non-modal
window with one tab per section (General, Transfers, Connections, Appearance) that takes the height of the tab it
shows. Every change applies at once; there is no Save button. On macOS the app menu carries "Settings…".

The values live in `settings.json` in the app's config folder, next to `servers.json` (ADR 0003), with a format
`version`. The Rust side owns the file: it loads it at startup, keeps the current values in memory, writes the
whole set on every change (through a temporary file, like `servers.json`) and sends a `settings-changed` event to
every window. Rust needs most values itself, for example when it opens a connection or starts a download.

Missing keys take their defaults and values out of range are clamped, so an older or hand-edited file still loads.
An unreadable file falls back to the defaults with a warning in the activity log. A file from a newer version is
left alone: the defaults apply and changes are not saved.

## Consequences

- The settings window is a second webview with the label `settings` and its own capability; the page picks what to
  render from the window label.
- Values that only matter when connecting (keep-alive) or when a connection starts its transfer queue apply to
  connections opened afterwards; the window says so.
- Window state such as pane sizes, column widths and sort order stays in `localStorage`, as before. It is remembered,
  not chosen.
- Secrets never go into `settings.json`; they stay in the system keychain (ADR 0004).
- The appearance is applied natively (`AppHandle::set_theme`), so window chrome and the pages' `prefers-color-scheme`
  follow it without extra CSS.
