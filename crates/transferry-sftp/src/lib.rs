//! SFTP backend for Transferry, built on the pure-Rust `russh` stack so it
//! needs neither OpenSSL nor libssh2 and builds the same on macOS and Windows.

mod backend;
mod connect;
mod host_key;
mod key;

pub use backend::SftpBackend;
pub use connect::{Auth, SftpConfig};
pub use key::key_needs_passphrase;
