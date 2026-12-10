use std::io;
use std::path::Path;

use serde::Serialize;
use transferry_core::Error;

/// The error shape the frontend receives from every command and failed transfer.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommandError {
    kind: &'static str,
    message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    fingerprint: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    trusted_at: Option<String>,
}

impl CommandError {
    pub fn other(message: impl Into<String>) -> Self {
        Self::new("other", message.into())
    }

    /// A connection that needs a password the user has not typed and the keychain does not hold.
    pub fn password_required(message: impl Into<String>) -> Self {
        Self::new("password_required", message.into())
    }

    /// A connection with an encrypted key file whose passphrase was neither typed nor saved.
    pub fn passphrase_required(message: impl Into<String>) -> Self {
        Self::new("passphrase_required", message.into())
    }

    /// A failed operation on a local file, with the kinds the frontend tells apart.
    pub fn local(path: &Path, error: &io::Error) -> Self {
        let kind = match error.kind() {
            io::ErrorKind::NotFound => "not_found",
            io::ErrorKind::PermissionDenied => "permission_denied",
            io::ErrorKind::AlreadyExists => "already_exists",
            _ => "other",
        };
        Self::new(kind, format!("{}: {error}", path.display()))
    }

    fn new(kind: &'static str, message: String) -> Self {
        Self {
            kind,
            message,
            fingerprint: None,
            trusted_at: None,
        }
    }

    pub fn message(&self) -> &str {
        &self.message
    }

    /// An unknown or changed host key: the user still has to decide, so it is not a failure yet.
    pub fn awaits_confirmation(&self) -> bool {
        matches!(self.kind, "unknown_host_key" | "host_key_changed")
    }
}

impl From<Error> for CommandError {
    fn from(error: Error) -> Self {
        let message = error.to_string();
        let (kind, fingerprint, trusted_at) = match error {
            Error::UnknownHostKey { fingerprint } => ("unknown_host_key", Some(fingerprint), None),
            Error::HostKeyChanged {
                fingerprint,
                trusted_at,
            } => ("host_key_changed", Some(fingerprint), Some(trusted_at)),
            Error::HostKey(_) => ("host_key", None, None),
            Error::Authentication(_) => ("authentication", None, None),
            Error::KeyPassphrase(_) => ("passphrase_required", None, None),
            Error::NotFound(_) => ("not_found", None, None),
            Error::AlreadyExists(_) => ("already_exists", None, None),
            Error::PermissionDenied(_) => ("permission_denied", None, None),
            Error::Connection(_) => ("connection", None, None),
            _ => ("other", None, None),
        };
        Self {
            kind,
            message,
            fingerprint,
            trusted_at,
        }
    }
}
