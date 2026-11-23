//! [`Client`]'s Child worktree requests (phase 21, ADR 0205): cut one,
//! merge it back, throw it away.

use ensemblr_core::bundle::GitOid;
use ensemblr_core::{WorkspaceId, WorktreeId};
use ensemblr_protocol::{Request, Response, WorktreeSummary};

use crate::client::Client;
use crate::error::ClientError;

/// A Child worktree that was cut.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorktreeCut {
    /// The new Child worktree.
    pub summary: WorktreeSummary,
    /// How many uncommitted paths the root worktree holds, which the child
    /// was cut without.
    pub root_uncommitted: u32,
}

/// A Child worktree that was merged back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorktreeMerged {
    /// The commit the root's branch points at now.
    pub commit: GitOid,
    /// How many files the merge changed.
    pub files_changed: u32,
    /// The files it changed, the first few hundred.
    pub files: Vec<String>,
}

impl Client {
    /// Cuts a Child worktree named `name` from `workspace`'s HEAD.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses: the
    /// name breaks a Workspace's rule, or git refused.
    pub async fn cut_worktree(
        &self,
        workspace: WorkspaceId,
        name: String,
    ) -> Result<WorktreeCut, ClientError> {
        match self
            .request(Request::CutWorktree { workspace, name })
            .await?
        {
            Response::WorktreeCut {
                summary,
                root_uncommitted,
            } => Ok(WorktreeCut {
                summary,
                root_uncommitted,
            }),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Merges a Child worktree back into its Workspace's root worktree and
    /// removes it.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses, with
    /// nothing changed: the failure's `merge_refused` says why.
    pub async fn merge_worktree(
        &self,
        workspace: WorkspaceId,
        worktree: WorktreeId,
    ) -> Result<WorktreeMerged, ClientError> {
        match self
            .request(Request::MergeWorktree {
                workspace,
                worktree,
            })
            .await?
        {
            Response::WorktreeMerged {
                commit,
                files_changed,
                files,
            } => Ok(WorktreeMerged {
                commit,
                files_changed,
                files,
            }),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Throws a Child worktree away. Answers the name of the ref that keeps
    /// its work.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn discard_worktree(
        &self,
        workspace: WorkspaceId,
        worktree: WorktreeId,
    ) -> Result<String, ClientError> {
        match self
            .request(Request::DiscardWorktree {
                workspace,
                worktree,
            })
            .await?
        {
            Response::WorktreeDiscarded { snapshot_ref } => Ok(snapshot_ref),
            _ => Err(ClientError::Unexpected),
        }
    }
}
