//! What the app asks of a Workspace's Child worktrees (phase 21, ADR 0205):
//! cut one, merge it back, throw it away. The Workspace's summary, with its
//! children, comes back through the daemon's updates; these calls hand the
//! caller what the answer says besides, and tell the user in `window` when
//! the daemon refuses for any reason a view doesn't say in place.

use std::path::PathBuf;

use ensemblr_client::{Failure, StartTerminal, WorktreeCut};
use ensemblr_core::WorktreeId;
use ensemblr_core::worktree::{MergeRefusal, WorktreeState};

use super::*;

/// How a merge back ended.
#[derive(Debug)]
pub(crate) enum MergeOutcome {
    /// Merged: the child is gone.
    Merged,
    /// Refused, with nothing changed; the header says why in place.
    Refused(MergeRefusal),
    /// Failed some other way, which a toast said.
    Failed,
}

impl AppState {
    /// Runs `work` on the client of the Environment that holds `workspace`.
    fn worktree_call<T, F>(
        &self,
        workspace: WorkspaceId,
        work: impl FnOnce(Client) -> F,
        cx: &mut Context<'_, Self>,
    ) -> Task<Result<T, ClientError>>
    where
        T: Send + 'static,
        F: Future<Output = Result<T, ClientError>> + Send + 'static,
    {
        let (Some(client), Some(io)) = (self.client_for(self.key(workspace).env), &self.io) else {
            return Task::ready(Err(ClientError::Disconnected));
        };
        let running = io.run(work(client.clone()));
        cx.spawn(async move |_, _| running.await.unwrap_or(Err(ClientError::Disconnected)))
    }

    /// Cuts a Child worktree named `name` in `workspace`; `None` when the
    /// daemon refused, which a toast said in `window`.
    pub(crate) fn cut_worktree(
        &self,
        workspace: WorkspaceId,
        name: String,
        window: Option<AnyWindowHandle>,
        cx: &mut Context<'_, Self>,
    ) -> Task<Option<WorktreeCut>> {
        let call = self.worktree_call(
            workspace,
            move |client| async move { client.cut_worktree(workspace, name).await },
            cx,
        );
        cx.spawn(async move |_, cx| match call.await {
            Ok(cut) => Some(cut),
            Err(error) => {
                tracing::warn!(%error, "the daemon refused to cut a worktree");
                if let Some(window) = window {
                    cx.update(|cx| refused(window, &error, cx));
                }
                None
            }
        })
    }

    /// Merges `worktree` back into `workspace`'s root.
    pub(crate) fn merge_worktree(
        &self,
        workspace: WorkspaceId,
        worktree: WorktreeId,
        window: Option<AnyWindowHandle>,
        cx: &mut Context<'_, Self>,
    ) -> Task<MergeOutcome> {
        let call = self.worktree_call(
            workspace,
            move |client| async move { client.merge_worktree(workspace, worktree).await },
            cx,
        );
        cx.spawn(async move |_, cx| match call.await {
            Ok(_) => MergeOutcome::Merged,
            Err(ClientError::Daemon(Failure::MergeRefused { refusal })) => {
                MergeOutcome::Refused(refusal)
            }
            Err(error) => {
                tracing::warn!(%error, "the daemon refused to merge a worktree back");
                if let Some(window) = window {
                    cx.update(|cx| refused(window, &error, cx));
                }
                MergeOutcome::Failed
            }
        })
    }

    /// Discards `worktree`; the snapshot ref that keeps its work, or `None`
    /// when the daemon refused, which a toast said in `window`.
    pub(crate) fn discard_worktree(
        &self,
        workspace: WorkspaceId,
        worktree: WorktreeId,
        window: Option<AnyWindowHandle>,
        cx: &mut Context<'_, Self>,
    ) -> Task<Option<String>> {
        let call = self.worktree_call(
            workspace,
            move |client| async move { client.discard_worktree(workspace, worktree).await },
            cx,
        );
        cx.spawn(async move |_, cx| match call.await {
            Ok(snapshot) => Some(snapshot),
            Err(error) => {
                tracing::warn!(%error, "the daemon refused to discard a worktree");
                if let Some(window) = window {
                    cx.update(|cx| refused(window, &error, cx));
                }
                None
            }
        })
    }

    /// The folder of the live child on `branch` in `workspace`, as the
    /// daemon reports it, and whether it is on this computer, which only a
    /// local folder can be revealed in.
    pub(crate) fn worktree_folder(
        &self,
        workspace: WorkspaceId,
        branch: &str,
    ) -> Option<(PathBuf, bool)> {
        let path = self
            .child_on(workspace, |child| child.branch.as_str() == branch)?
            .1;
        let local = self.key(workspace).env == self.environments.own_key();
        Some((path, local))
    }

    /// The live child of `workspace` that `matches`, and its folder.
    fn child_on(
        &self,
        workspace: WorkspaceId,
        matches: impl Fn(&ensemblr_client::WorktreeSummary) -> bool,
    ) -> Option<(WorktreeId, PathBuf)> {
        // The Workspace's summary, which the store has for every Workspace,
        // opened or not; the detail is only cached once it was opened.
        self.store()
            .workspace(workspace)?
            .children
            .iter()
            .filter(|child| child.state == WorktreeState::Live && matches(child))
            .find_map(|child| Some((child.id, child.path.clone()?)))
    }

    /// Opens a Shell in the dock of `workspace` that runs in the child whose
    /// folder is `folder`.
    pub(crate) fn open_terminal_in(
        &self,
        workspace: WorkspaceId,
        folder: &std::path::Path,
        window: Option<AnyWindowHandle>,
        cx: &mut Context<'_, Self>,
    ) -> Task<bool> {
        let Some((worktree, _)) =
            self.child_on(workspace, |child| child.path.as_deref() == Some(folder))
        else {
            return Task::ready(false);
        };
        let call = self.worktree_call(
            workspace,
            move |client| async move {
                client
                    .start_terminal_in(workspace, Some(worktree), StartTerminal::Shell)
                    .await
            },
            cx,
        );
        cx.spawn(async move |_, cx| match call.await {
            Ok(_) => true,
            Err(error) => {
                tracing::warn!(%error, "the daemon refused to open a terminal");
                if let Some(window) = window {
                    cx.update(|cx| refused(window, &error, cx));
                }
                false
            }
        })
    }
}
