//! The requests that read or change one file or the worktree: a file's
//! diff, a text, a Viewed mark, and discard with its preview.

use std::sync::Arc;

use ensemblr_core::review::{ContentHash, DiffSource, ReviewEvent};
use ensemblr_core::{RepoPath, WorkspaceId, WorktreeId};
use ensemblr_protocol::{
    DiscardPreview, DiscardScope, DiscardToken, Failure, FileDiff, ReviewFailure, SessionState,
    TextAnswer, TextRef,
};
use gix::Repository;

use super::lists::Listing;
use super::sources::{known_files, old_base, put, resolve};
use super::{Fault, blocking, blocking_at, engine, files, lists, read_failed};
use crate::git::WorkspaceGit;
use crate::review::records;
use crate::shared::Shared;
use crate::state::lock;
use crate::stats::side::{Reader, content_hash};
use crate::workspaces;

/// `ReadFileDiff`.
pub(super) async fn read_file_diff(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    source: DiffSource,
    path: RepoPath,
    have: Vec<ContentHash>,
) -> Result<FileDiff, Failure> {
    let known = known_files(shared, workspace, source);
    blocking(shared, workspace, move |repo, git, caches| {
        let entry = known.as_ref().and_then(|files| files.find(&path)).cloned();
        let base = old_base(repo, git, source)?;
        let resolved = resolve(
            repo,
            caches,
            (source, base),
            &path,
            entry.as_ref().map(|(file, _)| file),
        )?;
        engine::file_diff(
            repo,
            caches,
            resolved,
            entry.as_ref().map(|(_, computed)| computed),
            &have,
        )
    })
    .await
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

/// `PreviewDiscard`.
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
        sessions_running: sessions_running(shared, workspace),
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

pub(super) fn count<T>(items: &[T]) -> u32 {
    u32::try_from(items.len()).unwrap_or(u32::MAX)
}

/// How many of `workspace`'s Sessions have a turn going.
fn sessions_running(shared: &Shared, workspace: WorkspaceId) -> u32 {
    let running = shared
        .live
        .hub
        .session_feeds()
        .iter()
        .map(|feed| feed.summary())
        .filter(|summary| {
            summary.workspace == workspace
                && matches!(
                    summary.state,
                    SessionState::Starting
                        | SessionState::Running
                        | SessionState::AwaitingApproval
                        | SessionState::AwaitingAnswer
                )
        })
        .count();
    u32::try_from(running).unwrap_or(u32::MAX)
}
