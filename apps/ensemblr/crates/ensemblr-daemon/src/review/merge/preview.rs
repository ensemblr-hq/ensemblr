//! The merge dialog's first step: a fresh refresh with the required checks
//! marked, what blocks the merge, the counts the dialog shows, and what
//! follows the merge.

use std::sync::Arc;
use tokio::time::Instant;

use ensemblr_core::WorkspaceId;
use ensemblr_core::review::merge::{AfterMerge, MergeMethod, MergePreview, blockers, linked_issue};
use ensemblr_core::review::pr::{CheckState, Mergeable};
use ensemblr_core::review::settings;
use ensemblr_protocol::{Failure, ReviewFailure};

use super::base_sync;
use crate::integrations::closing;
use crate::review::changes;
use crate::review::forge::{self, facts};
use crate::shared::Shared;

/// The merge dialog's summary for `workspace`, from a fresh refresh in the
/// daemon's `shared` state. Open comments are counted as the Checks tab counts
/// them: Ensemblr's comments and GitHub's threads.
///
/// # Errors
///
/// [`ReviewFailure::NoPullRequest`], [`ReviewFailure::NotGithub`], or what
/// the refresh fails with.
pub(crate) async fn preview(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
) -> Result<MergePreview, Failure> {
    let facts = facts::live(shared, workspace)?;
    let repo = forge::repo(shared, &facts).await?;
    let snapshot = forge::refresh(shared, workspace, true)
        .await?
        .filter(|snapshot| snapshot.pr.belongs_to(&repo.forge))
        .ok_or(Failure::Review(ReviewFailure::NoPullRequest))?;
    let conflicts = changes::conflicts(shared, workspace)
        .await
        .map(|conflicts| conflicts.against_base)
        .unwrap_or_default();
    let conflicting = snapshot.mergeable == Mergeable::Conflicting || !conflicts.is_empty();
    let pending = snapshot
        .checks
        .iter()
        .filter(|check| check.state == CheckState::Pending)
        .count();
    let (unresolved_comments, open_todos) = shared.review.records.read(workspace, |state| {
        (
            state
                .comments
                .values()
                .filter(|comment| comment.resolved.is_none())
                .count(),
            state.todos.iter().filter(|todo| !todo.done).count(),
        )
    });
    let unresolved_comments = unresolved_comments
        + forge::threads(shared, workspace)
            .await
            .threads
            .iter()
            .filter(|thread| !thread.resolved)
            .count();
    let count = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
    let deadline = Instant::now() + closing::PLAN_PATIENCE;
    let scope = super::closing_scope(&facts);
    let further = closing::plan(shared, &scope, &snapshot.body, deadline)
        .await
        .issues;
    let after = AfterMerge {
        card_done: true,
        issue: linked_issue(&facts.source),
        further,
        base: facts.base.clone(),
        base_sync: base_sync::predict(shared, &facts).await,
        archive: settings::archive_after_merge(&facts.layers.layers()),
    };
    let unmerged_worktrees = shared
        .state
        .records()
        .workspaces
        .get(&workspace)
        .map_or(0, |entry| count(entry.workspace.live_children().count()));
    let preserve_commits = facts.carried(Some(snapshot.head)).await.is_some();
    Ok(MergePreview {
        preserve_commits,
        blockers: blockers(&snapshot.state, &snapshot.checks, conflicting),
        pr: snapshot.pr,
        title: snapshot.title,
        state: snapshot.state,
        head: snapshot.head,
        checks: snapshot.checks,
        pending: count(pending),
        unresolved_comments: count(unresolved_comments),
        open_todos: count(open_todos),
        conflicts,
        after,
        methods: merge_commit_first(repo.methods, preserve_commits),
        unmerged_worktrees,
        override_available: repo.forge.forge == ensemblr_core::forge::Forge::Github,
        merge_policy: repo.merge_policy,
    })
}

/// `methods`, with a merge commit first for a branch that carries another
/// repository's commits, so the dialog starts on the one that keeps their ids.
fn merge_commit_first(mut methods: Vec<MergeMethod>, carried: bool) -> Vec<MergeMethod> {
    if carried {
        methods.sort_by_key(|method| *method != MergeMethod::Merge);
    }
    methods
}
