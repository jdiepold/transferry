use std::path::Path;

use russh::keys::{self, PrivateKey};
use transferry_core::{Error, Result};

/// Whether the private key file is encrypted, so a caller only looks up a
/// stored passphrase (and maybe triggers a keychain prompt) when it is needed.
pub fn key_needs_passphrase(path: &Path) -> Result<bool> {
    match keys::load_secret_key(path, None) {
        Ok(_) => Ok(false),
        Err(keys::Error::KeyIsEncrypted) => Ok(true),
        Err(error) => Err(unreadable(path, error)),
    }
}

pub(crate) fn load_key(path: &Path, passphrase: Option<&str>) -> Result<PrivateKey> {
    // Decoding without the passphrase first tells a wrong passphrase apart
    // from a broken file, and ignores a passphrase given for a plain key.
    match keys::load_secret_key(path, None) {
        Ok(key) => Ok(key),
        Err(keys::Error::KeyIsEncrypted) => {
            let Some(passphrase) = passphrase else {
                return Err(Error::KeyPassphrase(format!(
                    "the key {} is protected by a passphrase",
                    path.display()
                )));
            };
            keys::load_secret_key(path, Some(passphrase))
                .map_err(|_| Error::KeyPassphrase(format!("wrong passphrase for the key {}", path.display())))
        }
        Err(error) => Err(unreadable(path, error)),
    }
}

fn unreadable(path: &Path, error: keys::Error) -> Error {
    Error::Authentication(format!("could not load the key {}: {error}", path.display()))
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use russh::keys::ssh_key::private::Ed25519Keypair;
    use russh::keys::ssh_key::{Cipher, Kdf, LineEnding};

    use super::*;

    fn scratch_key(name: &str, passphrase: Option<&str>) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("transferry-keys-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut key = PrivateKey::from(Ed25519Keypair::from_seed(&[7; 32]));
        if let Some(passphrase) = passphrase {
            let kdf = Kdf::Bcrypt {
                salt: vec![1; 16],
                rounds: 4,
            };
            key = key.encrypt_with(Cipher::Aes256Ctr, kdf, 42, passphrase).unwrap();
        }
        let path = dir.join(name);
        std::fs::write(&path, key.to_openssh(LineEnding::LF).unwrap().as_bytes()).unwrap();
        path
    }

    #[test]
    fn plain_keys_load_without_and_despite_a_passphrase() {
        let path = scratch_key("plain", None);
        assert!(!key_needs_passphrase(&path).unwrap());
        load_key(&path, None).unwrap();
        load_key(&path, Some("unused")).unwrap();
    }

    #[test]
    fn encrypted_keys_need_the_right_passphrase() {
        let path = scratch_key("encrypted", Some("correct horse"));
        assert!(key_needs_passphrase(&path).unwrap());
        assert!(matches!(load_key(&path, None), Err(Error::KeyPassphrase(message)) if message.contains("protected")));
        assert!(
            matches!(load_key(&path, Some("wrong")), Err(Error::KeyPassphrase(message)) if message.contains("wrong"))
        );
        let key = load_key(&path, Some("correct horse")).unwrap();
        assert!(!key.is_encrypted());
    }

    #[test]
    fn missing_or_broken_files_are_authentication_errors() {
        let missing = std::env::temp_dir().join("transferry-keys-does-not-exist");
        assert!(matches!(key_needs_passphrase(&missing), Err(Error::Authentication(_))));

        let broken = scratch_key("broken", None);
        std::fs::write(&broken, "not a key").unwrap();
        assert!(matches!(load_key(&broken, None), Err(Error::Authentication(_))));
    }
}
