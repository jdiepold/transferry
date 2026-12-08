use serde::Serialize;
use transferry_core::Error;

/// The error shape the frontend receives from every command.
#[derive(Debug, Serialize)]
pub struct CommandError {
    kind: &'static str,
    message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    fingerprint: Option<String>,
}

impl CommandError {
    pub fn other(message: impl Into<String>) -> Self {
        Self {
            kind: "other",
            message: message.into(),
            fingerprint: None,
        }
    }
}

impl From<Error> for CommandError {
    fn from(error: Error) -> Self {
        let message = error.to_string();
        let (kind, fingerprint) = match error {
            Error::UnknownHostKey { fingerprint } => ("unknown_host_key", Some(fingerprint)),
            Error::HostKey(_) => ("host_key_mismatch", None),
            Error::Authentication(_) => ("authentication", None),
            Error::NotFound(_) => ("not_found", None),
            Error::PermissionDenied(_) => ("permission_denied", None),
            Error::Connection(_) => ("connection", None),
            _ => ("other", None),
        };
        Self {
            kind,
            message,
            fingerprint,
        }
    }
}
