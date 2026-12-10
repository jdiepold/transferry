//! Reads the hosts of an OpenSSH client config (`~/.ssh/config`), so they can
//! be offered as servers. Only what a connection needs is resolved: `HostName`,
//! `User`, `Port`, the first `IdentityFile` and `IdentityAgent`.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use transferry_core::{Error, Result};

/// A `Host` alias with the settings `ssh <alias>` would use.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SshHost {
    pub alias: String,
    pub host_name: Option<String>,
    pub user: Option<String>,
    pub port: Option<u16>,
    /// As written in the config, with `~/` for the home folder.
    pub identity_file: Option<String>,
    /// As written in the config; see [`agent_socket`].
    pub identity_agent: Option<String>,
}

/// The socket an `IdentityAgent` value names. `None` stands for the default,
/// `SSH_AUTH_SOCK`, so agents like Bitwarden's or 1Password's that apps from
/// the Finder would never see can be named in the config.
pub fn agent_socket(identity_agent: &str) -> Result<Option<PathBuf>> {
    if identity_agent == "SSH_AUTH_SOCK" {
        return Ok(None);
    }
    if identity_agent.eq_ignore_ascii_case("none") {
        return Err(Error::Authentication(
            "IdentityAgent none turns the SSH agent off for this host".into(),
        ));
    }
    if let Some(name) = identity_agent.strip_prefix('$') {
        let name = name.trim_start_matches('{').trim_end_matches('}');
        return std::env::var_os(name)
            .map(|value| Some(PathBuf::from(value)))
            .ok_or_else(|| Error::Authentication(format!("IdentityAgent names ${name}, which is not set")));
    }
    expand_home(identity_agent)
        .map(Some)
        .ok_or_else(|| Error::Authentication("could not find the home directory".into()))
}

/// Resolves a leading `~/`, as OpenSSH configs and users write key paths.
/// `None` only when the path needs a home folder and there is none.
pub fn expand_home(path: &str) -> Option<PathBuf> {
    match path.strip_prefix("~/").or_else(|| (path == "~").then_some("")) {
        Some(rest) => std::env::home_dir().map(|home| home.join(rest)),
        None => Some(PathBuf::from(path)),
    }
}

/// `~/.ssh/config`.
pub fn default_ssh_config() -> Option<PathBuf> {
    std::env::home_dir().map(|home| home.join(".ssh").join("config"))
}

/// Every alias without wildcards, in the order the config names them. A
/// missing file has no hosts.
pub fn read_ssh_config(path: &Path) -> io::Result<Vec<SshHost>> {
    let blocks = parse(path)?;
    let mut aliases: Vec<&str> = Vec::new();
    for block in &blocks {
        for pattern in &block.patterns {
            if !pattern.contains(['*', '?', '!']) && !aliases.contains(&pattern.as_str()) {
                aliases.push(pattern);
            }
        }
    }
    Ok(aliases.into_iter().map(|alias| resolve(&blocks, alias)).collect())
}

/// What `ssh <name>` would use, for any name, e.g. a saved server's host:
/// `Host *` and patterns like `*.example.com` apply to it as well.
pub fn ssh_config_for(path: &Path, name: &str) -> io::Result<SshHost> {
    Ok(resolve(&parse(path)?, name))
}

/// The blocks of the config and its includes. A missing file has none but the defaults.
fn parse(path: &Path) -> io::Result<Vec<Block>> {
    let ssh_dir = path.parent().unwrap_or(Path::new("."));
    let mut blocks = vec![Block::default()];
    match read_into(path, ssh_dir, &mut blocks, 0) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(vec![Block::default()]),
        result => result.map(|()| blocks),
    }
}

/// The options of one `Host` line. The first block holds the options before
/// any `Host` line, which apply to every host.
#[derive(Debug)]
struct Block {
    patterns: Vec<String>,
    /// Blocks after a `Match` line, which is not evaluated and so never applies.
    never: bool,
    options: Vec<(String, String)>,
}

impl Default for Block {
    fn default() -> Self {
        Self {
            patterns: vec!["*".into()],
            never: false,
            options: Vec::new(),
        }
    }
}

impl Block {
    fn matches(&self, alias: &str) -> bool {
        if self.never {
            return false;
        }
        let mut matched = false;
        for pattern in &self.patterns {
            match pattern.strip_prefix('!') {
                Some(negated) if wildcard_match(negated, alias) => return false,
                Some(_) => {}
                None => matched |= wildcard_match(pattern, alias),
            }
        }
        matched
    }
}

/// Includes nest at most this deep, as in OpenSSH, so a loop cannot recurse forever.
const MAX_INCLUDE_DEPTH: usize = 16;

fn read_into(path: &Path, ssh_dir: &Path, blocks: &mut Vec<Block>, depth: usize) -> io::Result<()> {
    let text = fs::read_to_string(path)?;
    for line in text.lines() {
        let words = split_words(line);
        let Some((keyword, args)) = words.split_first() else {
            continue;
        };
        match keyword.to_ascii_lowercase().as_str() {
            "host" => blocks.push(Block {
                patterns: args.to_vec(),
                never: false,
                options: Vec::new(),
            }),
            "match" => blocks.push(Block {
                patterns: Vec::new(),
                never: true,
                options: Vec::new(),
            }),
            "include" if depth < MAX_INCLUDE_DEPTH => {
                for arg in args {
                    for file in expand_include(arg, ssh_dir) {
                        // Like OpenSSH, an include that matches nothing is not an error.
                        match read_into(&file, ssh_dir, blocks, depth + 1) {
                            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                            result => result?,
                        }
                    }
                }
            }
            keyword => {
                if let (Some(value), Some(block)) = (args.first(), blocks.last_mut()) {
                    block.options.push((keyword.to_owned(), value.clone()));
                }
            }
        }
    }
    Ok(())
}

/// The first value wins, across all blocks that match, as in OpenSSH.
fn resolve(blocks: &[Block], alias: &str) -> SshHost {
    let mut host = SshHost {
        alias: alias.to_owned(),
        ..SshHost::default()
    };
    for block in blocks.iter().filter(|block| block.matches(alias)) {
        for (keyword, value) in &block.options {
            match keyword.as_str() {
                "hostname" if host.host_name.is_none() => host.host_name = Some(value.replace("%h", alias)),
                "user" if host.user.is_none() => host.user = Some(value.clone()),
                "port" if host.port.is_none() => host.port = value.parse().ok(),
                "identityfile" if host.identity_file.is_none() && !value.eq_ignore_ascii_case("none") => {
                    host.identity_file = Some(value.clone());
                }
                "identityagent" if host.identity_agent.is_none() => host.identity_agent = Some(value.clone()),
                _ => {}
            }
        }
    }
    // Tokens in IdentityFile refer to the resolved host, so they are expanded last.
    if let Some(file) = &host.identity_file {
        let host_name = host.host_name.as_deref().unwrap_or(alias);
        let user = host.user.as_deref().unwrap_or("%r");
        host.identity_file = Some(
            file.replace("%d", "~")
                .replace("%h", host_name)
                .replace("%n", alias)
                .replace("%r", user)
                .replace("%%", "%"),
        );
    }
    host
}

/// Splits a config line into words: whitespace or one `=` separates the
/// keyword, double quotes group, `#` starts a comment.
fn split_words(line: &str) -> Vec<String> {
    let line = line.trim();
    if line.starts_with('#') {
        return Vec::new();
    }
    let (keyword, rest) = match line.find(|c: char| c.is_whitespace() || c == '=') {
        Some(end) => (
            &line[..end],
            line[end..].trim_start().strip_prefix('=').unwrap_or(&line[end..]),
        ),
        None => (line, ""),
    };
    let mut words = vec![keyword.to_owned()];
    let mut word = String::new();
    let mut quoted = false;
    let mut in_word = false;
    for c in rest.trim_start().chars() {
        match c {
            '"' => {
                quoted = !quoted;
                in_word = true;
            }
            '#' if !quoted && !in_word => break,
            c if c.is_whitespace() && !quoted => {
                if in_word {
                    words.push(std::mem::take(&mut word));
                    in_word = false;
                }
            }
            c => {
                word.push(c);
                in_word = true;
            }
        }
    }
    if in_word {
        words.push(word);
    }
    words
}

/// Relative includes are relative to `~/.ssh`; a `*` or `?` in the file name
/// matches files in that folder, in sorted order.
fn expand_include(arg: &str, ssh_dir: &Path) -> Vec<PathBuf> {
    let Some(path) = expand_home(arg).map(|path| ssh_dir.join(path)) else {
        return Vec::new();
    };
    let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
        return vec![path];
    };
    if !name.contains(['*', '?']) {
        return vec![path];
    }
    let dir = path.parent().unwrap_or(ssh_dir);
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut files: Vec<PathBuf> = entries
        .filter_map(|entry| entry.ok())
        .filter(|entry| {
            entry
                .file_name()
                .to_str()
                .is_some_and(|file| wildcard_match(name, file))
        })
        .map(|entry| entry.path())
        .collect();
    files.sort();
    files
}

/// OpenSSH patterns: `*` matches any run of characters, `?` exactly one.
fn wildcard_match(pattern: &str, text: &str) -> bool {
    let pattern: Vec<char> = pattern.chars().collect();
    let text: Vec<char> = text.chars().collect();
    let (mut p, mut t) = (0, 0);
    let mut backtrack = None;
    while t < text.len() {
        match pattern.get(p) {
            Some('*') => {
                backtrack = Some((p, t));
                p += 1;
            }
            Some(&c) if c == '?' || c.eq_ignore_ascii_case(&text[t]) => {
                p += 1;
                t += 1;
            }
            _ => match backtrack {
                Some((star, matched)) => {
                    p = star + 1;
                    t = matched + 1;
                    backtrack = Some((star, matched + 1));
                }
                None => return false,
            },
        }
    }
    pattern[p..].iter().all(|&c| c == '*')
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str, files: &[(&str, &str)]) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("transferry-ssh-config-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        for (file, text) in files {
            let path = dir.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
        dir.join("config")
    }

    fn host(alias: &str) -> SshHost {
        SshHost {
            alias: alias.into(),
            ..SshHost::default()
        }
    }

    #[test]
    fn resolves_aliases_with_the_first_value_winning() {
        let config = scratch(
            "first",
            &[(
                "config",
                "# Personal servers\n\
                 Host web web-staging\n\
                 \x20 HostName %h.example.com\n\
                 \x20 User deploy\n\
                 \x20 IdentityFile ~/.ssh/id_%r\n\
                 \n\
                 Host web\n\
                 \x20 User ignored\n\
                 \x20 Port 2222\n\
                 Host=nas\n\
                 \x20 HostName=192.168.1.5\n\
                 Host *\n\
                 \x20 User fallback\n\
                 \x20 Port 22\n\
                 \x20 IdentityFile \"~/.ssh/my key\"\n",
            )],
        );

        assert_eq!(
            read_ssh_config(&config).unwrap(),
            vec![
                SshHost {
                    host_name: Some("web.example.com".into()),
                    user: Some("deploy".into()),
                    port: Some(2222),
                    identity_file: Some("~/.ssh/id_deploy".into()),
                    ..host("web")
                },
                SshHost {
                    host_name: Some("web-staging.example.com".into()),
                    user: Some("deploy".into()),
                    port: Some(22),
                    identity_file: Some("~/.ssh/id_deploy".into()),
                    ..host("web-staging")
                },
                SshHost {
                    host_name: Some("192.168.1.5".into()),
                    user: Some("fallback".into()),
                    port: Some(22),
                    identity_file: Some("~/.ssh/my key".into()),
                    ..host("nas")
                },
            ]
        );
    }

    #[test]
    fn skips_wildcards_negations_and_match_blocks() {
        let config = scratch(
            "patterns",
            &[(
                "config",
                "Host *.internal !db.internal box?\n  User ops\n\
                 Host db.internal\n  Port 5022\n\
                 Match host db.internal\n  User never\n",
            )],
        );

        assert_eq!(
            read_ssh_config(&config).unwrap(),
            vec![SshHost {
                port: Some(5022),
                ..host("db.internal")
            }]
        );
    }

    #[test]
    fn follows_includes_relative_to_the_ssh_folder() {
        let config = scratch(
            "include",
            &[
                (
                    "config",
                    "Include conf.d/*.conf missing.conf\nHost *\n  User everyone\n",
                ),
                ("conf.d/b.conf", "Host second\n"),
                ("conf.d/a.conf", "Host first\n  User alice\n"),
                ("conf.d/notes.txt", "Host ignored\n"),
            ],
        );

        let hosts = read_ssh_config(&config).unwrap();
        let summary: Vec<_> = hosts
            .iter()
            .map(|host| (host.alias.as_str(), host.user.as_deref()))
            .collect();
        assert_eq!(summary, [("first", Some("alice")), ("second", Some("everyone"))]);
    }

    #[test]
    fn identity_agent_applies_globally_and_per_host() {
        let config = scratch(
            "agent",
            &[(
                "config",
                "Host work\n  IdentityAgent ~/work-agent.sock\nHost *\n  IdentityAgent \"~/Library/Group Containers/agent.sock\"\n",
            )],
        );

        let work = ssh_config_for(&config, "work").unwrap();
        assert_eq!(work.identity_agent.as_deref(), Some("~/work-agent.sock"));
        let other = ssh_config_for(&config, "files.example.com").unwrap();
        assert_eq!(
            other.identity_agent.as_deref(),
            Some("~/Library/Group Containers/agent.sock")
        );
        let missing = std::env::temp_dir().join("transferry-ssh-config-does-not-exist");
        assert_eq!(ssh_config_for(&missing, "web").unwrap(), host("web"));
    }

    #[test]
    fn agent_sockets_resolve_like_openssh() {
        let home = std::env::home_dir().unwrap();
        assert_eq!(agent_socket("SSH_AUTH_SOCK").unwrap(), None);
        assert_eq!(
            agent_socket("~/.bitwarden-ssh-agent.sock").unwrap(),
            Some(home.join(".bitwarden-ssh-agent.sock"))
        );
        assert_eq!(agent_socket("/tmp/agent").unwrap(), Some(PathBuf::from("/tmp/agent")));
        // PATH is set on every platform; HOME is not set on Windows.
        let path = PathBuf::from(std::env::var_os("PATH").unwrap());
        assert_eq!(agent_socket("$PATH").unwrap(), Some(path.clone()));
        assert_eq!(agent_socket("${PATH}").unwrap(), Some(path));
        assert!(agent_socket("$TRANSFERRY_UNSET_VARIABLE").is_err());
        assert!(agent_socket("none").is_err());
    }

    #[test]
    fn a_missing_config_has_no_hosts() {
        let dir = std::env::temp_dir().join("transferry-ssh-config-does-not-exist");
        assert_eq!(read_ssh_config(&dir.join("config")).unwrap(), Vec::new());
    }

    #[test]
    fn expands_the_home_folder_only_at_the_start() {
        let home = std::env::home_dir().unwrap();
        assert_eq!(expand_home("~/.ssh/id_ed25519").unwrap(), home.join(".ssh/id_ed25519"));
        assert_eq!(expand_home("~").unwrap(), home.join(""));
        assert_eq!(expand_home("/keys/~/id").unwrap(), PathBuf::from("/keys/~/id"));
        assert_eq!(expand_home("~bob/id").unwrap(), PathBuf::from("~bob/id"));
    }

    #[test]
    fn wildcards_match_like_openssh() {
        assert!(wildcard_match("*", "anything"));
        assert!(wildcard_match("*.example.com", "a.b.example.com"));
        assert!(wildcard_match("box?", "box1"));
        assert!(wildcard_match("WEB", "web"));
        assert!(!wildcard_match("box?", "box12"));
        assert!(!wildcard_match("*.example.com", "example.com"));
    }
}
