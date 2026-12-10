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
        Self {
            kind: "other",
            message: message.into(),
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
            Error::NotFound(_) => ("not_found", None, None),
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
