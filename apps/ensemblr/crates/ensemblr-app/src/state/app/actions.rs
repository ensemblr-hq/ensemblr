//! What the app asks of a Workspace: its Board column, pin, name, archive,
//! restore and delete, and adding a Project.

use std::path::PathBuf;

use ensemblr_core::{BoardColumn, WorkspaceId};
use gpui::{AnyWindowHandle, Context, Task};

use super::{AppState, changed};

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
        self.request(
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
        self.request(
            move |client| async move { client.set_pinned(workspace, pinned).await.map(changed) },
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
        self.request(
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

    /// Archives `workspace`: keeps its work, removes its worktree.
    pub(crate) fn archive(
        &self,
        workspace: WorkspaceId,
        window: Option<AnyWindowHandle>,
        cx: &mut Context<'_, Self>,
    ) -> Task<bool> {
        self.request(
            move |client| async move {
                client
                    .archive_workspace(workspace)
                    .await
                    .map(|archived| (Some(archived.summary), archived.notices))
            },
            window,
            cx,
        )
    }

    /// Puts archived `workspace`'s worktree back.
    pub(crate) fn restore(
        &self,
        workspace: WorkspaceId,
        window: Option<AnyWindowHandle>,
        cx: &mut Context<'_, Self>,
    ) -> Task<bool> {
        self.request(
            move |client| async move { client.restore_workspace(workspace).await.map(changed) },
            window,
            cx,
        )
    }

    /// Deletes `workspace` for good; the summaries say it's gone.
    pub(crate) fn delete(
        &self,
        workspace: WorkspaceId,
        window: Option<AnyWindowHandle>,
        cx: &mut Context<'_, Self>,
    ) -> Task<bool> {
        self.request(
            move |client| async move {
                client
                    .delete_workspace(workspace)
                    .await
                    .map(|()| (None, Vec::new()))
            },
            window,
            cx,
        )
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
