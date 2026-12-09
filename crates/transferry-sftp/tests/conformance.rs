//! Runs the shared conformance suite against a real SFTP server.
//!
//! Start one with `docker compose -f docker/compose.yml up -d sftp`, then run
//! `TRANSFERRY_TEST_SFTP=1 cargo test -p transferry-sftp`. Without the
//! variable the tests are skipped so `cargo test` works offline.

use std::env;
use std::path::PathBuf;

use transferry_core::{Backend, Error, RemotePath};
use transferry_sftp::{Auth, SftpBackend, SftpConfig};

fn config(known_hosts: PathBuf) -> Option<SftpConfig> {
    env::var_os("TRANSFERRY_TEST_SFTP")?;
    let var = |name: &str, default: &str| env::var(name).unwrap_or_else(|_| default.into());

    Some(SftpConfig {
        host: var("TRANSFERRY_TEST_SFTP_HOST", "127.0.0.1"),
        port: var("TRANSFERRY_TEST_SFTP_PORT", "2222").parse().unwrap(),
        username: var("TRANSFERRY_TEST_SFTP_USER", "transferry"),
        auth: Auth::Password(var("TRANSFERRY_TEST_SFTP_PASSWORD", "transferry")),
        known_hosts,
        trusted_fingerprint: None,
    })
}

fn temp_known_hosts() -> PathBuf {
    let dir = env::temp_dir().join(format!("transferry-known-hosts-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("known_hosts");
    let _ = std::fs::remove_file(&path);
    path
}

/// Connects the way the desktop app does on first contact: the unknown host
/// is rejected, the user confirms the fingerprint, the key is remembered.
async fn connect_trusting_first_use(config: SftpConfig) -> SftpBackend {
    let fingerprint = match SftpBackend::connect(config.clone()).await {
        Err(Error::UnknownHostKey { fingerprint }) => fingerprint,
        Err(other) => panic!("expected an unknown host key, got {other}"),
        Ok(_) => panic!("an unknown host must not be trusted silently"),
    };
    assert!(fingerprint.starts_with("SHA256:"));

    SftpBackend::connect(SftpConfig {
        trusted_fingerprint: Some(fingerprint),
        ..config
    })
    .await
    .expect("connect with the confirmed fingerprint")
}

#[tokio::test]
async fn passes_the_conformance_suite() {
    let Some(config) = config(temp_known_hosts()) else {
        eprintln!("skipped: set TRANSFERRY_TEST_SFTP=1 to run against a test server");
        return;
    };
    let backend = connect_trusting_first_use(config).await;

    let scratch = RemotePath::parse(&env::var("TRANSFERRY_TEST_SFTP_DIR").unwrap_or("/upload".into())).unwrap();
    transferry_testkit::run_conformance(&backend, &scratch).await;
    backend.close().await.unwrap();
}

#[tokio::test]
async fn remembers_trusted_hosts_and_rejects_wrong_passwords() {
    let known_hosts = temp_known_hosts().with_file_name("known_hosts_auth");
    let _ = std::fs::remove_file(&known_hosts);
    let Some(config) = config(known_hosts) else {
        return;
    };
    connect_trusting_first_use(config.clone()).await.close().await.unwrap();

    let reconnected = SftpBackend::connect(config.clone())
        .await
        .expect("known host connects without prompt");
    reconnected.close().await.unwrap();

    let wrong_password = SftpConfig {
        auth: Auth::Password("wrong".into()),
        ..config
    };
    assert!(matches!(
        SftpBackend::connect(wrong_password).await,
        Err(Error::Authentication(_))
    ));
}
