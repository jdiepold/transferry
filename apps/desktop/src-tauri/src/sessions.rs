use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, State};
use tokio::sync::RwLock;
use transferry_core::{Backend, EntryKind, Metadata, RemotePath};
use transferry_sftp::{Auth, SftpBackend, SftpConfig};
use transferry_transfer::Transfers;

use crate::error::CommandError;

pub type SessionId = u32;

/// Transfers that run at the same time on one connection. Most servers are
/// happy with a few; more mainly helps with many small files.
const CONCURRENT_TRANSFERS: usize = 3;

/// Open connections, keyed by an id the frontend holds on to.
#[derive(Default)]
pub struct Sessions {
    next_id: AtomicU32,
    open: RwLock<HashMap<SessionId, Arc<Session>>>,
}

pub struct Session {
    pub backend: Arc<dyn Backend>,
    pub transfers: Transfers,
}

impl Sessions {
    pub async fn get(&self, id: SessionId) -> Result<Arc<Session>, CommandError> {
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

/// A file or directory as the frontend lists it, local or remote.
#[derive(Serialize)]
pub struct DirEntry {
    pub name: String,
    pub path: String,
    pub kind: EntryKind,
    pub size: Option<u64>,
    /// Unix timestamp in seconds.
    pub modified: Option<u64>,
    pub permissions: Option<u32>,
}

impl DirEntry {
    pub fn new(name: String, path: String, metadata: &Metadata) -> Self {
        Self {
            name,
            path,
            kind: metadata.kind,
            size: metadata.size,
            modified: metadata.modified.and_then(unix_seconds),
            permissions: metadata.permissions,
        }
    }
}

fn unix_seconds(time: SystemTime) -> Option<u64> {
    time.duration_since(UNIX_EPOCH).ok().map(|duration| duration.as_secs())
}

#[tauri::command]
pub async fn connect(
    request: ConnectRequest,
    app: AppHandle,
    sessions: State<'_, Sessions>,
) -> Result<SessionInfo, CommandError> {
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
    let backend: Arc<dyn Backend> = Arc::new(backend);
    let (transfers, events) = Transfers::new(backend.clone(), CONCURRENT_TRANSFERS);
    crate::transfers::forward_events(app, id, events);

    let session = Arc::new(Session { backend, transfers });
    sessions.open.write().await.insert(id, session);
    Ok(SessionInfo { id, label, home })
}

#[tauri::command]
pub async fn disconnect(session_id: SessionId, sessions: State<'_, Sessions>) -> Result<(), CommandError> {
    let session = sessions.open.write().await.remove(&session_id);
    if let Some(session) = session {
        session.transfers.cancel_all();
        session.backend.close().await?;
    }
    Ok(())
}

#[tauri::command]
pub async fn list_directory(
    session_id: SessionId,
    path: String,
    sessions: State<'_, Sessions>,
) -> Result<Vec<DirEntry>, CommandError> {
    let session = sessions.get(session_id).await?;
    let entries = session.backend.list(&RemotePath::parse(&path)?).await?;

    Ok(entries
        .into_iter()
        .map(|entry| DirEntry::new(entry.name, entry.path.to_string(), &entry.metadata))
        .collect())
}
