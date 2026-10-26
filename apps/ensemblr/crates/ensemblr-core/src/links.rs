//! Linked directories (phase 11; GLOSSARY; Ensemblr 0.2 ADR 0047 §6): a
//! per-chat read grant on a directory outside the Workspace, sticky across
//! sends, nothing copied. Paths are per Machine, so the daemon keeps them
//! in a local table (ADR 0113, Q14). A write to one through a file tool is
//! refused in every mode; a shell write is held only by the Permission
//! mode (ADR 0109).

use std::path::{Path, PathBuf};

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
#[expect(
    clippy::unimplemented,
    reason = "phase 11 step 0: Builder C implements"
)]
pub fn checked(path: &Path, worktree: &Path) -> Result<PathBuf, LinkProblem> {
    let _ = (path, worktree);
    unimplemented!("phase 11, Builder C")
}
