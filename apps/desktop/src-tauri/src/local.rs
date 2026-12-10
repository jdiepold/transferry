use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;
use transferry_core::{EntryKind, Metadata};

use crate::error::CommandError;
use crate::sessions::DirEntry;

#[derive(Serialize)]
pub struct LocalDirectory {
    path: String,
    /// From the root down to `path`, for the breadcrumb.
    crumbs: Vec<Crumb>,
    entries: Vec<DirEntry>,
}

#[derive(Serialize)]
pub struct Crumb {
    name: String,
    path: String,
}

/// Lists a folder on this computer, the home folder when `path` is not given.
///
/// With `nearest`, a folder that no longer exists is replaced by its closest existing parent, or the home
/// folder, so a remembered folder that was moved or deleted still opens somewhere useful.
#[tauri::command]
pub async fn list_local_directory(path: Option<PathBuf>, nearest: bool) -> Result<LocalDirectory, CommandError> {
    let home = || std::env::home_dir().ok_or_else(|| CommandError::other("could not find the home folder"));
    let path = match path {
        Some(path) if nearest => match nearest_existing_folder(&path) {
            Some(folder) => folder.to_path_buf(),
            None => home()?,
        },
        Some(path) => path,
        None => home()?,
    };
    tauri::async_runtime::spawn_blocking(move || read_directory(&path))
        .await
        .map_err(|error| CommandError::other(error.to_string()))?
}

/// Only absolute paths, so a stray relative path never resolves against the app's working directory.
fn nearest_existing_folder(path: &Path) -> Option<&Path> {
    if !path.is_absolute() {
        return None;
    }
    path.ancestors().find(|ancestor| ancestor.is_dir())
}

fn read_directory(path: &Path) -> Result<LocalDirectory, CommandError> {
    let listing = fs::read_dir(path).map_err(|error| CommandError::other(format!("{}: {error}", path.display())))?;

    // Entries that vanish while listing or whose names are not valid UTF-8 are left out.
    let entries = listing
        .filter_map(|entry| {
            let entry = entry.ok()?;
            let name = entry.file_name().into_string().ok()?;
            let entry_path = entry.path().into_os_string().into_string().ok()?;
            // Follow symlinks so a linked folder can be opened, but still list broken links.
            let metadata = fs::metadata(entry.path()).or_else(|_| entry.metadata()).ok()?;
            Some(DirEntry::new(name, entry_path, &to_metadata(&metadata)))
        })
        .collect();

    let mut crumbs: Vec<Crumb> = path
        .ancestors()
        .filter_map(|ancestor| {
            let name = match ancestor.file_name() {
                Some(name) => name.to_string_lossy().into_owned(),
                None => ancestor.to_string_lossy().into_owned(),
            };
            Some(Crumb {
                name,
                path: ancestor.to_str()?.to_owned(),
            })
        })
        .collect();
    crumbs.reverse();

    Ok(LocalDirectory {
        path: path.to_string_lossy().into_owned(),
        crumbs,
        entries,
    })
}

fn to_metadata(metadata: &fs::Metadata) -> Metadata {
    let kind = if metadata.is_dir() {
        EntryKind::Directory
    } else if metadata.is_file() {
        EntryKind::File
    } else if metadata.is_symlink() {
        EntryKind::Symlink
    } else {
        EntryKind::Other
    };
    Metadata {
        kind,
        size: metadata.is_file().then_some(metadata.len()),
        modified: metadata.modified().ok(),
        permissions: permissions(metadata),
    }
}

#[cfg(unix)]
fn permissions(metadata: &fs::Metadata) -> Option<u32> {
    use std::os::unix::fs::PermissionsExt;
    Some(metadata.permissions().mode() & 0o7777)
}

#[cfg(not(unix))]
fn permissions(_: &fs::Metadata) -> Option<u32> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_entries_and_crumbs_from_the_root_down() {
        let dir = std::env::temp_dir().join(format!("transferry-local-{}", std::process::id()));
        fs::create_dir_all(dir.join("child")).unwrap();
        fs::write(dir.join("file.txt"), "12345").unwrap();

        let listing = read_directory(&dir).unwrap();
        let file = listing.entries.iter().find(|entry| entry.name == "file.txt").unwrap();
        assert_eq!(file.kind, EntryKind::File);
        assert_eq!(file.size, Some(5));
        let child = listing.entries.iter().find(|entry| entry.name == "child").unwrap();
        assert_eq!(child.kind, EntryKind::Directory);

        assert_eq!(listing.crumbs.last().unwrap().path, dir.to_str().unwrap());
        assert_eq!(
            listing.crumbs.first().unwrap().path,
            dir.ancestors().last().unwrap().to_str().unwrap()
        );
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_missing_folder_falls_back_to_its_nearest_existing_parent() {
        let dir = std::env::temp_dir().join(format!("transferry-nearest-{}", std::process::id()));
        fs::create_dir_all(dir.join("kept")).unwrap();

        assert_eq!(
            nearest_existing_folder(&dir.join("kept")),
            Some(dir.join("kept").as_path())
        );
        assert_eq!(
            nearest_existing_folder(&dir.join("kept").join("gone").join("deeper")),
            Some(dir.join("kept").as_path())
        );
        assert_eq!(nearest_existing_folder(Path::new("relative/folder")), None);
        fs::remove_dir_all(dir).unwrap();
    }
}
