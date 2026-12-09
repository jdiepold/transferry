use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};
use tauri::State;
use tokio::sync::RwLock;
use transferry_core::{Backend, EntryKind, RemotePath};
use transferry_sftp::{Auth, SftpBackend, SftpConfig};

use crate::error::CommandError;

type SessionId = u32;

/// Open connections, keyed by an id the frontend holds on to.
#[derive(Default)]
pub struct Sessions {
    next_id: AtomicU32,
    open: RwLock<HashMap<SessionId, Arc<dyn Backend>>>,
}

impl Sessions {
    async fn get(&self, id: SessionId) -> Result<Arc<dyn Backend>, CommandError> {
        self.open
            .read()
            .await
            .get(&id)
            .cloned()
            .ok_or_else(|| CommandError::other("this connection has been closed"))
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectRequest {
    host: String,
    port: u16,
    username: String,
    password: String,
    trusted_fingerprint: Option<String>,
    replace_fingerprint: Option<String>,
}

#[derive(Serialize)]
pub struct SessionInfo {
    id: SessionId,
    label: String,
    home: RemotePath,
}

#[derive(Serialize)]
pub struct DirEntry {
    name: String,
    path: RemotePath,
    kind: EntryKind,
    size: Option<u64>,
    modified: Option<u64>,
}

#[tauri::command]
pub async fn connect(request: ConnectRequest, sessions: State<'_, Sessions>) -> Result<SessionInfo, CommandError> {
    let known_hosts =
        SftpConfig::default_known_hosts().ok_or_else(|| CommandError::other("could not find the home directory"))?;
    let label = format!("{}@{}", request.username, request.host);

    let backend = SftpBackend::connect(SftpConfig {
        host: request.host,
        port: request.port,
        username: request.username,
        auth: Auth::Password(request.password),
        known_hosts,
        trusted_fingerprint: request.trusted_fingerprint,
        replace_fingerprint: request.replace_fingerprint,
    })
    .await?;
    let home = backend.home().await?;

    let id = sessions.next_id.fetch_add(1, Ordering::Relaxed);
    sessions.open.write().await.insert(id, Arc::new(backend));
    Ok(SessionInfo { id, label, home })
}

#[tauri::command]
pub async fn disconnect(session_id: SessionId, sessions: State<'_, Sessions>) -> Result<(), CommandError> {
    if let Some(backend) = sessions.open.write().await.remove(&session_id) {
        backend.close().await?;
    }
    Ok(())
}

#[tauri::command]
pub async fn list_directory(
    session_id: SessionId,
    path: String,
    sessions: State<'_, Sessions>,
) -> Result<Vec<DirEntry>, CommandError> {
    let backend = sessions.get(session_id).await?;
    let entries = backend.list(&RemotePath::parse(&path)?).await?;

    Ok(entries
        .into_iter()
        .map(|entry| DirEntry {
            modified: entry
                .metadata
                .modified
                .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
                .map(|duration| duration.as_secs()),
            size: entry.metadata.size,
            kind: entry.metadata.kind,
            path: entry.path,
            name: entry.name,
        })
        .collect())
}
