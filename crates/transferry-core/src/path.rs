use std::fmt;

use serde::Serialize;

use crate::{Error, Result};

/// An absolute, normalized, `/`-separated path on a remote system.
///
/// Remote paths are never [`std::path::Path`]: on Windows that would use `\`
/// and drive letters, which no remote protocol understands.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize)]
#[serde(transparent)]
pub struct RemotePath(String);

impl RemotePath {
    pub fn root() -> Self {
        Self("/".into())
    }

    /// Parses an absolute path, resolving `.` and `..` segments.
    pub fn parse(path: &str) -> Result<Self> {
        if !path.starts_with('/') {
            return Err(Error::InvalidPath {
                path: path.into(),
                reason: "remote paths must be absolute",
            });
        }
        if path.contains('\0') {
            return Err(Error::InvalidPath {
                path: path.into(),
                reason: "remote paths must not contain NUL bytes",
            });
        }

        let mut segments: Vec<&str> = Vec::new();
        for segment in path.split('/') {
            match segment {
                "" | "." => {}
                ".." => {
                    segments.pop();
                }
                name => segments.push(name),
            }
        }

        Ok(Self(format!("/{}", segments.join("/"))))
    }

    /// Appends a single file or directory name.
    pub fn join(&self, name: &str) -> Result<Self> {
        if name.is_empty() || name == "." || name == ".." || name.contains('/') {
            return Err(Error::InvalidPath {
                path: name.into(),
                reason: "expected a single file or directory name",
            });
        }
        Self::parse(&format!("{}/{name}", self.0.trim_end_matches('/')))
    }

    pub fn parent(&self) -> Option<Self> {
        if self.is_root() {
            return None;
        }
        let (parent, _) = self.0.rsplit_once('/')?;
        Some(Self(if parent.is_empty() { "/".into() } else { parent.into() }))
    }

    pub fn file_name(&self) -> Option<&str> {
        if self.is_root() {
            None
        } else {
            self.0.rsplit('/').next()
        }
    }

    /// Whether `self` lies somewhere below `directory`. A path is not inside itself.
    pub fn is_inside(&self, directory: &RemotePath) -> bool {
        self != directory && (directory.is_root() || self.0.starts_with(&format!("{directory}/")))
    }

    pub fn is_root(&self) -> bool {
        self.0 == "/"
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for RemotePath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_normalizes_segments() {
        let path = RemotePath::parse("/home//user/./docs/../photos/").unwrap();
        assert_eq!(path.as_str(), "/home/user/photos");
    }

    #[test]
    fn parse_does_not_escape_root() {
        assert_eq!(RemotePath::parse("/../..").unwrap(), RemotePath::root());
    }

    #[test]
    fn parse_rejects_relative_paths() {
        assert!(RemotePath::parse("home/user").is_err());
    }

    #[test]
    fn join_appends_a_single_name() {
        let path = RemotePath::root().join("var").unwrap().join("www").unwrap();
        assert_eq!(path.as_str(), "/var/www");
    }

    #[test]
    fn join_rejects_traversal_and_separators() {
        let home = RemotePath::parse("/home").unwrap();
        assert!(home.join("..").is_err());
        assert!(home.join("a/b").is_err());
        assert!(home.join("").is_err());
    }

    #[test]
    fn parent_and_file_name() {
        let path = RemotePath::parse("/var/www/index.html").unwrap();
        assert_eq!(path.file_name(), Some("index.html"));
        assert_eq!(path.parent().unwrap().as_str(), "/var/www");
        assert_eq!(RemotePath::parse("/var").unwrap().parent(), Some(RemotePath::root()));
        assert_eq!(RemotePath::root().parent(), None);
        assert_eq!(RemotePath::root().file_name(), None);
    }

    #[test]
    fn is_inside_compares_whole_segments() {
        let path = |path: &str| RemotePath::parse(path).unwrap();
        assert!(path("/var/www/index.html").is_inside(&path("/var")));
        assert!(path("/var").is_inside(&RemotePath::root()));
        assert!(!path("/var").is_inside(&path("/var")));
        assert!(!path("/variable").is_inside(&path("/var")));
        assert!(!path("/var").is_inside(&path("/var/www")));
    }
}
