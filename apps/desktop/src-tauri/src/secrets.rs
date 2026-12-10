use std::sync::{Arc, OnceLock};

use keyring_core::{CredentialStore, Entry, Error};
use serde::Deserialize;
use tauri::{AppHandle, Manager};

use crate::activity::{Event, Level};
use crate::error::CommandError;

/// The service every Transferry entry is filed under, as Keychain Access and Credential Manager show it.
const SERVICE: &str = "Transferry";

/// A secret that belongs to a saved server. Entries are keyed by the server's id (ADR 0004), so renaming a
/// server or changing its host keeps them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Secret {
    Password,
    /// The passphrase of the server's private key file.
    Passphrase,
}

impl Secret {
    /// Everything a server can own, so removing the server leaves nothing behind.
    const ALL: [Secret; 2] = [Secret::Password, Secret::Passphrase];

    fn name(self) -> &'static str {
        match self {
            Secret::Password => "password",
            Secret::Passphrase => "passphrase",
        }
    }

    fn account(self, server_id: &str) -> String {
        format!("{server_id}/{}", self.name())
    }
}

/// The operating system's credential store: Keychain on macOS, Credential Manager on Windows and the
/// Secret Service elsewhere. It is opened on first use, so a missing store only fails the calls that need it.
#[derive(Default)]
pub struct Secrets {
    store: OnceLock<Result<Arc<CredentialStore>, String>>,
}

impl Secrets {
    #[cfg(test)]
    fn with_store(store: Arc<CredentialStore>) -> Self {
        Self {
            store: OnceLock::from(Ok(store)),
        }
    }

    /// `None` when nothing is stored. Blocks, and may show a system prompt.
    pub fn get(&self, server_id: &str, secret: Secret) -> Result<Option<String>, CommandError> {
        match self.entry(server_id, secret)?.get_password() {
            Ok(value) => Ok(Some(value)),
            Err(Error::NoEntry) => Ok(None),
            Err(error) => Err(store_error("read", secret.name(), error)),
        }
    }

    /// Adds the secret, or replaces the one stored before.
    pub fn set(&self, server_id: &str, secret: Secret, value: &str) -> Result<(), CommandError> {
        self.entry(server_id, secret)?
            .set_password(value)
            .map_err(|error| store_error("save", secret.name(), error))
    }

    /// Removes every secret of the server. Nothing stored is not an error.
    pub fn forget(&self, server_id: &str) -> Result<(), CommandError> {
        for secret in Secret::ALL {
            match self.entry(server_id, secret)?.delete_credential() {
                Ok(()) | Err(Error::NoEntry) => {}
                Err(error) => return Err(store_error("remove", secret.name(), error)),
            }
        }
        Ok(())
    }

    fn entry(&self, server_id: &str, secret: Secret) -> Result<Entry, CommandError> {
        let store = self
            .store
            .get_or_init(|| open_native_store().map_err(|error| error.to_string()))
            .as_ref()
            .map_err(|error| CommandError::other(format!("The system keychain is not available: {error}")))?;
        Entry::new_in_store(store, SERVICE, &secret.account(server_id))
            .map_err(|error| store_error("open", secret.name(), error))
    }
}

#[cfg(target_os = "macos")]
fn open_native_store() -> keyring_core::Result<Arc<CredentialStore>> {
    Ok(apple_native_keyring_store::keychain::Store::new()?)
}

#[cfg(target_os = "windows")]
fn open_native_store() -> keyring_core::Result<Arc<CredentialStore>> {
    Ok(windows_native_keyring_store::Store::new()?)
}

#[cfg(all(unix, not(target_os = "macos")))]
fn open_native_store() -> keyring_core::Result<Arc<CredentialStore>> {
    Ok(zbus_secret_service_keyring_store::Store::new()?)
}

fn store_error(action: &str, name: &str, error: Error) -> CommandError {
    CommandError::other(format!("Could not {action} the {name} in the system keychain: {error}"))
}

/// Remembers a password or key passphrase of a saved server. The frontend calls this only after it worked.
#[tauri::command]
pub async fn save_secret(server_id: String, secret: Secret, value: String, app: AppHandle) -> Result<(), CommandError> {
    let handle = app.clone();
    let saved = tauri::async_runtime::spawn_blocking(move || handle.state::<Secrets>().set(&server_id, secret, &value))
        .await
        .map_err(|error| CommandError::other(error.to_string()))?;
    if let Err(error) = &saved {
        Event::new(Level::Warning, format!("Could not save the {}", secret.name()))
            .detail(error.message())
            .record(&app);
    }
    saved
}

/// Removes everything the keychain holds for a server, e.g. when the server is removed.
#[tauri::command]
pub async fn forget_secrets(server_id: String, app: AppHandle) -> Result<(), CommandError> {
    tauri::async_runtime::spawn_blocking(move || app.state::<Secrets>().forget(&server_id))
        .await
        .map_err(|error| CommandError::other(error.to_string()))?
}

#[cfg(test)]
mod tests {
    use super::*;

    fn secrets() -> Secrets {
        Secrets::with_store(keyring_core::sample::Store::new().unwrap())
    }

    #[test]
    fn nothing_stored_is_none() {
        assert_eq!(secrets().get("a", Secret::Password).unwrap(), None);
    }

    #[test]
    fn set_replaces_and_get_reads_back() {
        let secrets = secrets();
        secrets.set("a", Secret::Password, "first").unwrap();
        secrets.set("a", Secret::Password, "second").unwrap();
        assert_eq!(secrets.get("a", Secret::Password).unwrap().as_deref(), Some("second"));
    }

    #[test]
    fn forget_removes_only_that_server() {
        let secrets = secrets();
        secrets.set("a", Secret::Password, "one").unwrap();
        secrets.set("a", Secret::Passphrase, "key").unwrap();
        secrets.set("b", Secret::Password, "two").unwrap();

        secrets.forget("a").unwrap();
        assert_eq!(secrets.get("a", Secret::Password).unwrap(), None);
        assert_eq!(secrets.get("a", Secret::Passphrase).unwrap(), None);
        assert_eq!(secrets.get("b", Secret::Password).unwrap().as_deref(), Some("two"));
        // Forgetting again, or a server that never had secrets, is fine.
        secrets.forget("a").unwrap();
        secrets.forget("never-saved").unwrap();
    }

    #[test]
    fn accounts_are_keyed_by_server_id() {
        assert_eq!(Secret::Password.account("1f2e"), "1f2e/password");
        assert_eq!(Secret::Passphrase.account("1f2e"), "1f2e/passphrase");
    }
}
