//! The sources' lists between the requests and the feeds: each source's
//! files read in the Workspace's turn, the list they make with the Viewed
//! marks that hold, what each followed topic was sent last, and where one
//! file's sides are in a source.

use std::sync::Arc;

use ensemblr_core::review::{ChangedFile, DiffSource};
use ensemblr_core::{BaseBranch, RepoPath, WorkspaceId};
use ensemblr_protocol::{ChangeList, ChangeTotals, ChangesProblem, Failure, ReviewUpdate};
use gix::{ObjectId, Repository};

use super::engine::Caches;
use super::lists::{self, Listing, Resolved};
use super::{Fault, blocking, read_failed};
use crate::git::WorkspaceGit;
use crate::git::read;
use crate::review::feeds::Topic;
use crate::shared::Shared;
use crate::state::lock;
use crate::stats::{self, Stats};
use crate::watch::Batch;
use crate::workspaces;

/// `source`'s files now, read in the Workspace's turn. All changes reads
/// the worker's stats while the Workspace is watched; Uncommitted keeps its
/// own while followed, worked out again from `batch`'s paths.
pub(super) fn files_now(
    shared: &Shared,
    (repo, git, caches): (&Repository, &WorkspaceGit, &Caches),
    workspace: WorkspaceId,
    source: DiffSource,
    batch: Option<&Batch>,
) -> Result<Listing, Fault> {
    let sources = &shared.review.changes.sources;
    match source {
        DiffSource::AllChanges => {
            let stats = match lock(sources).all.get(&workspace).cloned() {
                Some(stats) => stats,
                None => Arc::new(Stats::compute(git, None)?),
            };
            Ok(lists::from_stats(repo, &stats, true)?)
        }
        DiffSource::Uncommitted => {
            let kept = lock(sources).uncommitted.remove(&workspace);
            let paths = batch
                .filter(|batch| !batch.refs && !batch.index && !batch.rescan)
                .map(|batch| &batch.paths);
            let stats = match (kept, paths) {
                (Some(mut stats), Some(paths)) => {
                    stats.update(git, paths)?;
                    stats
                }
                _ => Stats::uncommitted(git)?,
            };
            let files = lists::from_stats(repo, &stats, false)?;
            let topic = Topic::Changes(workspace, DiffSource::Uncommitted);
            if shared.review.feeds.followed(&topic) {
                lock(sources).uncommitted.insert(workspace, stats);
            }
            Ok(files)
        }
        DiffSource::Commit { commit } => lists::commit(repo, caches, commit),
    }
}

/// `source`'s files now.
pub(super) async fn source_files(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    source: DiffSource,
) -> Result<Listing, Failure> {
    let by = Arc::clone(shared);
    blocking(shared, workspace, move |repo, git, caches| {
        files_now(&by, (repo, git, caches), workspace, source, None)
    })
    .await
}

/// `source`'s files and its list now.
pub(super) async fn listed(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    source: DiffSource,
) -> Result<(Arc<Listing>, ChangeList), Failure> {
    let files = Arc::new(source_files(shared, workspace, source).await?);
    let base = workspaces::git(shared, workspace)?.base;
    let list = change_list_of(shared, workspace, source, &files, base);
    Ok((files, list))
}

/// The list `files` make, with the Viewed marks that hold.
pub(super) fn change_list_of(
    shared: &Shared,
    workspace: WorkspaceId,
    source: DiffSource,
    files: &Listing,
    base: Option<BaseBranch>,
) -> ChangeList {
    let viewed = shared.review.records.read(workspace, |review| {
        files
            .files
            .iter()
            .filter(|(file, _)| review.viewed.is_viewed(&file.path, file.new.or(file.old)))
            .map(|(file, _)| file.path.clone())
            .collect()
    });
    let (added, removed) = files.files.iter().filter_map(|(file, _)| file.lines).fold(
        (0_u64, 0_u64),
        |(added, removed), lines| {
            (
                added + u64::from(lines.added),
                removed + u64::from(lines.removed),
            )
        },
    );
    let (ahead, behind) = files
        .ahead_behind
        .or_else(|| {
            shared
                .live
                .hub
                .changes(workspace)
                .map(|totals| (totals.ahead, totals.behind))
        })
        .unwrap_or_default();
    ChangeList {
        source,
        base,
        files: files.files.iter().map(|(file, _)| file.clone()).collect(),
        totals: ChangeTotals {
            files: u32::try_from(files.files.len()).unwrap_or(u32::MAX),
            added,
            removed,
            ahead,
            behind,
        },
        viewed,
        operation: files.operation,
        degraded: files.degraded,
    }
}

/// Keeps `list` as what `source`'s followers have; whether it differs from
/// what they had.
pub(super) fn remember(
    shared: &Shared,
    workspace: WorkspaceId,
    source: DiffSource,
    files: Arc<Listing>,
    list: &ChangeList,
) -> bool {
    let mut sources = lock(&shared.review.changes.sources);
    let key = (workspace, source);
    if sources.last.get(&key).is_some_and(|(_, last)| last == list) {
        return false;
    }
    sources.last.insert(key, (files, list.clone()));
    true
}

/// Puts `source`'s list from `files` to its followers, unless they have it.
pub(super) fn put(
    shared: &Shared,
    workspace: WorkspaceId,
    source: DiffSource,
    files: Arc<Listing>,
) {
    let topic = Topic::Changes(workspace, source);
    if !shared.review.feeds.followed(&topic) {
        return;
    }
    let base = workspaces::git(shared, workspace)
        .ok()
        .and_then(|git| git.base);
    let list = change_list_of(shared, workspace, source, &files, base);
    if remember(shared, workspace, source, files, &list) {
        shared
            .review
            .feeds
            .put(topic, ReviewUpdate::Changes { list });
    }
}

/// The last list `source`'s followers had, or an empty one, as
/// `Unreadable`.
pub(super) fn unreadable(
    shared: &Shared,
    workspace: WorkspaceId,
    source: DiffSource,
    base: Option<BaseBranch>,
) -> ChangeList {
    let last = lock(&shared.review.changes.sources)
        .last
        .get(&(workspace, source))
        .map(|(_, list)| list.clone());
    ChangeList {
        degraded: Some(ChangesProblem::Unreadable),
        ..last.unwrap_or(ChangeList {
            source,
            base,
            files: Vec::new(),
            totals: ChangeTotals::default(),
            viewed: Vec::new(),
            operation: None,
            degraded: None,
        })
    }
}

/// The files `source` listed last, without reading anything: what a diff
/// takes a rename and the stats' result from.
pub(super) fn known_files(
    shared: &Shared,
    workspace: WorkspaceId,
    source: DiffSource,
) -> Option<Arc<Listing>> {
    let sources = lock(&shared.review.changes.sources);
    if let Some((files, _)) = sources.last.get(&(workspace, source)) {
        return Some(Arc::clone(files));
    }
    let files = match source {
        DiffSource::AllChanges => sources.all.get(&workspace)?.changed(),
        DiffSource::Uncommitted => sources.uncommitted.get(&workspace)?.changed(),
        DiffSource::Commit { .. } => return None,
    };
    Some(Arc::new(Listing {
        files,
        ..Listing::default()
    }))
}

/// The commit `source`'s old sides come from, for a worktree source.
pub(super) fn old_base(
    repo: &Repository,
    git: &WorkspaceGit,
    source: DiffSource,
) -> gix::Result<Option<ObjectId>> {
    let (head, _) = read::head(repo)?;
    Ok(match source {
        DiffSource::AllChanges => Some(stats::merge_base(repo, git, head)?.0),
        DiffSource::Uncommitted => Some(head),
        DiffSource::Commit { .. } => None,
    })
}

/// Where `path`'s sides are in `source`, whose old sides are at `base`.
pub(super) fn resolve(
    repo: &Repository,
    caches: &Caches,
    (source, base): (DiffSource, Option<ObjectId>),
    path: &RepoPath,
    listed: Option<&ChangedFile>,
) -> Result<Resolved, Fault> {
    match (source, base) {
        (DiffSource::Commit { commit }, _) => {
            let files = match listed {
                Some(_) => None,
                None => Some(lists::commit(repo, caches, commit)?),
            };
            let listed = listed.or_else(|| files.as_ref()?.find(path).map(|(file, _)| file));
            lists::in_commit(repo, commit, path, listed)
        }
        (_, Some(base)) => Ok(lists::in_worktree(repo, base, path, listed)?),
        (_, None) => Err(read_failed().into()),
    }
}
