//! What the app asks of a Workspace: its Board column, pin, lock, Base
//! branch, name, archive, restore, continue and delete, and adding a
//! Project.

use std::path::PathBuf;

use ensemblr_core::{BoardColumn, WorkspaceId};
use gpui::{AnyWindowHandle, Context, Task};

use super::{AppState, changed};
use crate::model::board;
use crate::model::work_state::Busy;

impl AppState {
    /// Moves `workspace` to `column`, before `before` there or last.
    pub(crate) fn set_column(
        &self,
        workspace: WorkspaceId,
        column: BoardColumn,
        before: Option<WorkspaceId>,
        window: Option<AnyWindowHandle>,
        cx: &mut Context<'_, Self>,
    ) -> Task<bool> {
        let env = self.key(workspace).env;
        let before = match before {
            Some(card) if self.key(card).env != env => {
                let columns = board::columns(self.store(), "", None);
                let order = columns
                    .iter()
                    .filter(|shown| shown.kind == column)
                    .flat_map(board::Column::workspaces);
                board::before_on_its_daemon(order, card, |other| self.key(other).env == env)
            }
            mine => mine,
        };
        self.request_on(
            workspace,
            move |client| async move {
                client
                    .set_column(workspace, column, before)
                    .await
                    .map(changed)
            },
            window,
            cx,
        )
    }

    /// Pins or unpins `workspace`.
    pub(crate) fn set_pinned(
        &self,
        workspace: WorkspaceId,
        pinned: bool,
        window: Option<AnyWindowHandle>,
        cx: &mut Context<'_, Self>,
    ) -> Task<bool> {
        self.request_on(
            workspace,
            move |client| async move { client.set_pinned(workspace, pinned).await.map(changed) },
            window,
            cx,
        )
    }

    /// Locks archived `workspace` against bulk deletion, or unlocks it.
    pub(crate) fn set_locked(
        &self,
        workspace: WorkspaceId,
        locked: bool,
        window: Option<AnyWindowHandle>,
        cx: &mut Context<'_, Self>,
    ) -> Task<bool> {
        self.request_on(
            workspace,
            move |client| async move { client.set_locked(workspace, locked).await.map(changed) },
            window,
            cx,
        )
    }

    /// Sets `workspace`'s Base branch: what its diff compares against and a
    /// new pull request opens into. Its worktree stays as it is.
    pub(crate) fn set_base(
        &self,
        workspace: WorkspaceId,
        base: String,
        window: Option<AnyWindowHandle>,
        cx: &mut Context<'_, Self>,
    ) -> Task<bool> {
        self.request_on(
            workspace,
            move |client| async move { client.set_base(workspace, base).await.map(changed) },
            window,
            cx,
        )
    }

    /// Renames `workspace` as the user does: its branch follows when the
    /// Workspace cut it (ADR 0043 §6).
    pub(crate) fn rename(
        &self,
        workspace: WorkspaceId,
        name: String,
        window: Option<AnyWindowHandle>,
        cx: &mut Context<'_, Self>,
    ) -> Task<bool> {
        self.request_on(
            workspace,
            move |client| async move {
                client
                    .rename_workspace(workspace, Some(name), None)
                    .await
                    .map(changed)
            },
            window,
            cx,
        )
    }

    /// Archives `workspace`: keeps its work, removes its worktree. It shows
    /// as archiving from the moment the user confirms.
    pub(crate) fn archive(
        &mut self,
        workspace: WorkspaceId,
        window: Option<AnyWindowHandle>,
        cx: &mut Context<'_, Self>,
    ) -> Task<bool> {
        let request = move |app: &Self, cx: &mut Context<'_, Self>| {
            app.request_on(
                workspace,
                move |client| async move {
                    client
                        .archive_workspace(workspace)
                        .await
                        .map(|archived| (Some(archived.summary), archived.notices))
                },
                window,
                cx,
            )
        };
        self.held(workspace, Busy::Archiving, request, cx)
    }

    /// Puts `workspace`'s worktree back: an archived one's, or a live one's
    /// that went missing. It shows as restoring from the moment it's asked.
    pub(crate) fn restore(
        &mut self,
        workspace: WorkspaceId,
        window: Option<AnyWindowHandle>,
        cx: &mut Context<'_, Self>,
    ) -> Task<bool> {
        let request = move |app: &Self, cx: &mut Context<'_, Self>| {
            app.request_on(
                workspace,
                move |client| async move { client.restore_workspace(workspace).await.map(changed) },
                window,
                cx,
            )
        };
        self.held(workspace, Busy::Restoring, request, cx)
    }

    /// Moves `workspace`, whose pull request merged, onto a numbered
    /// successor branch forked from its freshly fetched base (ADR 0156). It
    /// shows as continuing from the moment it's asked.
    pub(crate) fn continue_workspace(
        &mut self,
        workspace: WorkspaceId,
        window: Option<AnyWindowHandle>,
        cx: &mut Context<'_, Self>,
    ) -> Task<bool> {
        let request = move |app: &Self, cx: &mut Context<'_, Self>| {
            app.request_on(
                workspace,
                move |client| async move {
                    client
                        .continue_workspace(workspace)
                        .await
                        .map(changed)
                },
                window,
                cx,
            )
        };
        self.held(workspace, Busy::Continuing, request, cx)
    }

    /// Deletes `workspace` for good, locked or not: the user confirmed this
    /// one by itself. The summaries say it's gone. It shows as deleting from
    /// the moment the user confirms.
    pub(crate) fn delete(
        &mut self,
        workspace: WorkspaceId,
        window: Option<AnyWindowHandle>,
        cx: &mut Context<'_, Self>,
    ) -> Task<bool> {
        self.deleting(workspace, false, window, cx)
    }

    /// [`Self::delete`] for a Workspace ticked in History: the daemon refuses
    /// it if it was locked meanwhile (ADR 0230).
    pub(crate) fn delete_unlocked(
        &mut self,
        workspace: WorkspaceId,
        window: Option<AnyWindowHandle>,
        cx: &mut Context<'_, Self>,
    ) -> Task<bool> {
        self.deleting(workspace, true, window, cx)
    }

    /// Asks for `workspace`'s deletion, held as deleting until the answer;
    /// `ticked` asks for the deletion a lock refuses.
    fn deleting(
        &mut self,
        workspace: WorkspaceId,
        ticked: bool,
        window: Option<AnyWindowHandle>,
        cx: &mut Context<'_, Self>,
    ) -> Task<bool> {
        let request = move |app: &Self, cx: &mut Context<'_, Self>| {
            app.request_on(
                workspace,
                move |client| async move {
                    let answer = if ticked {
                        client.delete_unlocked_workspace(workspace).await
                    } else {
                        client.delete_workspace(workspace).await
                    };
                    answer.map(|()| (None, Vec::new()))
                },
                window,
                cx,
            )
        };
        self.held(workspace, Busy::Deleting, request, cx)
    }

    /// Opens the checkout at `path` as a Project.
    pub(crate) fn add_project(
        &self,
        path: PathBuf,
        window: Option<AnyWindowHandle>,
        cx: &mut Context<'_, Self>,
    ) -> Task<bool> {
        self.request(
            move |client| async move { client.add_project(path).await.map(|_| (None, Vec::new())) },
            window,
            cx,
        )
    }
}
