//! The requests that read or change one file or the worktree: a file's
//! diff, a text, a Viewed mark, and discard with its preview.

use std::sync::Arc;

use ensemblr_core::review::{ChangedFile, ContentHash, DiffSource, ReviewEvent};
use ensemblr_core::{RepoPath, WorkspaceId, WorktreeId};
use ensemblr_protocol::{
    DiscardPreview, DiscardScope, DiscardToken, Failure, FileDiff, ReviewFailure, TextAnswer,
    TextRef,
};
use gix::Repository;

use super::engine::Caches;
use super::lists::Listing;
use super::sources::{known_files, old_base, put, resolve};
use super::{Fault, blocking, blocking_at, engine, files, lists, read_failed};
use crate::git::WorkspaceGit;
use crate::review::records;
use crate::shared::Shared;
use crate::state::lock;
use crate::stats::side::{Computed, Reader, content_hash};
use crate::workspaces;

/// Answers `ReadFileDiff`: the diff of `path` in `source` of `workspace`'s
/// root worktree, read through the daemon's `shared` state, with the texts
/// whose hashes aren't in `have`, those the client holds already.
///
/// # Errors
///
/// An unknown Workspace, or a base or a side of the file that can't be read.
pub(super) async fn read_file_diff(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    source: DiffSource,
    path: RepoPath,
    have: Vec<ContentHash>,
) -> Result<FileDiff, Failure> {
    let known = known_files(shared, workspace, source);
    blocking(shared, workspace, move |repo, git, caches| {
        let entry = known.as_ref().and_then(|files| files.find(&path));
        diff_of(repo, git, caches, source, &path, entry, &have)
    })
    .await
}

/// The diff of `path` in `source` of the worktree `git` describes, read through
/// `repo` and `caches`, with the texts the client doesn't `have`. `entry` is
/// the source's list row for the path, when it has one.
///
/// # Errors
///
/// A base or a side of the file that can't be read.
pub(super) fn diff_of(
    repo: &Repository,
    git: &WorkspaceGit,
    caches: &Caches,
    source: DiffSource,
    path: &RepoPath,
    entry: Option<&(ChangedFile, Arc<Computed>)>,
    have: &[ContentHash],
) -> Result<FileDiff, Fault> {
    let base = old_base(repo, git, source)?;
    let resolved = resolve(
        repo,
        caches,
        (source, base),
        path,
        entry.map(|(file, _)| file),
    )?;
    engine::file_diff(
        repo,
        caches,
        resolved,
        entry.map(|(_, computed)| computed),
        have,
    )
}

/// `ReadText`, in `worktree`, a Child worktree of `workspace`, or in its
/// root worktree for `None`.
pub(super) async fn read_text(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    worktree: Option<WorktreeId>,
    text: TextRef,
) -> Result<TextAnswer, Failure> {
    blocking_at(
        shared,
        workspace,
        worktree,
        move |repo, _, caches| match &text {
            TextRef::Blob { hash } => {
                let known = engine::text(repo, caches, *hash)?;
                Ok(engine::answer(&known, false, None))
            }
            TextRef::File { file } => files::read(repo, caches, file),
        },
    )
    .await
}

/// `SetViewed`: a Viewed mark on what the file holds now (what it held, for
/// a deleted one), or none; then every followed list of the Workspace again.
pub(super) async fn set_viewed(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    path: RepoPath,
    viewed: bool,
) -> Result<(), Failure> {
    let event = if viewed {
        let at = path.clone();
        let content = blocking(shared, workspace, move |repo, git, _| {
            current(repo, git, &at)
        })
        .await?;
        ReviewEvent::FileViewed { path, content }
    } else {
        ReviewEvent::FileUnviewed { path }
    };
    records::record(shared, workspace, event, |_| Ok(()))?;
    let followed: Vec<(DiffSource, Arc<Listing>)> = lock(&shared.review.changes.sources)
        .last
        .iter()
        .filter(|((of, _), _)| *of == workspace)
        .map(|((_, source), (files, _))| (*source, Arc::clone(files)))
        .collect();
    for (source, files) in followed {
        put(shared, workspace, source, files);
    }
    Ok(())
}

/// What `path` holds now in the worktree, else in the All changes base.
fn current(repo: &Repository, git: &WorkspaceGit, path: &RepoPath) -> Result<ContentHash, Fault> {
    if let Some(side) = Reader::new(repo)?.worktree(path.as_str())? {
        return Ok(side.hash);
    }
    let base = old_base(repo, git, DiffSource::AllChanges)?.ok_or_else(read_failed)?;
    match lists::blob_at(repo, base, path.as_str())? {
        Some((id, _)) => Ok(content_hash(id)?),
        None => Err(ReviewFailure::NotAFile { path: path.clone() }.into()),
    }
}

/// Answers `PreviewDiscard`: what discarding `scope` in `workspace` would take
/// away, as counts of tracked and untracked files, the token `Discard` has to
/// show again, and how many Sessions in `shared` run a turn there. Changes
/// nothing.
///
/// # Errors
///
/// An unknown Workspace, or a worktree `git` can't plan the discard of.
pub(super) async fn preview_discard(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    scope: DiscardScope,
) -> Result<DiscardPreview, Failure> {
    let plan = blocking(shared, workspace, move |_, git, _| {
        Ok(super::discard::plan(git, &scope)?)
    })
    .await?;
    Ok(DiscardPreview {
        tracked: plan.tracked_files,
        untracked: count(&plan.untracked),
        token: plan.token,
        sessions_running: crate::checkpoints::turns_running(shared, workspace),
    })
}

/// `Discard`, if what it would do is still what was previewed.
pub(crate) async fn confirm_discard(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    scope: DiscardScope,
    token: DiscardToken,
) -> Result<(u32, u32), Failure> {
    // A Discard that began before a Move's hold must not cross it.
    shared.state.refuse_if_held(workspace)?;
    let plan = blocking(shared, workspace, move |_, git, _| {
        Ok(super::discard::plan(git, &scope)?)
    })
    .await?;
    if plan.token != token {
        return Err(Failure::Review(ReviewFailure::DiscardStale));
    }
    shared.state.refuse_if_held(workspace)?;
    let git = workspaces::git(shared, workspace)?;
    super::discard::run(&shared.config, &git, &plan).await?;
    Ok((plan.tracked_files, count(&plan.untracked)))
}

/// The length of `items` as the wire counts, capped at `u32::MAX`.
pub(super) fn count<T>(items: &[T]) -> u32 {
    u32::try_from(items.len()).unwrap_or(u32::MAX)
}
