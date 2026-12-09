use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use russh::client::{self, AuthResult};
use russh::keys::{self, PrivateKeyWithHashAlg};
use russh_sftp::client::SftpSession;
use transferry_core::{Error, Result};

use crate::SftpBackend;
use crate::host_key::HostKeyVerifier;

#[derive(Debug, Clone)]
pub struct SftpConfig {
    pub host: String,
    pub port: u16,
    pub username: String,
    pub auth: Auth,
    /// The OpenSSH `known_hosts` file used to verify the server.
    pub known_hosts: PathBuf,
    /// Fingerprint (`SHA256:...`) of an unknown host key the user confirmed.
    pub trusted_fingerprint: Option<String>,
    /// Fingerprint of a changed host key the user confirmed. Its old
    /// `known_hosts` entries are replaced; any other new key is still rejected.
    pub replace_fingerprint: Option<String>,
}

#[derive(Clone)]
pub enum Auth {
    Password(String),
    PrivateKey { path: PathBuf, passphrase: Option<String> },
}

impl std::fmt::Debug for Auth {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Password(_) => f.write_str("Password(..)"),
            Self::PrivateKey { path, .. } => f.debug_struct("PrivateKey").field("path", path).finish_non_exhaustive(),
        }
    }
}

impl SftpConfig {
    /// `~/.ssh/known_hosts`, shared with the OpenSSH command line tools.
    pub fn default_known_hosts() -> Option<PathBuf> {
        std::env::home_dir().map(|home| home.join(".ssh").join("known_hosts"))
    }
}

impl SftpBackend {
    pub async fn connect(config: SftpConfig) -> Result<Self> {
        let ssh_config = Arc::new(client::Config {
            inactivity_timeout: None,
            keepalive_interval: Some(Duration::from_secs(30)),
            ..Default::default()
        });
        let verifier = HostKeyVerifier {
            host: config.host.clone(),
            port: config.port,
            known_hosts: config.known_hosts.clone(),
            trusted_fingerprint: config.trusted_fingerprint.clone(),
            replace_fingerprint: config.replace_fingerprint.clone(),
        };

        let mut handle = client::connect(ssh_config, (config.host.as_str(), config.port), verifier).await?;
        authenticate(&mut handle, &config).await?;

        let channel = handle.channel_open_session().await.map_err(connection_error)?;
        channel
            .request_subsystem(true, "sftp")
            .await
            .map_err(connection_error)?;
        let sftp = SftpSession::new(channel.into_stream())
            .await
            .map_err(|error| Error::Protocol(error.to_string()))?;

        Ok(Self::new(handle, sftp))
    }
}

async fn authenticate(handle: &mut client::Handle<HostKeyVerifier>, config: &SftpConfig) -> Result<()> {
    let result = match &config.auth {
        Auth::Password(password) => handle.authenticate_password(&config.username, password).await,
        Auth::PrivateKey { path, passphrase } => {
            let key = keys::load_secret_key(path, passphrase.as_deref())
                .map_err(|error| Error::Authentication(format!("could not load {}: {error}", path.display())))?;
            let hash_alg = handle
                .best_supported_rsa_hash()
                .await
                .map_err(connection_error)?
                .flatten();
            handle
                .authenticate_publickey(&config.username, PrivateKeyWithHashAlg::new(Arc::new(key), hash_alg))
                .await
        }
    }
    .map_err(connection_error)?;

    match result {
        AuthResult::Success => Ok(()),
        AuthResult::Failure { .. } => Err(Error::Authentication(format!(
            "the server rejected the credentials for {}",
            config.username
        ))),
    }
}

fn connection_error(error: russh::Error) -> Error {
    Error::Connection(error.to_string())
}
