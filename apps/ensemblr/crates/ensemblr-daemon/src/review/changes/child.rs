//! A Child worktree's Changes (ADR 0205): what it holds beyond the root's
//! branch, read-only.
//!
//! The root's sources are keyed by Workspace all the way down (the
//! watcher's stats, the lists each topic was last sent, the Viewed marks),
//! so a child doesn't share them: each read works its list out again from
//! a [`WorkspaceGit`] of the child's folder whose base is the root's
//! branch, the merge base of the two being All changes' old side. A child
//! has no Viewed marks and no comments.
//!
//! A subscription follows a [`Topic::ChildChanges`] of its own and is sent
//! a fresh list when [`refresh`] runs: as a turn of a Session in the child
//! ends and as the root's `HEAD` moves, not on every edit (the watcher
//! watches the root's folder only).

use std::sync::Arc;

use ensemblr_core::review::ContentHash;
use ensemblr_core::review::{ChangedFile, DiffSource};
use ensemblr_core::{BaseBranch, RepoPath, WorkspaceId, WorktreeId};
use ensemblr_protocol::{
    ChangeList, ChangeTotals, ChangesProblem, CommitInfo, Failure, FileDiff, ReviewResponse,
    ReviewUpdate,
};

use super::lists::{self, Listing};
use super::sources::{change_list_of, old_base, resolve};
use super::{PatchText, WholeFiles, blocking_in, engine};
use crate::git::WorkspaceGit;
use crate::outbox::Subscriber;
use crate::review::feeds::Topic;
use crate::shared::Shared;
use crate::stats::Stats;
use crate::workspaces::children;

/// A live child to read.
#[derive(Debug, Clone)]
pub(crate) struct Child {
    workspace: WorkspaceId,
    worktree: WorktreeId,
    git: WorkspaceGit,
}

impl Child {
    /// The live child `worktree` of `workspace`.
    ///
    /// # Errors
    ///
    /// [`Failure::WorktreeNotFound`] for one that isn't live, and the
    /// Workspace's own failures.
    pub(crate) fn open(
        shared: &Shared,
        workspace: WorkspaceId,
        worktree: WorktreeId,
    ) -> Result<Self, Failure> {
        Ok(Self {
            workspace,
            worktree,
            git: children::git(shared, workspace, worktree)?,
        })
    }

    /// The root's branch, which the lists show as its base.
    pub(crate) fn root_branch(&self) -> &str {
        self.git
            .base
            .as_ref()
            .and_then(|base| base.as_str().strip_prefix("refs/heads/"))
            .unwrap_or("HEAD")
    }

    fn base(&self) -> Option<BaseBranch> {
        BaseBranch::new(self.root_branch()).ok()
    }
}

/// `source`'s files now.
async fn files(
    shared: &Arc<Shared>,
    child: &Child,
    source: DiffSource,
) -> Result<Listing, Failure> {
    blocking_in(
        shared,
        child.workspace,
        child.git.clone(),
        move |repo, git, caches| {
            Ok(match source {
                DiffSource::AllChanges => {
                    lists::from_stats(repo, &Stats::compute(git, None)?, true)?
                }
                DiffSource::Uncommitted => {
                    lists::from_stats(repo, &Stats::uncommitted(git)?, false)?
                }
                DiffSource::Commit { commit } => lists::commit(repo, caches, commit)?,
            })
        },
    )
    .await
}

/// `source`'s list now, with no Viewed marks.
pub(crate) async fn change_list(
    shared: &Arc<Shared>,
    child: &Child,
    source: DiffSource,
) -> Result<ChangeList, Failure> {
    let listing = files(shared, child, source).await?;
    Ok(list_of(shared, child, source, &listing))
}

fn list_of(shared: &Shared, child: &Child, source: DiffSource, listing: &Listing) -> ChangeList {
    let mut list = change_list_of(shared, child.workspace, source, listing, child.base());
    // The root's marks and totals are the root's.
    list.viewed.clear();
    let (ahead, behind) = listing.ahead_behind.unwrap_or_default();
    list.totals.ahead = ahead;
    list.totals.behind = behind;
    list
}

/// An empty list that says it couldn't be read.
fn unreadable(child: &Child, source: DiffSource) -> ChangeList {
    ChangeList {
        source,
        base: child.base(),
        files: Vec::new(),
        totals: ChangeTotals::default(),
        viewed: Vec::new(),
        operation: None,
        degraded: Some(ChangesProblem::Unreadable),
    }
}

/// Opens a subscription to a child's `source`: follows its topic and
/// answers the list as it is now.
///
/// # Errors
///
/// [`Failure::WorktreeNotFound`] for a child that isn't live, and the
/// Workspace's own failures.
pub(crate) async fn subscribe(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    worktree: WorktreeId,
    source: DiffSource,
    subscriber: Subscriber,
) -> Result<ReviewResponse, Failure> {
    let child = Child::open(shared, workspace, worktree)?;
    shared
        .review
        .feeds
        .follow(Topic::ChildChanges(workspace, worktree, source), subscriber);
    let list = change_list(shared, &child, source)
        .await
        .unwrap_or_else(|failure| {
            tracing::warn!(?failure, %workspace, %worktree, "couldn't read a child's change list");
            unreadable(&child, source)
        });
    Ok(ReviewResponse::ChangesSubscribed { list })
}

/// Sends every followed list and the files of `worktree` again, to whoever
/// follows them.
pub(crate) async fn refresh(shared: &Arc<Shared>, workspace: WorkspaceId, worktree: WorktreeId) {
    let files = Topic::ChildFiles(workspace, worktree);
    if shared.review.feeds.followed(&files) {
        shared.review.feeds.put(files, ReviewUpdate::Files);
    }
    let followed: Vec<DiffSource> = shared
        .review
        .feeds
        .topics(workspace)
        .into_iter()
        .filter_map(|topic| match topic {
            Topic::ChildChanges(_, of, source) if of == worktree => Some(source),
            _ => None,
        })
        .filter(|source| !matches!(source, DiffSource::Commit { .. }))
        .collect();
    if followed.is_empty() {
        return;
    }
    let Ok(child) = Child::open(shared, workspace, worktree) else {
        return;
    };
    for source in followed {
        let list = change_list(shared, &child, source)
            .await
            .unwrap_or_else(|_| unreadable(&child, source));
        shared.review.feeds.put(
            Topic::ChildChanges(workspace, worktree, source),
            ReviewUpdate::Changes { list },
        );
    }
}

/// `ListCommits` of a child: its commits since the merge base.
pub(crate) async fn commits(
    shared: &Arc<Shared>,
    child: &Child,
    limit: u32,
) -> Result<Vec<CommitInfo>, Failure> {
    blocking_in(
        shared,
        child.workspace,
        child.git.clone(),
        move |repo, git, _| lists::commits(repo, git, limit),
    )
    .await
}

/// `ReadFileDiff` of a child.
pub(crate) async fn file_diff(
    shared: &Arc<Shared>,
    child: &Child,
    source: DiffSource,
    path: RepoPath,
    have: Vec<ContentHash>,
) -> Result<FileDiff, Failure> {
    let known = files(shared, child, source).await?;
    blocking_in(
        shared,
        child.workspace,
        child.git.clone(),
        move |repo, git, caches| {
            let entry = known.find(&path);
            let base = old_base(repo, git, source)?;
            let resolved = resolve(
                repo,
                caches,
                (source, base),
                &path,
                entry.map(|(file, _)| file),
            )?;
            engine::file_diff(
                repo,
                caches,
                resolved,
                entry.map(|(_, computed)| computed),
                &have,
            )
        },
    )
    .await
}

/// One changed file of a child as patch text, cut at a hunk boundary to fit
/// `budget` characters.
pub(crate) async fn file_patch(
    shared: &Arc<Shared>,
    child: &Child,
    source: DiffSource,
    path: &RepoPath,
    budget: usize,
) -> Result<ensemblr_core::review::patch::FilePatch, Failure> {
    let known = files(shared, child, source).await?;
    let path = path.clone();
    blocking_in(
        shared,
        child.workspace,
        child.git.clone(),
        move |repo, git, caches| {
            let listed: Option<&ChangedFile> = known.find(&path).map(|(file, _)| file);
            let base = old_base(repo, git, source)?;
            let resolved = resolve(repo, caches, (source, base), &path, listed)?;
            engine::file_patch(repo, &resolved, budget)
        },
    )
    .await
}

/// Every changed file of a child as patch text, cut on whole files to fit
/// `budget` characters.
pub(crate) async fn patch(
    shared: &Arc<Shared>,
    child: &Child,
    source: DiffSource,
    budget: usize,
) -> Result<PatchText, Failure> {
    let listing = files(shared, child, source).await?;
    blocking_in(
        shared,
        child.workspace,
        child.git.clone(),
        move |repo, git, caches| {
            let base = old_base(repo, git, source)?;
            let mut whole = WholeFiles::new(budget);
            for (file, _) in &listing.files {
                whole.offer(&file.path, || {
                    let resolved = resolve(repo, caches, (source, base), &file.path, Some(file))?;
                    Ok(engine::file_patch(repo, &resolved, usize::MAX)?.text)
                })?;
            }
            Ok(whole.patch)
        },
    )
    .await
}
