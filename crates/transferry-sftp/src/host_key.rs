use std::path::PathBuf;

use russh::client;
use russh::keys::{self, HashAlg, PublicKeyOrCertificate};

/// Verifies the server's host key against an OpenSSH `known_hosts` file.
///
/// Unknown hosts are rejected unless the caller passes the exact fingerprint
/// the user confirmed. Only then is the key recorded, so a man-in-the-middle
/// cannot slip in between showing the fingerprint and trusting it.
pub(crate) struct HostKeyVerifier {
    pub host: String,
    pub port: u16,
    pub known_hosts: PathBuf,
    pub trusted_fingerprint: Option<String>,
}

#[derive(Debug)]
pub(crate) enum HandshakeError {
    UnknownHost { fingerprint: String },
    KeyChanged { fingerprint: String, line: usize },
    Rejected(String),
    Ssh(russh::Error),
}

impl From<russh::Error> for HandshakeError {
    fn from(error: russh::Error) -> Self {
        Self::Ssh(error)
    }
}

impl From<HandshakeError> for transferry_core::Error {
    fn from(error: HandshakeError) -> Self {
        use transferry_core::Error;

        match error {
            HandshakeError::UnknownHost { fingerprint } => Error::UnknownHostKey { fingerprint },
            HandshakeError::KeyChanged { fingerprint, line } => Error::HostKey(format!(
                "the server now presents {fingerprint}, which does not match line {line} of known_hosts"
            )),
            HandshakeError::Rejected(reason) => Error::HostKey(reason),
            HandshakeError::Ssh(error) => Error::Connection(error.to_string()),
        }
    }
}

impl client::Handler for HostKeyVerifier {
    type Error = HandshakeError;

    async fn check_server_key(&mut self, server_key: &PublicKeyOrCertificate) -> Result<bool, Self::Error> {
        let PublicKeyOrCertificate::PublicKey { key, .. } = server_key else {
            return Err(HandshakeError::Rejected(
                "host certificates are not supported yet".into(),
            ));
        };
        let fingerprint = key.fingerprint(HashAlg::Sha256).to_string();

        match keys::check_known_hosts_path(&self.host, self.port, key, &self.known_hosts) {
            Ok(true) => Ok(true),
            Ok(false) if self.trusted_fingerprint.as_deref() == Some(fingerprint.as_str()) => {
                keys::known_hosts::learn_known_hosts_path(&self.host, self.port, key, &self.known_hosts)
                    .map_err(|error| HandshakeError::Rejected(format!("could not update known_hosts: {error}")))?;
                Ok(true)
            }
            Ok(false) => Err(HandshakeError::UnknownHost { fingerprint }),
            Err(keys::Error::KeyChanged { line }) => Err(HandshakeError::KeyChanged { fingerprint, line }),
            Err(error) => Err(HandshakeError::Rejected(format!("could not read known_hosts: {error}"))),
        }
    }
}
