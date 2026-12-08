//! Protocol-agnostic building blocks for Transferry.
//!
//! Every protocol (SFTP, FTP, S3, ...) implements [`Backend`]. The transfer
//! engine, the CLI and the desktop app only ever talk to that trait, so a new
//! protocol never needs changes outside its own crate.

mod backend;
mod entry;
mod error;
mod path;

pub use backend::{Backend, BoxReader, BoxWriter, Capabilities, WriteMode};
pub use entry::{Entry, EntryKind, Metadata};
pub use error::{Error, Result};
pub use path::RemotePath;
