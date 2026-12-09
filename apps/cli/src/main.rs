use std::io::Write;
use std::path::PathBuf;

use anyhow::{Context, Result, bail};
use clap::{Parser, Subcommand};
use tokio::io::AsyncWriteExt;
use transferry_core::{Backend, EntryKind, Error, RemotePath, WriteMode};
use transferry_sftp::{Auth, SftpBackend, SftpConfig};
use url::Url;

/// Transfer files over SFTP from the command line.
#[derive(Parser)]
#[command(version)]
struct Cli {
    /// Private key used instead of a password.
    #[arg(short, long, global = true)]
    identity: Option<PathBuf>,

    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// List a remote directory, e.g. `transferry ls sftp://user@host/var/www`.
    Ls { url: String },
    /// Download a remote file.
    Get { url: String, local: Option<PathBuf> },
    /// Upload a local file.
    Put { local: PathBuf, url: String },
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();
    match &cli.command {
        Command::Ls { url } => {
            let (backend, path) = connect(url, &cli).await?;
            for entry in backend.list(&path).await? {
                let marker = if entry.metadata.kind == EntryKind::Directory {
                    "/"
                } else {
                    ""
                };
                let size = entry.metadata.size.map(|size| size.to_string()).unwrap_or_default();
                println!("{size:>12}  {}{marker}", entry.name);
            }
            backend.close().await?;
        }
        Command::Get { url, local } => {
            let (backend, path) = connect(url, &cli).await?;
            let local = match local {
                Some(local) => local.clone(),
                None => PathBuf::from(path.file_name().context("the URL must point to a file")?),
            };
            let mut reader = backend.open_read(&path, 0).await?;
            let mut file = tokio::fs::File::create(&local).await?;
            let bytes = tokio::io::copy(&mut reader, &mut file).await?;
            file.flush().await?;
            println!("{path} -> {} ({bytes} bytes)", local.display());
            backend.close().await?;
        }
        Command::Put { local, url } => {
            let (backend, path) = connect(url, &cli).await?;
            let mut file = tokio::fs::File::open(local).await?;
            let mut writer = backend.open_write(&path, WriteMode::Overwrite).await?;
            let bytes = tokio::io::copy(&mut file, &mut writer).await?;
            writer.shutdown().await?;
            println!("{} -> {path} ({bytes} bytes)", local.display());
            backend.close().await?;
        }
    }
    Ok(())
}

async fn connect(url: &str, cli: &Cli) -> Result<(SftpBackend, RemotePath)> {
    let url = Url::parse(url).with_context(|| format!("invalid URL {url}"))?;
    if url.scheme() != "sftp" {
        bail!("unsupported scheme {}://, only sftp:// is available yet", url.scheme());
    }
    let host = url.host_str().context("the URL needs a host")?.to_owned();
    let username = match url.username() {
        "" => std::env::var("USER").context("the URL needs a user, e.g. sftp://user@host/")?,
        user => user.to_owned(),
    };
    let auth = match &cli.identity {
        Some(path) => Auth::PrivateKey {
            path: path.clone(),
            passphrase: None,
        },
        None => Auth::Password(match std::env::var("TRANSFERRY_PASSWORD") {
            Ok(password) => password,
            Err(_) => rpassword::prompt_password(format!("Password for {username}@{host}: "))?,
        }),
    };
    let config = SftpConfig {
        port: url.port().unwrap_or(22),
        host,
        username,
        auth,
        known_hosts: SftpConfig::default_known_hosts().context("could not find the home directory")?,
        trusted_fingerprint: None,
        replace_fingerprint: None,
    };
    let path = RemotePath::parse(&percent_decode(url.path()))?;

    let backend = match SftpBackend::connect(config.clone()).await {
        Err(Error::UnknownHostKey { fingerprint }) => {
            if !confirm_new_host(&config.host, &fingerprint)? {
                bail!("host key not trusted");
            }
            SftpBackend::connect(SftpConfig {
                trusted_fingerprint: Some(fingerprint),
                ..config
            })
            .await?
        }
        Err(Error::HostKeyChanged {
            fingerprint,
            trusted_at,
        }) => {
            if !confirm_changed_host(&config.host, &fingerprint, &trusted_at)? {
                bail!("host key changed and was not replaced");
            }
            SftpBackend::connect(SftpConfig {
                replace_fingerprint: Some(fingerprint),
                ..config
            })
            .await?
        }
        result => result?,
    };
    Ok((backend, path))
}

fn confirm_new_host(host: &str, fingerprint: &str) -> Result<bool> {
    eprintln!("The authenticity of host '{host}' can't be established.");
    eprintln!("Key fingerprint is {fingerprint}.");
    let answer = ask("Trust this host and remember it in known_hosts? [y/N] ")?;
    Ok(matches!(answer.as_str(), "y" | "yes"))
}

fn confirm_changed_host(host: &str, fingerprint: &str, trusted_at: &str) -> Result<bool> {
    eprintln!("WARNING: the host key of '{host}' has changed!");
    eprintln!("This is expected after a reinstall or a recreated container,");
    eprintln!("but it can also mean someone is intercepting the connection.");
    eprintln!("Trusted key: {trusted_at}");
    eprintln!("New key fingerprint: {fingerprint}");
    Ok(ask("Type 'replace' to replace the trusted key: ")? == "replace")
}

fn ask(question: &str) -> Result<String> {
    eprint!("{question}");
    std::io::stderr().flush()?;
    let mut answer = String::new();
    std::io::stdin().read_line(&mut answer)?;
    Ok(answer.trim().to_lowercase())
}

fn percent_decode(path: &str) -> String {
    percent_encoding::percent_decode_str(path)
        .decode_utf8_lossy()
        .into_owned()
}
