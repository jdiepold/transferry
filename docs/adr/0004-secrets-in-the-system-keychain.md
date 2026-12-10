# 4. Secrets in the system keychain

- Status: accepted
- Date: 2026-12-10

## Context

Saved servers (ADR 0003) still ask for the password on every connect. Passwords must not end up in `servers.json`,
in the webview's storage or in logs. Key files with a passphrase are planned next and need the same kind of storage.

## Decision

The desktop app keeps secrets in the operating system's credential store through `keyring-core` and one store crate
per platform, picked at compile time:

- macOS: the login Keychain (`apple-native-keyring-store`, generic passwords)
- Windows: Credential Manager (`windows-native-keyring-store`)
- Linux and other Unix systems: the Secret Service (`zbus-secret-service-keyring-store`, pure Rust)

Every entry is filed under the service `Transferry` with the account `<server id>/<secret>`, for example
`3f6c…/password`. Keying by the server's id keeps a secret when the server is renamed or moves to another host.
The kinds of secret are a closed enum in `secrets.rs`; the key file passphrase becomes a second variant, so removing a
server removes it as well.

Saving is opt-in per server ("Save password in Keychain"). A password is only written after it worked for a
connection, or when the user explicitly presses Save. `servers.json` records only whether a password is saved
(`passwordSaved`), so listing servers never touches the keychain and cannot trigger a system prompt.

The frontend can store and delete secrets but never read them: to use a saved password it sends `connect` without a
password and with the server's id, and the Rust side reads the keychain itself. Removing a server or unticking the
checkbox deletes its entries.

The store is opened on first use. If a platform has no store (e.g. Linux without a Secret Service), only saving and
using saved passwords fail; everything else keeps working.

## Consequences

- If the keychain loses an entry behind the app's back, `connect` fails with `password_required` and the form asks
  for the password again. A rejected saved password asks for the current one, and typing it replaces the entry.
- Unsigned development builds change their code signature on every build, so macOS may ask to allow access to the
  Keychain entry again after a rebuild. Signed release builds keep their access.
- The CLI does not use the keychain yet; it can reuse the same service and account names later.
- Tests use `keyring-core`'s in-memory sample store, so they never touch the real keychain.
