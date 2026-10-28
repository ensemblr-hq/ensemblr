//! How `AppState` makes a new Workspace (phase 7 Q4): from the Project's
//! default branch, selected once made, and one at a time per Project, so
//! a double click on `+` makes one.

use std::time::Duration;

use ensemblr_client::{NewWorkspace, SourceRequest};
use ensemblr_core::ProjectId;
use gpui::{AnyWindowHandle, Context, Task};

use super::{AppState, changed};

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
        if !self.creating.insert(project) {
            return Task::ready(false);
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
        let created = self.request(
            move |client| async move { client.create_workspace(new).await.map(changed) },
            window,
            cx,
        );
        cx.spawn(async move |this, cx| {
            // The newest live Workspace of the Project is the one made.
            let made = created.await
                && this
                    .update(cx, |app, cx| {
                        let newest = app
                            .store
                            .live()
                            .filter(|workspace| workspace.project == project)
                            .map(|workspace| workspace.id)
                            .max();
                        if let Some(newest) = newest {
                            app.select(newest, cx);
                        }
                    })
                    .is_ok();
            spacing.await;
            let _gone = this.update(cx, |app, cx| {
                app.creating.remove(&project);
                cx.notify();
            });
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
