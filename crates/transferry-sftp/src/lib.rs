//! SFTP backend for Transferry, built on the pure-Rust `russh` stack so it
//! needs neither OpenSSL nor libssh2 and builds the same on macOS and Windows.

mod agent;
mod backend;
mod connect;
mod host_key;
mod key;
mod ssh_config;

pub use backend::SftpBackend;
pub use connect::{Auth, SftpConfig};
pub use key::key_needs_passphrase;
pub use ssh_config::{SshHost, agent_socket, default_ssh_config, expand_home, read_ssh_config, ssh_config_for};
