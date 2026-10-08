//! A bounded search for Unix sockets in a tree a sandbox is shown.
//!
//! A socket in a shown tree lets a sandbox talk to whatever listens on it,
//! outside the sandbox. The search stops after [`MAX_ENTRIES`] entries and
//! [`MAX_DEPTH`] levels, and never follows a link, so a large tree costs a
//! bounded time. It sees only what's there when the sandbox is built
//! (ADR 0018).

use std::collections::VecDeque;
use std::fs;
use std::os::unix::fs::FileTypeExt;
use std::path::{Path, PathBuf};

/// The most entries one search looks at.
pub(crate) const MAX_ENTRIES: usize = 20_000;

/// How deep under its root one search looks: the root's own entries are at
/// depth 1.
pub(crate) const MAX_DEPTH: usize = 6;

/// The Unix sockets under `root`, nearest first, as far as the bounds go.
pub(crate) fn sockets(root: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut seen = 0;
    let mut pending = VecDeque::from([(root.to_owned(), 0)]);
    while let Some((directory, depth)) = pending.pop_front() {
        let Ok(entries) = fs::read_dir(&directory) else {
            continue;
        };
        for entry in entries.filter_map(Result::ok) {
            seen += 1;
            if seen > MAX_ENTRIES {
                return found;
            }
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_socket() {
                found.push(entry.path());
            } else if kind.is_dir() && depth + 1 < MAX_DEPTH {
                pending.push_back((entry.path(), depth + 1));
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::symlink;
    use std::os::unix::net::UnixListener;

    use super::{MAX_DEPTH, sockets};

    #[test]
    fn sockets_are_found_within_the_depth_and_links_are_not_followed() {
        let root = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        let shallow = root.path().join("app");
        let deep = (1..MAX_DEPTH).fold(root.path().to_owned(), |path, level| {
            path.join(level.to_string())
        });
        fs::create_dir_all(&shallow).unwrap();
        fs::create_dir_all(&deep).unwrap();
        let _near = UnixListener::bind(shallow.join("agent.sock")).unwrap();
        let _deepest = UnixListener::bind(deep.join("at-the-limit.sock")).unwrap();
        let _beyond = UnixListener::bind(outside.path().join("beyond.sock")).unwrap();
        fs::create_dir_all(deep.join("deeper")).unwrap();
        let _too_deep = UnixListener::bind(deep.join("deeper/too-deep.sock")).unwrap();
        symlink(outside.path(), root.path().join("link")).unwrap();
        fs::write(root.path().join("file"), "").unwrap();

        let found = sockets(root.path());

        assert_eq!(
            found,
            [shallow.join("agent.sock"), deep.join("at-the-limit.sock")]
        );
    }
}
