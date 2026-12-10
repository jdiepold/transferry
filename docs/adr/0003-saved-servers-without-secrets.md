# 3. Saved servers without secrets

- Status: accepted
- Date: 2026-12-10

## Context

The desktop app opens on a server manager, so it needs to remember servers between launches. Passwords and key
passphrases will be kept in the operating system's keychain later, but the list itself has to exist first.

## Decision

The desktop app keeps saved servers in `servers.json` in the app's config folder (`app_config_dir`, e.g.
`~/Library/Application Support/app.transferry.desktop/` on macOS). The file holds a format `version` and, per server,
an id, name, host, port and username. It never holds a password or any other secret. The Rust side reads and writes
the whole list; the frontend owns the order and the ids.

Writes go to a temporary file that is then renamed over the old one, so a crash cannot leave a truncated list. A file
with a newer `version` is refused instead of being overwritten.

## Consequences

- Passwords are kept in the system keychain instead; see ADR 0004. The file only records whether one is saved.
- Keychain entries can later be keyed by the server's id, so renaming a server or changing its host keeps its secret.
- Layout choices such as pane sizes are UI state and stay in the webview's `localStorage` instead of this file.
