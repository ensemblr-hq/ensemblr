//! A Child worktree's `.context/` is a link to the root worktree's
//! (ADR 0249): what a child writes there is the Workspace's, at the root's
//! path, and nothing moves when the child ends.

use std::io::Write as _;
use std::path::Path;

use super::super::{create, git_dirs};

/// The line of the repository's `info/exclude` that keeps the link out of
/// git: a `.context/` pattern matches only a directory, never a link.
const EXCLUDE_LINE: &str = "/.context";

/// Links `folder/.context` to the root's `.context/`, made when missing,
/// and keeps the link out of git. Something already at `folder/.context`
/// stays as it is: the child then keeps a `.context/` of its own, which
/// teardown moves under the root's.
///
/// # Arguments
///
/// * `root` - The root worktree.
/// * `folder` - The child's folder, just added by git.
///
/// # Errors
///
/// The root's `.context/` couldn't be made, or the link couldn't be.
pub(super) fn link(root: &Path, folder: &Path) -> std::io::Result<()> {
    let link = folder.join(".context");
    if std::fs::symlink_metadata(&link).is_ok() {
        tracing::warn!(path = %link.display(), "a Child worktree's .context already exists: left as it is");
        return create::write_context_ignore(folder);
    }
    let context = root.join(".context");
    if std::fs::symlink_metadata(&context).is_err() {
        create::write_context_ignore(root)?;
    }
    let target = std::fs::canonicalize(root)?.join(".context");
    exclude(folder)?;
    std::os::unix::fs::symlink(target, link)?;
    crate::context_files::trust_context_link(folder, root)
}

/// Remembers, at start, the link of every live child whose `.context` is
/// the one the daemon made: a daemon that restarts has forgotten them. A
/// child with anything else there isn't remembered, so the daemon never
/// follows it.
///
/// # Arguments
///
/// * `root` - The root worktree.
/// * `folder` - A child's folder.
pub(super) fn trust(root: &Path, folder: &Path) {
    if std::fs::symlink_metadata(folder.join(".context")).is_ok_and(|meta| meta.is_symlink())
        && let Err(error) = crate::context_files::trust_context_link(folder, root)
    {
        tracing::warn!(%error, folder = %folder.display(), "a Child worktree's .context isn't the root's link");
    }
}

/// Adds [`EXCLUDE_LINE`] to the `info/exclude` of the repository `folder`
/// belongs to, which every worktree of it shares, unless it is there.
fn exclude(folder: &Path) -> std::io::Result<()> {
    let (_, common) = git_dirs(folder).ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "the child has no git directory",
        )
    })?;
    let file = common.join("info").join("exclude");
    let current = std::fs::read_to_string(&file).unwrap_or_default();
    if current.lines().any(|line| line.trim() == EXCLUDE_LINE) {
        return Ok(());
    }
    std::fs::create_dir_all(common.join("info"))?;
    let mut out = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(file)?;
    let separator = if current.is_empty() || current.ends_with('\n') {
        ""
    } else {
        "\n"
    };
    writeln!(out, "{separator}{EXCLUDE_LINE}")
}
