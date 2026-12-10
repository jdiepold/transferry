use crate::RemotePath;

pub type Result<T, E = Error> = std::result::Result<T, E>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0} does not exist")]
    NotFound(RemotePath),

    #[error("{0} already exists")]
    AlreadyExists(RemotePath),

    #[error("permission denied for {0}")]
    PermissionDenied(RemotePath),

    #[error("invalid path {path:?}: {reason}")]
    InvalidPath { path: String, reason: &'static str },

    #[error("{0} is not supported")]
    Unsupported(&'static str),

    #[error("authentication failed: {0}")]
    Authentication(String),

    /// The private key is encrypted and its passphrase is missing or wrong.
    /// Kept apart from `Authentication` so callers can ask for the passphrase.
    #[error("{0}")]
    KeyPassphrase(String),

    /// The server has never been seen before. The user has to compare the
    /// fingerprint and explicitly trust it before connecting.
    #[error("unknown host key {fingerprint}")]
    UnknownHostKey { fingerprint: String },

    /// The server presents a different key than the one that was trusted.
    /// Harmless after a reinstall, but it is also what an attack looks like,
    /// so it must never be accepted without the user confirming `fingerprint`.
    #[error("the host key changed to {fingerprint} (trusted key: {trusted_at})")]
    HostKeyChanged { fingerprint: String, trusted_at: String },

    #[error("host key verification failed: {0}")]
    HostKey(String),

    #[error("connection error: {0}")]
    Connection(String),

    #[error("protocol error: {0}")]
    Protocol(String),

    #[error(transparent)]
    Io(#[from] std::io::Error),
}
