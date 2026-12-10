use std::path::Path;

use russh::keys::agent::client::{AgentClient, AgentStream};
use transferry_core::{Error, Result};

pub(crate) type Agent = AgentClient<Box<dyn AgentStream + Send + Unpin>>;

/// The agent at `socket`, else the one `SSH_AUTH_SOCK` points to. macOS hands
/// that variable to apps started from the Finder too, but it names the system
/// agent there, not one from a password manager.
#[cfg(unix)]
pub(crate) async fn connect(socket: Option<&Path>) -> Result<Agent> {
    let agent = match socket {
        Some(socket) => AgentClient::connect_uds(socket).await,
        None => AgentClient::connect_env().await,
    };
    Ok(agent.map_err(|error| unreachable(socket, error))?.dynamic())
}

/// The pipe at `socket`, else the one `SSH_AUTH_SOCK` names, else the agent
/// that ships with Windows.
#[cfg(windows)]
pub(crate) async fn connect(socket: Option<&Path>) -> Result<Agent> {
    let pipe = match socket {
        Some(socket) => socket.as_os_str().to_owned(),
        None => std::env::var_os("SSH_AUTH_SOCK").unwrap_or_else(|| r"\\.\pipe\openssh-ssh-agent".into()),
    };
    let agent = AgentClient::connect_named_pipe(&pipe).await;
    Ok(agent.map_err(|error| unreachable(socket, error))?.dynamic())
}

fn unreachable(socket: Option<&Path>, error: russh::keys::Error) -> Error {
    match socket {
        Some(socket) => Error::Authentication(format!(
            "could not reach the SSH agent at {}: {error}",
            socket.display()
        )),
        None => self::error(error),
    }
}

pub(crate) fn error(error: russh::keys::Error) -> Error {
    Error::Authentication(format!("could not reach the SSH agent: {error}"))
}
