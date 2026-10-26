//! Linked directories (phase 11; GLOSSARY; Ensemblr 0.2 ADR 0047 §6): a
//! per-chat read grant on a directory outside the Workspace, sticky across
//! sends, nothing copied. Paths are per Machine, so the daemon keeps them
//! in a local table (ADR 0113, Q14). A write to one through a file tool is
//! refused in every mode; a shell write is held only by the Permission
//! mode (ADR 0109).

use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};

/// The most linked directories one chat has.
pub const MAX_LINKS: usize = 16;

/// How many recently linked directories the picker offers.
pub const RECENTS: usize = 10;

/// Why a directory can't be linked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LinkProblem {
    /// The path isn't absolute.
    NotAbsolute,
    /// Nothing is there.
    Missing,
    /// It isn't a directory.
    NotDirectory,
    /// It is `/`.
    Root,
    /// It is the Workspace's worktree, or inside it.
    InsideWorkspace,
}

/// `path` normalised lexically, as the user picked it (symlinks not
/// resolved), if it may be linked to a chat of the Workspace at
/// `worktree`. What this checks needs no disk: absolute, not `/`, not
/// inside the worktree. The daemon checks [`LinkProblem::Missing`] and
/// [`LinkProblem::NotDirectory`] itself.
///
/// # Errors
///
/// The first [`LinkProblem`] found.
pub fn checked(path: &Path, worktree: &Path) -> Result<PathBuf, LinkProblem> {
    if !path.is_absolute() {
        return Err(LinkProblem::NotAbsolute);
    }
    let path = lexical(path);
    if path.parent().is_none() {
        return Err(LinkProblem::Root);
    }
    if path.starts_with(lexical(worktree)) {
        return Err(LinkProblem::InsideWorkspace);
    }
    Ok(path)
}

/// `path` without `.` and with each `..` taking its parent away, by its
/// text alone (no symlink is read); a trailing `/` goes too.
#[must_use]
pub fn lexical(path: &Path) -> PathBuf {
    let mut normal = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                normal.pop();
            }
            other => normal.push(other),
        }
    }
    normal
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use super::{LinkProblem, checked};

    const WORKTREE: &str = "/home/me/workspaces/api/bach";

    fn check(path: &str) -> Result<PathBuf, LinkProblem> {
        checked(Path::new(path), Path::new(WORKTREE))
    }

    #[test]
    fn a_directory_is_kept_as_picked_normalised_by_its_text() {
        assert_eq!(
            check("/home/me/code/sibling/"),
            Ok(PathBuf::from("/home/me/code/sibling"))
        );
        assert_eq!(
            check("/home/me/./code/x/../sibling"),
            Ok(PathBuf::from("/home/me/code/sibling"))
        );
        // A sibling whose name starts like the worktree's is outside it.
        assert_eq!(
            check("/home/me/workspaces/api/bachelor"),
            Ok(PathBuf::from("/home/me/workspaces/api/bachelor"))
        );
        // The worktree's parent holds it, but isn't inside it.
        assert!(check("/home/me/workspaces/api").is_ok());
    }

    #[test]
    fn each_problem_a_path_alone_shows_is_named() {
        assert_eq!(check("code/sibling"), Err(LinkProblem::NotAbsolute));
        assert_eq!(check("/"), Err(LinkProblem::Root));
        assert_eq!(check("/home/.."), Err(LinkProblem::Root));
        assert_eq!(check(WORKTREE), Err(LinkProblem::InsideWorkspace));
        assert_eq!(
            check("/home/me/workspaces/api/bach/src/"),
            Err(LinkProblem::InsideWorkspace)
        );
        assert_eq!(
            check("/home/me/workspaces/api/other/../bach/docs"),
            Err(LinkProblem::InsideWorkspace)
        );
    }
}
