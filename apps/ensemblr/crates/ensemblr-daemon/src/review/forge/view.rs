//! The Checks tab as the daemon sends it: the pull request as last seen,
//! its pill, the branch against its upstream and base, the conflicts, the
//! deployment preview and the last refresh's failure.

use std::str::FromStr as _;
use std::sync::Arc;

use ensemblr_core::WorkspaceId;
use ensemblr_core::forge::Forge;
use ensemblr_core::review::merge::GitlabMergePolicy;
use ensemblr_core::review::{CommitId, pr};
use ensemblr_protocol::{ChecksView, GitStatusView, ReviewUpdate};
use gix::ObjectId;

use super::facts::{self, Facts};
use super::monitor::Known;
use crate::git::read;
use crate::review::feeds::Topic;
use crate::review::{changes, comments};
use crate::shared::Shared;
use crate::state::lock;

/// The branch's remote-tracking ref's tip, if it has one.
pub(in crate::review) async fn tracking_tip(facts: &Facts) -> Option<ObjectId> {
    let (worktree, name) = (facts.worktree.clone(), facts.tracking_ref());
    tokio::task::spawn_blocking(move || {
        let repo = read::open(&worktree).ok()?;
        read::resolve(&repo, &name).ok()
    })
    .await
    .ok()
    .flatten()
}

/// The Base branch's remote-tracking ref's tip, if it has one.
pub(in crate::review) async fn base_tip(facts: &Facts) -> Option<ObjectId> {
    let base = facts.base_name()?;
    let (worktree, name) = (
        facts.worktree.clone(),
        format!("refs/remotes/{}/{base}", facts.remote),
    );
    tokio::task::spawn_blocking(move || {
        let repo = read::open(&worktree).ok()?;
        read::resolve(&repo, &name).ok()
    })
    .await
    .ok()
    .flatten()
}

/// The branch against its upstream and its base, from gix.
fn git_status(facts: &Facts) -> GitStatusView {
    let mut status = GitStatusView::default();
    let Ok(repo) = read::open(&facts.worktree) else {
        return status;
    };
    let Ok((head, _)) = read::head(&repo) else {
        return status;
    };
    status.head = CommitId::from_str(&head.to_string()).ok();
    if let Ok(upstream) = read::resolve(&repo, &facts.tracking_ref()) {
        status.upstream = Some(format!("{}/{}", facts.remote, facts.branch));
        status.unpushed = read::ahead_behind(&repo, head, upstream).map_or(0, |(ahead, _)| ahead);
    }
    if let Some(base) = facts.base_name() {
        let name = format!("refs/remotes/{}/{base}", facts.remote);
        if let Ok(base) = read::resolve(&repo, &name)
            && let Ok((ahead, behind)) = read::ahead_behind(&repo, head, base)
        {
            (status.ahead, status.behind) = (ahead, behind);
        }
    }
    status
}

/// `workspace`'s Checks tab as it is now.
///
/// The pull request is read after the worktree's, with no await between it
/// and the send: a view begun before Continue cleared the merged one would
/// otherwise land after the cleared view and bring it back.
pub(in crate::review) async fn checks_view(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
) -> ChecksView {
    let facts = facts::of(shared, workspace).ok();
    let mut view = ChecksView::default();
    if let Some(facts) = facts.as_ref().filter(|facts| !facts.archived) {
        let read = facts.clone();
        view.git = tokio::task::spawn_blocking(move || git_status(&read))
            .await
            .unwrap_or_default();
        view.git.uncommitted = changes::uncommitted(shared, workspace)
            .await
            .unwrap_or_else(|failure| {
                tracing::debug!(%workspace, %failure, "couldn't count the uncommitted files");
                0
            });
        view.conflicts = changes::conflicts(shared, workspace)
            .await
            .unwrap_or_else(|failure| {
                tracing::debug!(%workspace, %failure, "couldn't list the conflicts");
                ensemblr_protocol::ConflictList::default()
            });
    }
    let inner = &shared.review.forge.inner;
    let (forge, merge_policy) = facts.as_ref().map_or((None, None), |facts| {
        known_forge(shared, facts.project)
    });
    inner.with(workspace, |watched| {
        let now = facts::now();
        let awaiting = watched.awaiting_head(now);
        let checking = watched.checking(now);
        ChecksView {
            github: forge == Some(Forge::Github),
            forge,
            pushed_head: awaiting,
            merge_policy,
            pill: pr::pill(
                watched.stored.snapshot.as_ref(),
                checking,
                awaiting.is_some(),
            ),
            pr: watched.stored.snapshot.clone(),
            checking,
            deployment: watched.deployment.clone(),
            fetched_at: watched.stored.fetched_at,
            failure: watched.stored.failure,
            ..view
        }
    })
}

/// `project`'s forge, and what a GitLab project forces on its merges: what
/// the monitor has read of the repository, else what its remote's address
/// says, else GitHub until a refresh says otherwise.
fn known_forge(
    shared: &Shared,
    project: ensemblr_core::ProjectId,
) -> (Option<Forge>, Option<GitlabMergePolicy>) {
    let known = lock(&shared.review.forge.inner.state)
        .repos
        .get(&project)
        .cloned();
    match known {
        Some(Known::Forge { repo, .. }) => (Some(repo.forge.forge), repo.merge_policy),
        Some(Known::NoForge) => (None, None),
        None => (
            Some(
                crate::forge::resolve(shared, project)
                    .map_or(Forge::Github, |repo| repo.forge),
            ),
            None,
        ),
    }
}

/// Sends `workspace`'s Checks tab to its followers, if it has any.
pub(in crate::review) async fn put_checks(shared: &Arc<Shared>, workspace: WorkspaceId) {
    let checks = move || async move {
        ReviewUpdate::Checks {
            checks: Box::new(checks_view(shared, workspace).await),
        }
    };
    comments::put_followed(shared, Topic::Checks(workspace), checks).await;
}
