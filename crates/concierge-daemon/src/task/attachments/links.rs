//! Which links on the way to a file the user picked count as followed: the
//! ones a Task could have made, in a directory the user can write. A link
//! in one the user can't write, such as `/tmp` on macOS, which is a link
//! to `/private/tmp` in `/`, is the system's, and the file is still the
//! one the user picked by its own path.

use std::collections::VecDeque;
use std::ffi::{OsStr, OsString};
use std::fs;
use std::path::{Component, Path, PathBuf};

use rustix::fs::Access;

/// The most links one path is resolved through, as the kernel allows.
const MAX_LINKS: usize = 40;

/// The name that stands for a parent directory in what is left to resolve.
const PARENT: &str = "..";

/// `path`, absolute, with the links on its way resolved, if each is one no
/// Task could have made. `None` when the way goes through any other link,
/// or doesn't resolve.
///
/// It looks at the file system, which may change after it does: check that
/// what it returns is the file that was opened.
pub(super) fn resolved_through_system_links(path: &Path) -> Option<PathBuf> {
    let mut resolved = PathBuf::from("/");
    let mut rest: VecDeque<OsString> = VecDeque::new();
    push_front(&mut rest, &mut resolved, path)?;
    let mut links = 0;
    while let Some(name) = rest.pop_front() {
        if name == PARENT {
            resolved.pop();
            continue;
        }
        let next = resolved.join(&name);
        if !fs::symlink_metadata(&next).ok()?.file_type().is_symlink() {
            resolved = next;
            continue;
        }
        links += 1;
        if links > MAX_LINKS || writable(&resolved) {
            return None;
        }
        let target = fs::read_link(&next).ok()?;
        push_front(&mut rest, &mut resolved, &target)?;
    }
    Some(resolved)
}

/// Puts the names of `path` in front of `rest`, starting again from `/`
/// when `path` is absolute. `None` for a path with a prefix, which Unix
/// paths don't have.
fn push_front(rest: &mut VecDeque<OsString>, resolved: &mut PathBuf, path: &Path) -> Option<()> {
    let mut names = Vec::new();
    for component in path.components() {
        match component {
            Component::RootDir => *resolved = PathBuf::from("/"),
            Component::CurDir => {}
            Component::ParentDir => names.push(OsStr::new(PARENT).to_owned()),
            Component::Normal(name) => names.push(name.to_owned()),
            Component::Prefix(_) => return None,
        }
    }
    for name in names.into_iter().rev() {
        rest.push_front(name);
    }
    Some(())
}

/// Whether the user can write `directory`, so a Task may have too.
fn writable(directory: &Path) -> bool {
    rustix::fs::access(directory, Access::WRITE_OK).is_ok()
}
