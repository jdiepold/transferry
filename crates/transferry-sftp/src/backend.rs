use std::io::SeekFrom;

use async_trait::async_trait;
use russh::Disconnect;
use russh::client::Handle;
use russh_sftp::client::SftpSession;
use russh_sftp::client::error::Error as SftpError;
use russh_sftp::protocol::{FileAttributes, FileType, OpenFlags, StatusCode};
use tokio::io::AsyncSeekExt;
use transferry_core::{
    Backend, BoxReader, BoxWriter, Capabilities, Entry, EntryKind, Error, Metadata, RemotePath, Result, WriteMode,
};

use crate::host_key::HostKeyVerifier;

pub struct SftpBackend {
    // Dropping the handle closes the SSH connection, so it lives as long as
    // the SFTP session that runs on top of it.
    ssh: Handle<HostKeyVerifier>,
    sftp: SftpSession,
}

impl SftpBackend {
    pub(crate) fn new(ssh: Handle<HostKeyVerifier>, sftp: SftpSession) -> Self {
        Self { ssh, sftp }
    }
}

#[async_trait]
impl Backend for SftpBackend {
    fn capabilities(&self) -> Capabilities {
        Capabilities {
            real_directories: true,
            permissions: true,
            symlinks: true,
            atomic_rename: true,
            resume_download: true,
            resume_upload: true,
        }
    }

    async fn home(&self) -> Result<RemotePath> {
        let home = self
            .sftp
            .canonicalize(".")
            .await
            .map_err(|error| sftp_error(&RemotePath::root(), error))?;
        RemotePath::parse(&home)
    }

    async fn list(&self, path: &RemotePath) -> Result<Vec<Entry>> {
        let entries = self
            .sftp
            .read_dir(path.as_str())
            .await
            .map_err(|error| sftp_error(path, error))?;

        entries
            .filter(|entry| !matches!(entry.file_name().as_str(), "." | ".."))
            .map(|entry| {
                let name = entry.file_name();
                Ok(Entry {
                    path: path.join(&name)?,
                    name,
                    metadata: metadata(&entry.metadata()),
                })
            })
            .collect()
    }

    async fn stat(&self, path: &RemotePath) -> Result<Metadata> {
        let attributes = self
            .sftp
            .metadata(path.as_str())
            .await
            .map_err(|error| sftp_error(path, error))?;
        Ok(metadata(&attributes))
    }

    async fn symlink_metadata(&self, path: &RemotePath) -> Result<Metadata> {
        let attributes = self
            .sftp
            .symlink_metadata(path.as_str())
            .await
            .map_err(|error| sftp_error(path, error))?;
        Ok(metadata(&attributes))
    }

    async fn open_read(&self, path: &RemotePath, offset: u64) -> Result<BoxReader> {
        let mut file = self
            .sftp
            .open(path.as_str())
            .await
            .map_err(|error| sftp_error(path, error))?;
        if offset > 0 {
            file.seek(SeekFrom::Start(offset)).await?;
        }
        Ok(Box::pin(file))
    }

    async fn open_write(&self, path: &RemotePath, mode: WriteMode) -> Result<BoxWriter> {
        let file = match mode {
            WriteMode::Overwrite => self.sftp.create(path.as_str()).await,
            WriteMode::Append => {
                self.sftp
                    .open_with_flags(path.as_str(), OpenFlags::WRITE | OpenFlags::CREATE)
                    .await
            }
            WriteMode::CreateNew => {
                self.sftp
                    .open_with_flags(path.as_str(), OpenFlags::WRITE | OpenFlags::CREATE | OpenFlags::EXCLUDE)
                    .await
            }
        };
        let mut file = match file {
            Ok(file) => file,
            Err(error) => return Err(self.creation_error(path, error).await),
        };

        // OpenSSH ignores the APPEND flag for positioned writes, so seek explicitly.
        if mode == WriteMode::Append {
            let size = self.stat(path).await?.size.unwrap_or(0);
            file.seek(SeekFrom::Start(size)).await?;
        }
        Ok(Box::pin(file))
    }

    async fn create_dir(&self, path: &RemotePath) -> Result<()> {
        match self.sftp.create_dir(path.as_str()).await {
            Ok(()) => Ok(()),
            Err(error) => Err(self.creation_error(path, error).await),
        }
    }

    async fn remove_file(&self, path: &RemotePath) -> Result<()> {
        self.sftp
            .remove_file(path.as_str())
            .await
            .map_err(|error| sftp_error(path, error))
    }

    async fn remove_dir(&self, path: &RemotePath) -> Result<()> {
        self.sftp
            .remove_dir(path.as_str())
            .await
            .map_err(|error| sftp_error(path, error))
    }

    async fn rename(&self, from: &RemotePath, to: &RemotePath) -> Result<()> {
        // SFTPv3 leaves it to the server whether an existing target is replaced
        // (OpenSSH refuses, others overwrite), so check first. A rename that only
        // changes the case would find itself on a case-insensitive file system.
        let case_change = from.as_str().eq_ignore_ascii_case(to.as_str());
        if !case_change && self.sftp.symlink_metadata(to.as_str()).await.is_ok() {
            return Err(Error::AlreadyExists(to.clone()));
        }
        self.sftp
            .rename(from.as_str(), to.as_str())
            .await
            .map_err(|error| sftp_error(from, error))
    }

    async fn close(&self) -> Result<()> {
        // Best effort: the server may already have dropped the connection.
        let _ = self.sftp.close().await;
        self.ssh
            .disconnect(Disconnect::ByApplication, "", "en")
            .await
            .map_err(|error| Error::Connection(error.to_string()))
    }
}

impl SftpBackend {
    /// SFTPv3 has no status code for an existing target: OpenSSH reports a
    /// generic failure, so look whether something is in the way.
    async fn creation_error(&self, path: &RemotePath, error: SftpError) -> Error {
        let generic = matches!(&error, SftpError::Status(status) if status.status_code == StatusCode::Failure);
        if generic && self.sftp.symlink_metadata(path.as_str()).await.is_ok() {
            return Error::AlreadyExists(path.clone());
        }
        sftp_error(path, error)
    }
}

fn metadata(attributes: &FileAttributes) -> Metadata {
    Metadata {
        kind: match attributes.file_type() {
            FileType::Dir => EntryKind::Directory,
            FileType::File => EntryKind::File,
            FileType::Symlink => EntryKind::Symlink,
            FileType::Other => EntryKind::Other,
        },
        size: attributes.size,
        modified: attributes.modified().ok(),
        permissions: attributes.permissions.map(|mode| mode & 0o7777),
    }
}

fn sftp_error(path: &RemotePath, error: SftpError) -> Error {
    match error {
        SftpError::Status(status) => match status.status_code {
            StatusCode::NoSuchFile => Error::NotFound(path.clone()),
            StatusCode::PermissionDenied => Error::PermissionDenied(path.clone()),
            StatusCode::NoConnection | StatusCode::ConnectionLost => Error::Connection(status.error_message),
            _ => Error::Protocol(format!("{path}: {}", status.error_message)),
        },
        SftpError::IO(message) | SftpError::Limited(message) | SftpError::UnexpectedBehavior(message) => {
            Error::Protocol(format!("{path}: {message}"))
        }
        SftpError::Timeout => Error::Connection("the server did not respond in time".into()),
        SftpError::UnexpectedPacket => Error::Protocol(format!("{path}: unexpected packet")),
    }
}
