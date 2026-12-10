//! Creating, renaming, moving and deleting files, on the server and on this computer.
//!
//! New names always arrive as a single name plus the folder they belong in, so a
//! name like `../x` cannot reach outside that folder.

use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};

use tauri::State;
use tokio::io::AsyncWriteExt;
use transferry_core::{RemotePath, WriteMode};

use crate::error::CommandError;
use crate::sessions::{SessionId, Sessions};
use crate::transfers::safe_file_name;

/// Returns the path of the new directory.
#[tauri::command]
pub async fn create_remote_directory(
    session_id: SessionId,
    directory: String,
    name: String,
    sessions: State<'_, Sessions>,
) -> Result<String, CommandError> {
    let session = sessions.get(session_id).await?;
    let path = RemotePath::parse(&directory)?.join(&name)?;
    session.backend.create_dir(&path).await?;
    Ok(path.to_string())
}

/// Creates an empty file and returns its path. Never touches an existing file.
#[tauri::command]
pub async fn create_remote_file(
    session_id: SessionId,
    directory: String,
    name: String,
    sessions: State<'_, Sessions>,
) -> Result<String, CommandError> {
    let session = sessions.get(session_id).await?;
    let path = RemotePath::parse(&directory)?.join(&name)?;
    let mut writer = session.backend.open_write(&path, WriteMode::CreateNew).await?;
    writer
        .shutdown()
        .await
        .map_err(|error| CommandError::other(format!("{path}: {error}")))?;
    Ok(path.to_string())
}

/// Gives a file or directory a new name in the same directory and returns its new path.
#[tauri::command]
pub async fn rename_remote(
    session_id: SessionId,
    path: String,
    new_name: String,
    sessions: State<'_, Sessions>,
) -> Result<String, CommandError> {
    let session = sessions.get(session_id).await?;
    let from = RemotePath::parse(&path)?;
    let parent = from
        .parent()
        .ok_or_else(|| CommandError::other("the root directory cannot be renamed"))?;
    let to = parent.join(&new_name)?;
    if to != from {
        session.backend.rename(&from, &to).await?;
    }
    Ok(to.to_string())
}

/// Moves files and directories into `directory`, keeping their names. Stops
/// at the first one that fails; the ones before it stay moved.
#[tauri::command]
pub async fn move_remote(
    session_id: SessionId,
    paths: Vec<String>,
    directory: String,
    sessions: State<'_, Sessions>,
) -> Result<(), CommandError> {
    let session = sessions.get(session_id).await?;
    let directory = RemotePath::parse(&directory)?;
    for path in paths {
        let from = RemotePath::parse(&path)?;
        let Some(name) = from.file_name() else {
            return Err(CommandError::other("the root directory cannot be moved"));
        };
        if from.parent().as_ref() == Some(&directory) {
            continue;
        }
        if directory == from || directory.is_inside(&from) {
            return Err(CommandError::other(format!("{from} cannot be moved into itself")));
        }
        session.backend.rename(&from, &directory.join(name)?).await?;
    }
    Ok(())
}

/// Deletes files and directories with everything inside them, permanently.
#[tauri::command]
pub async fn delete_remote(
    session_id: SessionId,
    paths: Vec<String>,
    sessions: State<'_, Sessions>,
) -> Result<(), CommandError> {
    let session = sessions.get(session_id).await?;
    for path in paths {
        session.backend.remove_all(&RemotePath::parse(&path)?).await?;
    }
    Ok(())
}

#[tauri::command]
pub async fn create_local_directory(directory: PathBuf, name: String) -> Result<String, CommandError> {
    blocking(move || {
        let path = directory.join(safe_file_name(&name)?);
        fs::create_dir(&path).map_err(|error| CommandError::local(&path, &error))?;
        Ok(path.to_string_lossy().into_owned())
    })
    .await
}

#[tauri::command]
pub async fn create_local_file(directory: PathBuf, name: String) -> Result<String, CommandError> {
    blocking(move || {
        let path = directory.join(safe_file_name(&name)?);
        File::create_new(&path).map_err(|error| CommandError::local(&path, &error))?;
        Ok(path.to_string_lossy().into_owned())
    })
    .await
}

#[tauri::command]
pub async fn rename_local(path: PathBuf, new_name: String) -> Result<String, CommandError> {
    blocking(move || rename_local_blocking(&path, &new_name).map(|to| to.to_string_lossy().into_owned())).await
}

#[tauri::command]
pub async fn move_local(paths: Vec<PathBuf>, directory: PathBuf) -> Result<(), CommandError> {
    blocking(move || {
        for path in &paths {
            move_local_blocking(path, &directory)?;
        }
        Ok(())
    })
    .await
}

/// Moves files and folders to the Trash or Recycle Bin, so a slip can be undone there.
#[tauri::command]
pub async fn trash_local(paths: Vec<PathBuf>) -> Result<(), CommandError> {
    blocking(move || trash::delete_all(&paths).map_err(|error| CommandError::other(error.to_string()))).await
}

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, CommandError> + Send + 'static,
) -> Result<T, CommandError> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|error| CommandError::other(error.to_string()))?
}

fn rename_local_blocking(from: &Path, new_name: &str) -> Result<PathBuf, CommandError> {
    let parent = from
        .parent()
        .ok_or_else(|| CommandError::other(format!("{} cannot be renamed", from.display())))?;
    let to = parent.join(safe_file_name(new_name)?);
    if to == from {
        return Ok(to);
    }
    // On case-insensitive file systems, the default on macOS and Windows, a
    // change of case alone finds the file itself at the new name.
    let case_change = from
        .file_name()
        .is_some_and(|old| old.to_string_lossy().to_lowercase() == new_name.to_lowercase());
    if !case_change {
        refuse_existing(&to)?;
    }
    fs::rename(from, &to).map_err(|error| CommandError::local(from, &error))?;
    Ok(to)
}

fn move_local_blocking(from: &Path, directory: &Path) -> Result<(), CommandError> {
    let name = from
        .file_name()
        .ok_or_else(|| CommandError::other(format!("{} cannot be moved", from.display())))?;
    if from.parent() == Some(directory) {
        return Ok(());
    }
    if directory.starts_with(from) {
        return Err(CommandError::other(format!(
            "{} cannot be moved into itself",
            from.display()
        )));
    }
    let to = directory.join(name);
    refuse_existing(&to)?;
    fs::rename(from, &to).map_err(|error| match error.kind() {
        io::ErrorKind::CrossesDevices => CommandError::other(format!(
            "{} is on another drive. Moving between drives is not supported yet.",
            from.display()
        )),
        _ => CommandError::local(from, &error),
    })
}

/// `fs::rename` silently replaces files on Unix, which a rename in the UI must never do.
fn refuse_existing(path: &Path) -> Result<(), CommandError> {
    match fs::symlink_metadata(path) {
        Ok(_) => Err(CommandError::local(
            path,
            &io::Error::new(io::ErrorKind::AlreadyExists, "already exists"),
        )),
        Err(_) => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("transferry-files-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn renaming_never_replaces_an_existing_file() {
        let dir = scratch("rename");
        fs::write(dir.join("a.txt"), "a").unwrap();
        fs::write(dir.join("b.txt"), "b").unwrap();

        assert!(rename_local_blocking(&dir.join("a.txt"), "b.txt").is_err());
        assert_eq!(fs::read_to_string(dir.join("b.txt")).unwrap(), "b");
        assert!(rename_local_blocking(&dir.join("a.txt"), "../escaped.txt").is_err());

        let renamed = rename_local_blocking(&dir.join("a.txt"), "c.txt").unwrap();
        assert_eq!(renamed, dir.join("c.txt"));
        assert_eq!(fs::read_to_string(&renamed).unwrap(), "a");

        let recased = rename_local_blocking(&renamed, "C.txt").unwrap();
        assert_eq!(fs::read_to_string(recased).unwrap(), "a");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn moving_keeps_names_and_refuses_to_move_a_folder_into_itself() {
        let dir = scratch("move");
        fs::create_dir_all(dir.join("folder/inner")).unwrap();
        fs::create_dir(dir.join("target")).unwrap();
        fs::write(dir.join("file.txt"), "data").unwrap();

        move_local_blocking(&dir.join("file.txt"), &dir.join("target")).unwrap();
        assert_eq!(fs::read_to_string(dir.join("target/file.txt")).unwrap(), "data");

        assert!(move_local_blocking(&dir.join("folder"), &dir.join("folder/inner")).is_err());
        assert!(move_local_blocking(&dir.join("folder"), &dir.join("folder")).is_err());

        fs::write(dir.join("file.txt"), "other").unwrap();
        assert!(move_local_blocking(&dir.join("file.txt"), &dir.join("target")).is_err());
        assert_eq!(fs::read_to_string(dir.join("target/file.txt")).unwrap(), "data");
        fs::remove_dir_all(dir).unwrap();
    }
}
