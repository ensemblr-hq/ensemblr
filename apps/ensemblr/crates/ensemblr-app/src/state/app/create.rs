//! How `AppState` makes a new Workspace (phase 7 Q4): from the Project's
//! default branch, selected once made, and one at a time per Project, so
//! a double click on `+` makes one.

use std::time::Duration;

use ensemblr_client::{ClientError, NewWorkspace, SourceRequest};
use ensemblr_core::{ProjectId, WorkspaceId};
use gpui::{AnyWindowHandle, AppContext as _, Context, Task};

use super::{AppState, changed};
use crate::strings::failures;

/// The least time between two new Workspaces of one Project.
const CREATE_SPACING: Duration = Duration::from_millis(800);

impl AppState {
    /// Creates a Workspace in `project` from its default branch (phase 7
    /// Q4) and selects it. While one is being made in `project`, and for
    /// [`CREATE_SPACING`] after it was asked for, another isn't: a double
    /// click, a held key or a second path to the same command makes one.
    pub(crate) fn create_workspace(
        &mut self,
        project: ProjectId,
        window: Option<AnyWindowHandle>,
        cx: &mut Context<'_, Self>,
    ) -> Task<bool> {
        self.create_from(project, SourceRequest::DefaultBranch, window, cx)
    }

    /// Creates a Workspace in `project` from `source` (Create from…'s
    /// branch, pull request or default branch) and selects it, one at a
    /// time per Project as [`Self::create_workspace`].
    pub(crate) fn create_from(
        &mut self,
        project: ProjectId,
        source: SourceRequest,
        window: Option<AnyWindowHandle>,
        cx: &mut Context<'_, Self>,
    ) -> Task<bool> {
        if self.client.is_none() || self.io.is_none() {
            return Task::ready(false);
        }
        let made = self.create(project, source, true, window, cx);
        cx.spawn(async move |_, cx| match made.await {
            Ok(made) => made.is_some(),
            Err(error) => {
                if let Some(window) = window {
                    cx.update(|cx| super::refused(window, &error, cx));
                }
                false
            }
        })
    }

    /// Creates a Workspace in `project` from its default branch and leaves
    /// the view where it is: Settings › Scripts' empty state writes to it
    /// next. The new Workspace's id, `None` while another is being made in
    /// `project`, or why the daemon refused, which the caller says in place.
    pub(crate) fn create_workspace_here(
        &mut self,
        project: ProjectId,
        window: Option<AnyWindowHandle>,
        cx: &mut Context<'_, Self>,
    ) -> Task<Result<Option<WorkspaceId>, String>> {
        let made = self.create(project, SourceRequest::DefaultBranch, false, window, cx);
        cx.background_spawn(async move { made.await.map_err(|error| failures::of(&error)) })
    }

    /// Makes the Workspace, one at a time per Project, and selects it
    /// when `open`.
    fn create(
        &mut self,
        project: ProjectId,
        source: SourceRequest,
        open: bool,
        window: Option<AnyWindowHandle>,
        cx: &mut Context<'_, Self>,
    ) -> Task<Result<Option<WorkspaceId>, ClientError>> {
        if !self.creating.insert(project) {
            return Task::ready(Ok(None));
        }
        cx.notify();
        let spacing = cx.background_executor().timer(CREATE_SPACING);
        let new = NewWorkspace {
            project,
            source,
            base: None,
            name: None,
            prompt: None,
        };
        let created = self.answer(
            move |client| async move { client.create_workspace(new).await.map(changed) },
            window,
            cx,
        );
        cx.spawn(async move |this, cx| {
            let made = created.await;
            if open && let Ok(Some(id)) = made {
                let _gone = this.update(cx, |app, cx| app.select(id, cx));
            }
            // The answer goes back now; the Project takes another after the spacing.
            cx.spawn(async move |cx| {
                spacing.await;
                let _gone = this.update(cx, |app, cx| {
                    app.creating.remove(&project);
                    cx.notify();
                });
            })
            .detach();
            made
        })
    }

    /// Whether a new Workspace is being made in `project`, which its `+`
    /// shows.
    pub(crate) fn is_creating(&self, project: ProjectId) -> bool {
        self.creating.contains(&project)
    }

    /// Forgets `project`; its files stay. The daemon refuses while it has
    /// live Workspaces, which the dialog says before asking.
    pub(crate) fn remove_project(
        &self,
        project: ProjectId,
        window: Option<AnyWindowHandle>,
        cx: &mut Context<'_, Self>,
    ) -> Task<bool> {
        self.request(
            move |client| async move {
                client
                    .remove_project(project)
                    .await
                    .map(|()| (None, Vec::new()))
            },
            window,
            cx,
        )
    }
}
