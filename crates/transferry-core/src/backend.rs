use std::pin::Pin;

use async_trait::async_trait;
use serde::Serialize;
use tokio::io::{AsyncRead, AsyncWrite};

use crate::{Entry, Metadata, RemotePath, Result};

pub type BoxReader = Pin<Box<dyn AsyncRead + Send>>;
pub type BoxWriter = Pin<Box<dyn AsyncWrite + Send>>;

/// A connected remote file system.
///
/// Implementations map protocol errors onto [`crate::Error`] so callers can
/// react to `NotFound` or `PermissionDenied` without knowing the protocol.
#[async_trait]
pub trait Backend: Send + Sync {
    /// What this backend can do. Callers adapt to it instead of matching on
    /// the protocol.
    fn capabilities(&self) -> Capabilities;

    /// The directory a session starts in, e.g. the user's home on SFTP.
    async fn home(&self) -> Result<RemotePath> {
        Ok(RemotePath::root())
    }

    async fn list(&self, path: &RemotePath) -> Result<Vec<Entry>>;

    async fn stat(&self, path: &RemotePath) -> Result<Metadata>;

    /// Opens a file for reading, starting at `offset` bytes.
    async fn open_read(&self, path: &RemotePath, offset: u64) -> Result<BoxReader>;

    /// Opens a file for writing. Data is only guaranteed to be persisted once
    /// the writer has been shut down.
    async fn open_write(&self, path: &RemotePath, mode: WriteMode) -> Result<BoxWriter>;

    async fn create_dir(&self, path: &RemotePath) -> Result<()>;

    async fn remove_file(&self, path: &RemotePath) -> Result<()>;

    /// Removes an empty directory.
    async fn remove_dir(&self, path: &RemotePath) -> Result<()>;

    async fn rename(&self, from: &RemotePath, to: &RemotePath) -> Result<()>;

    /// Ends the session gracefully. Dropping a backend also closes it.
    async fn close(&self) -> Result<()> {
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WriteMode {
    /// Create the file or replace its contents.
    Overwrite,
    /// Append to an existing file, used to resume interrupted uploads.
    Append,
}

/// Feature flags of a backend.
///
/// Object stores like S3 have no real directories, no permissions and no
/// atomic rename, so the UI and transfer engine must not assume them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Capabilities {
    pub real_directories: bool,
    pub permissions: bool,
    pub symlinks: bool,
    pub atomic_rename: bool,
    pub resume_download: bool,
    pub resume_upload: bool,
}
