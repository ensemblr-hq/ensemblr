//! A Workspace's Child worktrees (phase 21, ADR 0205, 0206): cutting one
//! from the root worktree's HEAD, merging it back, discarding it, and where
//! each one's folder is. The pure rules are `ensemblr_core::worktree`'s;
//! this module runs git and records the events.
//!
//! The functions below are the contract the phase's parts fill in. Until
//! they do, the three that change something answer
//! [`Failure::Unsupported`].

use std::path::PathBuf;

use ensemblr_core::bundle::GitOid;
use ensemblr_core::worktree::WorktreeName;
use ensemblr_core::{SessionId, Workspace, WorkspaceId, WorktreeId};
use ensemblr_protocol::{Failure, Request, Response, WorktreeSummary};

use crate::shared::Shared;

/// A Child worktree that was cut.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Cut {
    /// The new child, as the lists show it.
    pub(crate) summary: WorktreeSummary,
    /// Its folder.
    pub(crate) path: PathBuf,
    /// How many uncommitted paths the root worktree holds, which the child
    /// was cut without.
    pub(crate) root_uncommitted: u32,
}

/// A Child worktree that was merged back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Merged {
    /// The commit the root's branch points at now.
    pub(crate) commit: GitOid,
    /// How many files the merge changed in the root.
    pub(crate) files_changed: u32,
}

/// The answer to `CutWorktree`, `MergeWorktree` and `DiscardWorktree`;
/// anything else is [`Failure::Unsupported`].
///
/// # Errors
///
/// What [`cut`], [`merge_back`] and [`discard`] fail with, and
/// [`Failure::InvalidName`] for a name a Workspace's rule refuses.
pub(crate) async fn handle(shared: &Shared, request: Request) -> Result<Response, Failure> {
    match request {
        Request::CutWorktree { workspace, name } => {
            let name = WorktreeName::new(name).map_err(|problem| Failure::InvalidName { problem })?;
            let cut = cut(shared, workspace, name, None).await?;
            Ok(Response::WorktreeCut {
                summary: cut.summary,
                root_uncommitted: cut.root_uncommitted,
            })
        }
        Request::MergeWorktree {
            workspace,
            worktree,
        } => {
            let merged = merge_back(shared, workspace, worktree).await?;
            Ok(Response::WorktreeMerged {
                commit: merged.commit,
                files_changed: merged.files_changed,
            })
        }
        Request::DiscardWorktree {
            workspace,
            worktree,
        } => {
            let snapshot_ref = discard(shared, workspace, worktree).await?;
            Ok(Response::WorktreeDiscarded { snapshot_ref })
        }
        _ => Err(Failure::Unsupported),
    }
}

/// Cuts a Child worktree named `name` from `workspace`'s HEAD, on its own
/// branch, in its own folder; `cut_by` is the Session that asked, `None`
/// for the user.
///
/// # Errors
///
/// [`Failure::WorktreeCutRefused`] when git refuses; the Workspace's own
/// failures when it isn't live.
#[expect(
    clippy::unused_async,
    reason = "a stub: the part that fills it in awaits git"
)]
pub(crate) async fn cut(
    _shared: &Shared,
    _workspace: WorkspaceId,
    _name: WorktreeName,
    _cut_by: Option<SessionId>,
) -> Result<Cut, Failure> {
    Err(Failure::Unsupported)
}

/// Merges `worktree` back into `workspace`'s root worktree, then closes its
/// Sessions, stops its terminals, removes its folder and deletes its
/// branch. Refused with nothing changed as [`Failure::MergeRefused`].
///
/// # Errors
///
/// [`Failure::MergeRefused`], or [`Failure::WorktreeNotFound`] for a child
/// the Workspace doesn't hold.
#[expect(
    clippy::unused_async,
    reason = "a stub: the part that fills it in awaits git"
)]
pub(crate) async fn merge_back(
    _shared: &Shared,
    _workspace: WorkspaceId,
    _worktree: WorktreeId,
) -> Result<Merged, Failure> {
    Err(Failure::Unsupported)
}

/// Throws `worktree` away: snapshots its work under a ref, then closes its
/// Sessions, stops its terminals, removes its folder and deletes its
/// branch. Answers the snapshot ref's name.
///
/// # Errors
///
/// [`Failure::WorktreeNotFound`] for a child the Workspace doesn't hold.
#[expect(
    clippy::unused_async,
    reason = "a stub: the part that fills it in awaits git"
)]
pub(crate) async fn discard(
    _shared: &Shared,
    _workspace: WorkspaceId,
    _worktree: WorktreeId,
) -> Result<String, Failure> {
    Err(Failure::Unsupported)
}

/// Where a live child's folder is on this Machine,
/// `<root>/worktrees/<repo-slug>/<workspace-slug>/<child-slug>`; `None` for
/// a child that isn't live or a Workspace that isn't here.
#[expect(dead_code, reason = "phase 21's session and terminal parts call it")]
pub(crate) const fn path(
    _shared: &Shared,
    _workspace: WorkspaceId,
    _worktree: WorktreeId,
) -> Option<PathBuf> {
    None
}

/// `workspace`'s Child worktrees as every list shows them, in every state.
/// `ahead`, `behind` and `dirty` are `None` until a part that reads git
/// fills them in; the Session counts come from the record.
pub(crate) fn summaries(_shared: &Shared, workspace: &Workspace) -> Vec<WorktreeSummary> {
    workspace
        .children
        .values()
        .map(|child| {
            let open = workspace
                .sessions
                .values()
                .filter(|session| !session.closed && session.worktree == Some(child.id))
                .count();
            WorktreeSummary {
                id: child.id,
                name: child.name.clone(),
                branch: child.branch.clone(),
                state: child.state.clone(),
                ahead: None,
                behind: None,
                dirty: None,
                sessions: u32::try_from(open).unwrap_or(u32::MAX),
                working: 0,
            }
        })
        .collect()
}
