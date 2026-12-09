use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use russh::client;
use russh::keys::{self, HashAlg, PublicKey, PublicKeyOrCertificate};

/// Verifies the server's host key against an OpenSSH `known_hosts` file.
///
/// Unknown and changed keys are rejected unless the caller passes the exact
/// fingerprint the user confirmed for that situation. Only then is the file
/// updated, so a man-in-the-middle cannot slip in between showing the
/// fingerprint and trusting it.
pub(crate) struct HostKeyVerifier {
    pub host: String,
    pub port: u16,
    pub known_hosts: PathBuf,
    pub trusted_fingerprint: Option<String>,
    pub replace_fingerprint: Option<String>,
}

#[derive(Debug)]
pub(crate) enum HandshakeError {
    UnknownHost { fingerprint: String },
    KeyChanged { fingerprint: String, trusted_at: String },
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
            HandshakeError::KeyChanged {
                fingerprint,
                trusted_at,
            } => Error::HostKeyChanged {
                fingerprint,
                trusted_at,
            },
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
        let confirmed = |approval: &Option<String>| approval.as_deref() == Some(fingerprint.as_str());

        match keys::check_known_hosts_path(&self.host, self.port, key, &self.known_hosts) {
            Ok(true) => Ok(true),
            Ok(false) if confirmed(&self.trusted_fingerprint) => {
                self.remember(key)?;
                Ok(true)
            }
            Ok(false) => Err(HandshakeError::UnknownHost { fingerprint }),
            Err(keys::Error::KeyChanged { .. }) if confirmed(&self.replace_fingerprint) => {
                forget_host(&self.host, self.port, &self.known_hosts)
                    .map_err(|error| rejected("could not update known_hosts", error))?;
                self.remember(key)?;
                Ok(true)
            }
            Err(keys::Error::KeyChanged { .. }) => {
                let lines = host_entry_lines(&self.host, self.port, &self.known_hosts)
                    .map_err(|error| rejected("could not read known_hosts", error))?;
                let trusted_at = match lines.first() {
                    Some(line) => format!("{}, line {line}", self.known_hosts.display()),
                    None => self.known_hosts.display().to_string(),
                };
                Err(HandshakeError::KeyChanged {
                    fingerprint,
                    trusted_at,
                })
            }
            Err(error) => Err(rejected("could not read known_hosts", error)),
        }
    }
}

impl HostKeyVerifier {
    fn remember(&self, key: &PublicKey) -> Result<(), HandshakeError> {
        keys::known_hosts::learn_known_hosts_path(&self.host, self.port, key, &self.known_hosts)
            .map_err(|error| rejected("could not update known_hosts", error))
    }
}

fn rejected(context: &str, error: impl std::fmt::Display) -> HandshakeError {
    HandshakeError::Rejected(format!("{context}: {error}"))
}

/// Real (1-based) line numbers of every `known_hosts` entry for this host,
/// hashed entries included.
///
/// russh does the host matching, but it numbers entries without counting
/// comment lines, so its numbers are translated back to lines of the file.
fn host_entry_lines(host: &str, port: u16, path: &Path) -> Result<Vec<usize>, keys::Error> {
    let entries: Vec<usize> = keys::known_hosts::known_host_keys_path(host, port, path)?
        .into_iter()
        .map(|(entry, _)| entry)
        .collect();
    let content = match fs::read_to_string(path) {
        Ok(content) => content,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error.into()),
    };

    let mut entry = 0;
    Ok(content
        .split_inclusive('\n')
        .enumerate()
        .filter_map(|(index, line)| {
            if line.starts_with('#') {
                return None;
            }
            entry += 1;
            entries.contains(&entry).then_some(index + 1)
        })
        .collect())
}

/// Removes every entry for this host, like `ssh-keygen -R`, keeping all other
/// lines byte for byte. Stale keys of other types would fail the next time the
/// server negotiates them, so they go too, and so does a line that lists this
/// host together with others.
fn forget_host(host: &str, port: u16, path: &Path) -> Result<(), keys::Error> {
    // Resolve symlinks so a dotfile-managed known_hosts stays a symlink.
    let path = fs::canonicalize(path)?;
    let lines = host_entry_lines(host, port, &path)?;
    if lines.is_empty() {
        return Ok(());
    }

    let kept: String = fs::read_to_string(&path)?
        .split_inclusive('\n')
        .enumerate()
        .filter(|(index, _)| !lines.contains(&(index + 1)))
        .map(|(_, line)| line)
        .collect();

    let temporary = path.with_file_name(".known_hosts.transferry-tmp");
    fs::write(&temporary, kept)?;
    fs::set_permissions(&temporary, fs::metadata(&path)?.permissions())?;
    fs::rename(&temporary, &path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY_A: &str = "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIBCtwGuhIUnI0TENv6c1XLVCemvURckZwqwvzY7Dm/O3";
    const KEY_B: &str = "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIPnfxfc0T/h4zh+F2mVkvxq7Sj/oVnDcwqxR9ITZqihJ";
    /// `example.com`, hashed by `ssh-keygen -H`.
    const HASHED_EXAMPLE: &str = "|1|eNoPa/tsEXXBYAxqElXNL6g6cn4=|KGMpX/nDByUUpIbaUpXF9kBle9A=";

    fn known_hosts(name: &str, content: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("transferry-host-key-{}-{name}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("known_hosts");
        fs::write(&path, content).unwrap();
        path
    }

    fn sample() -> String {
        format!(
            "# managed by hand\n\
             example.com {KEY_A}\n\
             other.org {KEY_A}\n\
             \n\
             # staging\n\
             [example.com]:2222 {KEY_B}\n\
             {HASHED_EXAMPLE} {KEY_B}\n\
             other.org,example.com {KEY_B}\n"
        )
    }

    #[test]
    fn finds_entries_by_real_line_number_despite_comments() {
        let path = known_hosts("lines", &sample());
        assert_eq!(host_entry_lines("example.com", 22, &path).unwrap(), vec![2, 7, 8]);
        assert_eq!(host_entry_lines("example.com", 2222, &path).unwrap(), vec![6]);
        assert_eq!(host_entry_lines("missing.net", 22, &path).unwrap(), Vec::<usize>::new());
    }

    #[test]
    fn forgetting_a_host_keeps_every_other_line_untouched() {
        let path = known_hosts("forget", &sample());
        forget_host("example.com", 22, &path).unwrap();

        let expected = format!(
            "# managed by hand\n\
             other.org {KEY_A}\n\
             \n\
             # staging\n\
             [example.com]:2222 {KEY_B}\n"
        );
        assert_eq!(fs::read_to_string(&path).unwrap(), expected);
    }

    #[test]
    fn forgetting_an_unknown_host_changes_nothing() {
        let path = known_hosts("unknown", &sample());
        forget_host("missing.net", 22, &path).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), sample());
    }

    #[test]
    fn missing_known_hosts_file_has_no_entries() {
        let path = std::env::temp_dir()
            .join("transferry-host-key-does-not-exist")
            .join("known_hosts");
        assert!(host_entry_lines("example.com", 22, &path).unwrap().is_empty());
    }
}
