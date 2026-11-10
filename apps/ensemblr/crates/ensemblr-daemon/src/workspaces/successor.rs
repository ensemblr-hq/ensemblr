//! Continuing a Workspace whose pull request merged (ADR 0156; Ensemblr
//! 0.2's guide, "Continuing finished work"). It moves onto a numbered
//! successor, `bach` → `bach-v1` → `bach-v2`, forked from the freshly
//! fetched Base branch with the commits made after the pull request's head
//! replayed on top, and its uncommitted work carried over. The merged
//! branch stays where it is; the Workspace stops resolving to it and to
//! its pull request.
//!
//! The replay happens in the object store alone, so the worktree changes
//! once, by `git switch`: uncommitted work carries over, or the continue is
//! refused naming the files the move would rewrite, and nothing changed.

mod git;

use std::sync::Arc;

use ensemblr_core::events::{NamedBy, WorkspaceEvent};
use ensemblr_core::review::CommitId;
use ensemblr_core::review::pr::PrState;
use ensemblr_core::{BoardColumn, BranchName, NameState, WorkspaceId};
use ensemblr_protocol::{Failure, Response};

use super::names;
use crate::shared::Shared;
use crate::{review, workspaces};

/// `ContinueWorkspace`.
///
/// # Errors
///
/// [`Failure::WorkspaceBusy`] while another operation holds it,
/// [`Failure::NoLiveWorkspace`] unless it is live and ready,
/// [`Failure::NotMerged`] unless its pull request merged,
/// [`Failure::UncommittedWouldBeOverwritten`] when the move would rewrite
/// files with uncommitted changes, and what git fails with.
pub(crate) async fn continue_on(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
) -> Result<Response, Failure> {
    let held = shared.state.workspace_lock(workspace)?;
    let worktree = workspaces::live_worktree(shared, workspace)?;
    let merged = merged_head(shared, workspace)?;
    let (current, root) = names::current(shared, workspace)?;
    let repo = workspaces::git(shared, workspace)?;
    let (start, notice) = git::start(&shared.config, &repo, &root, merged).await?;
    let branch = {
        let git_lock = shared.state.project_lock(current.project);
        let _git = git_lock.lock().await;
        let taken = workspaces::taken(shared, current.project, &root, None)?.branches;
        let name = successor(current.branch.as_str(), |name| taken.contains(name))
            .ok_or(Failure::Internal)?;
        let branch = BranchName::new(name.clone())
            .map_err(|_| Failure::InvalidBranchName { branch: name })?;
        git::switch(&shared.config, &worktree, &branch, &start).await?;
        branch
    };
    let event = WorkspaceEvent::Named {
        name: None,
        branch: Some(branch),
        by: keeping(current.naming),
    };
    workspaces::record(shared, workspace, &event, |_| Ok(()))?;
    review::left_branch(shared, workspace).await;
    names::branch_moved(shared, workspace);
    // The work goes on: a Done card goes back to In progress, last in it.
    // `set_column` takes the Workspace itself, so this lets it go first.
    drop(held);
    if current.column == BoardColumn::Done
        && let Err(failure) =
            workspaces::set_column(shared, workspace, BoardColumn::InProgress, None)
    {
        tracing::warn!(%workspace, %failure, "couldn't move the continued card to In progress");
    }
    workspaces::answer(shared, workspace, notice.into_iter().collect())
}

/// The head `workspace`'s pull request merged at.
fn merged_head(shared: &Shared, workspace: WorkspaceId) -> Result<CommitId, Failure> {
    review::last_pr(shared, workspace)
        .filter(|pr| matches!(pr.state, PrState::Merged { .. }))
        .map(|pr| pr.head)
        .ok_or(Failure::NotMerged)
}

/// Who `Named` says named the Workspace so its [`NameState`] stays: only
/// its branch moves. A placeholder can't be said, so it turns provisional,
/// which an agent may still rename.
const fn keeping(naming: NameState) -> NamedBy {
    if naming.named {
        NamedBy::Agent
    } else if naming.provisional || naming.placeholder {
        NamedBy::Provisional
    } else {
        NamedBy::User
    }
}

/// The branch that continues `branch`: its `-v<n>` marker bumped, never
/// stacked, or `-v1` added, then bumped again past every name `taken`
/// holds. The prefix stays: `octocat/bach` → `octocat/bach-v1`.
fn successor(branch: &str, taken: impl Fn(&str) -> bool) -> Option<String> {
    let marked = branch.rsplit_once("-v").and_then(|(stem, number)| {
        let digits = !stem.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit());
        Some((stem, number.parse::<u32>().ok().filter(|_| digits)?))
    });
    let (stem, last) = marked.unwrap_or((branch, 0));
    (last.checked_add(1)?..=u32::MAX)
        .map(|number| format!("{stem}-v{number}"))
        .find(|name| !taken(name))
}

#[cfg(test)]
mod tests {
    use super::successor;

    fn next(branch: &str, taken: &[&str]) -> Option<String> {
        successor(branch, |name| taken.contains(&name))
    }

    #[test]
    fn a_successor_adds_a_marker_or_bumps_the_one_there() {
        assert_eq!(next("bach", &[]).as_deref(), Some("bach-v1"));
        assert_eq!(next("bach-v1", &[]).as_deref(), Some("bach-v2"));
        assert_eq!(next("bach-v9", &[]).as_deref(), Some("bach-v10"));
        assert_eq!(
            next("octocat/bach-v2", &[]).as_deref(),
            Some("octocat/bach-v3")
        );
    }

    #[test]
    fn a_successor_skips_taken_names() {
        assert_eq!(
            next("bach", &["bach-v1", "bach-v2"]).as_deref(),
            Some("bach-v3")
        );
        assert_eq!(next("bach-v1", &["bach-v2"]).as_deref(), Some("bach-v3"));
    }

    #[test]
    fn what_only_looks_like_a_marker_gets_one_added() {
        assert_eq!(next("dev-version", &[]).as_deref(), Some("dev-version-v1"));
        assert_eq!(
            next("release-v2.1", &[]).as_deref(),
            Some("release-v2.1-v1")
        );
        assert_eq!(next("bach-v+1", &[]).as_deref(), Some("bach-v+1-v1"));
        assert_eq!(next("bach-v", &[]).as_deref(), Some("bach-v-v1"));
    }

    #[test]
    fn a_marker_at_the_end_of_the_numbers_has_no_successor() {
        assert_eq!(next(&format!("bach-v{}", u32::MAX), &[]), None);
    }
}
