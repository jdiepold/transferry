use russh::keys::agent::client::{AgentClient, AgentStream};
use transferry_core::{Error, Result};

pub(crate) type Agent = AgentClient<Box<dyn AgentStream + Send + Unpin>>;

/// The agent `SSH_AUTH_SOCK` points to. macOS hands that variable to apps
/// started from the Finder too, so this also works outside a terminal.
#[cfg(unix)]
pub(crate) async fn connect() -> Result<Agent> {
    Ok(AgentClient::connect_env().await.map_err(error)?.dynamic())
}

/// The agent `SSH_AUTH_SOCK` names, else the one that ships with Windows.
#[cfg(windows)]
pub(crate) async fn connect() -> Result<Agent> {
    let pipe = std::env::var("SSH_AUTH_SOCK").unwrap_or_else(|_| r"\\.\pipe\openssh-ssh-agent".into());
    Ok(AgentClient::connect_named_pipe(pipe).await.map_err(error)?.dynamic())
}

pub(crate) fn error(error: russh::keys::Error) -> Error {
    Error::Authentication(format!("could not reach the SSH agent: {error}"))
}
