# 2. Own backend trait with capabilities

- Status: accepted
- Date: 2026-12-08

## Context

Transferry starts with SFTP and should later support FTP/FTPS, S3 and more. These protocols differ fundamentally:
S3 has no real directories, no permissions and no atomic rename; FTP has no reliable metadata; SFTP has everything.

[Apache OpenDAL](https://opendal.apache.org) already abstracts many storage services. However, its SFTP service shells
out to the system `ssh` binary, which does not fit a self-contained Windows app, and its abstraction targets data
access rather than an interactive file manager (host key prompts, resumable transfers, permissions).

## Decision

`transferry-core` defines a small `Backend` trait (list, stat, read at offset, write/append, mkdir, remove, rename)
plus a `Capabilities` struct. Each protocol lives in its own `transferry-<protocol>` crate. SFTP uses the pure-Rust
`russh` and `russh-sftp` crates so no OpenSSL or libssh2 is needed.

Every backend must pass the shared conformance suite in `transferry-testkit` against a real server from
`docker/compose.yml`.

## Consequences

- Apps adapt to `Capabilities` instead of branching on the protocol, which keeps the UI protocol-agnostic.
- The trait was designed with SFTP and S3 in mind from the start, because they are the furthest apart.
- An OpenDAL-based backend can still be added later for long-tail services, as just another `Backend`.
- Contributors get a clear definition of done for new protocols: implement the trait, pass the suite.
