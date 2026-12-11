//! The branch a Workspace's worktree has checked out, read from its `HEAD`
//! file (ADR 0243): the watcher already follows that file, and a per-turn
//! brief can't afford a `git` process for it.

use ensemblr_core::WorkspaceId;

use super::git_dirs;
use crate::files::read_small_text;
use crate::shared::Shared;

/// The most `HEAD` may hold: `ref: refs/heads/<name>` and a newline.
const HEAD_MAX: u64 = 4096;

/// What `HEAD` holds ahead of a branch's name when it is on one.
const BRANCH_REF: &str = "ref: refs/heads/";

/// The branch `workspace`'s worktree is on, or `None` when `HEAD` is
/// detached (a rebase or a bisect under way, so those never read as
/// another branch), the Workspace has no worktree or `HEAD` can't be read.
///
/// # Arguments
///
/// * `shared` - The daemon's state, for the Workspace's place.
/// * `workspace` - The Workspace to read.
pub(crate) fn checked_out_branch(shared: &Shared, workspace: WorkspaceId) -> Option<String> {
    let path = shared
        .state
        .records()
        .workspaces
        .get(&workspace)?
        .place
        .path
        .clone();
    let (git_dir, _common) = git_dirs(&path)?;
    let text = read_small_text(&git_dir.join("HEAD"), HEAD_MAX)?;
    branch_of(&text).map(str::to_owned)
}

/// The branch name a `HEAD` file's text names, if it names one.
fn branch_of(head: &str) -> Option<&str> {
    head.trim()
        .strip_prefix(BRANCH_REF)
        .filter(|name| !name.is_empty())
}

#[cfg(test)]
mod tests {
    use super::branch_of;

    #[test]
    fn a_symbolic_ref_names_its_branch_and_a_commit_names_none() {
        assert_eq!(
            branch_of("ref: refs/heads/octocat/bach-v1\n"),
            Some("octocat/bach-v1")
        );
        assert_eq!(
            branch_of("0123456789abcdef0123456789abcdef01234567\n"),
            None
        );
        assert_eq!(branch_of("ref: refs/heads/\n"), None);
        assert_eq!(branch_of(""), None);
    }
}
