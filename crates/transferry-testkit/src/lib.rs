//! Test support for Transferry crates.
//!
//! - [`run_conformance`]: the suite every backend crate runs against a real
//!   (usually dockerized) server. Passing it is the definition of "this
//!   protocol works".
//! - [`MemoryBackend`]: an in-memory backend for testing code above the
//!   protocol layer without a server.

mod memory;

use std::time::{SystemTime, UNIX_EPOCH};

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use transferry_core::{Backend, EntryKind, Error, RemotePath, WriteMode};

pub use memory::MemoryBackend;

/// Runs every check inside a fresh directory below `scratch` and removes it
/// again. Panics with a descriptive message on the first failing check.
pub async fn run_conformance(backend: &dyn Backend, scratch: &RemotePath) {
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    let root = scratch.join(&format!("transferry-conformance-{nanos}")).unwrap();
    let capabilities = backend.capabilities();

    backend.create_dir(&root).await.expect("create_dir");
    assert!(backend.stat(&root).await.expect("stat directory").is_dir());

    let file = root.join("hello.txt").unwrap();
    write(backend, &file, WriteMode::Overwrite, b"hello transferry").await;

    let metadata = backend.stat(&file).await.expect("stat file");
    assert_eq!(metadata.kind, EntryKind::File);
    assert_eq!(metadata.size, Some(16));

    let entries = backend.list(&root).await.expect("list");
    assert_eq!(entries.len(), 1, "list returns exactly the new file: {entries:?}");
    assert_eq!(entries[0].name, "hello.txt");
    assert_eq!(entries[0].path, file);
    assert_eq!(entries[0].metadata.kind, EntryKind::File);

    assert_eq!(read(backend, &file, 0).await, b"hello transferry");
    if capabilities.resume_download {
        assert_eq!(read(backend, &file, 6).await, b"transferry", "read from offset");
    }

    write(backend, &file, WriteMode::Overwrite, b"short").await;
    assert_eq!(read(backend, &file, 0).await, b"short", "overwrite truncates");

    if capabilities.resume_upload {
        write(backend, &file, WriteMode::Append, b" and more").await;
        assert_eq!(read(backend, &file, 0).await, b"short and more", "append");
    }

    let renamed = root.join("renamed.txt").unwrap();
    backend.rename(&file, &renamed).await.expect("rename");
    assert_not_found(backend, &file).await;
    assert!(backend.stat(&renamed).await.expect("stat renamed").is_file());

    let child = root.join("child").unwrap();
    backend.create_dir(&child).await.expect("create nested dir");
    let entries = backend.list(&root).await.expect("list after mkdir");
    assert!(
        entries
            .iter()
            .any(|entry| entry.name == "child" && entry.metadata.is_dir()),
        "list shows the nested directory: {entries:?}"
    );

    assert_not_found(backend, &root.join("missing.txt").unwrap()).await;

    backend.remove_file(&renamed).await.expect("remove_file");
    backend.remove_dir(&child).await.expect("remove nested dir");
    backend.remove_dir(&root).await.expect("remove_dir");
    assert_not_found(backend, &root).await;
}

async fn write(backend: &dyn Backend, path: &RemotePath, mode: WriteMode, data: &[u8]) {
    let mut writer = backend.open_write(path, mode).await.expect("open_write");
    writer.write_all(data).await.expect("write");
    writer.shutdown().await.expect("shutdown writer");
}

async fn read(backend: &dyn Backend, path: &RemotePath, offset: u64) -> Vec<u8> {
    let mut reader = backend.open_read(path, offset).await.expect("open_read");
    let mut data = Vec::new();
    reader.read_to_end(&mut data).await.expect("read");
    data
}

async fn assert_not_found(backend: &dyn Backend, path: &RemotePath) {
    match backend.stat(path).await {
        Err(Error::NotFound(missing)) => assert_eq!(&missing, path),
        other => panic!("expected NotFound for {path}, got {other:?}"),
    }
}
