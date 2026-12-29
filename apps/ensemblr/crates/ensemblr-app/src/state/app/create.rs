//! How `AppState` makes a new Workspace (phase 7 Q4): from the Project's
//! default branch, selected once made, and one at a time per Project, so
//! a double click on `+` makes one.

use std::time::Duration;

use ensemblr_client::{ClientError, NewWorkspace, SourceRequest};
use ensemblr_core::integrations::TrackerIssue;
use ensemblr_core::message::Message;
use ensemblr_core::{EnvironmentId, ProjectId, WorkspaceId};
use gpui::{AnyWindowHandle, AppContext as _, Context, Task};

use super::{AppState, changed};
use crate::model::environment::{At, ProjectAt};
use crate::strings::failures;

/// The least time between two new Workspaces of one Project.
const CREATE_SPACING: Duration = Duration::from_millis(800);

impl AppState {
    /// Creates a Workspace in `project`, a clone on one Environment, from its
    /// default branch (phase 7 Q4) and selects it; a refusal is said in
    /// `window` and `cx` notifies. Answers whether one was made. While one is being made in `project`, and for
    /// [`CREATE_SPACING`] after it was asked for, another isn't: a double
    /// click, a held key or a second path to the same command makes one.
    pub(crate) fn create_workspace(
        &mut self,
        project: ProjectId,
        window: Option<AnyWindowHandle>,
        cx: &mut Context<'_, Self>,
    ) -> Task<bool> {
        if self.client_for(self.project_key(project).env).is_none() || self.io.is_none() {
            return Task::ready(false);
        }
        let source = (None, SourceRequest::DefaultBranch);
        let made = self.create(self.project_key(project), source, true, window, cx);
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
        let source = (None, SourceRequest::DefaultBranch);
        let made = self.create(self.project_key(project), source, false, window, cx);
        cx.background_spawn(async move { made.await.map_err(|error| failures::of(&error)) })
    }

    /// Makes a Workspace of `project`, types `message` into its first tab,
    /// unsent, and opens it. Nothing happens while one is being made.
    ///
    /// # Arguments
    ///
    /// * `project` - The Project.
    /// * `message` - What is typed.
    /// * `window` - Where a refusal is told.
    ///
    /// # Returns
    ///
    /// Whether the Workspace was made, or the daemon's refusal.
    ///
    /// # Errors
    ///
    /// The daemon's refusal, in words.
    pub(crate) fn create_workspace_with_draft(
        &mut self,
        project: ProjectId,
        message: Message,
        window: Option<AnyWindowHandle>,
        cx: &mut Context<'_, Self>,
    ) -> Task<Result<(), String>> {
        let made = self.create_workspace_here(project, window, cx);
        cx.spawn(async move |this, cx| {
            let Some(workspace) = made.await? else {
                return Ok(());
            };
            let _gone = this.update(cx, |app, cx| {
                crate::state::trackers::seed_draft(app, workspace, message);
                cx.emit(super::Ask::Reveal(project));
                app.select(workspace, cx);
            });
            Ok(())
        })
    }

    /// Creates a Workspace in the clone `at`, on the Environment it names,
    /// from `source` under the id `id` the caller picked, and selects it once
    /// made, as
    /// [`Self::create_workspace`]; why it failed goes back to the caller, which
    /// says it in place (Create from…'s chosen row).
    pub(crate) fn create_picked(
        &mut self,
        at: ProjectAt,
        (id, source): (WorkspaceId, SourceRequest),
        window: Option<AnyWindowHandle>,
        cx: &mut Context<'_, Self>,
    ) -> Task<Result<Option<WorkspaceId>, ClientError>> {
        if self.client_for(at.env).is_none() || self.io.is_none() {
            return Task::ready(Err(ClientError::Disconnected));
        }
        self.create(at, (Some(id), source), true, window, cx)
    }

    /// Makes the Workspace in the clone `at`, one at a time per clone, under
    /// the id the caller picked or one the daemon does, and selects it when
    /// `open`.
    ///
    /// # Remarks
    ///
    /// The answer can land before the feed brings the Workspace, which would
    /// unfold its Project, so the Project is unfolded here too. After an
    /// answer the Project takes another create only once the spacing is over,
    /// or at once after a refusal, which made nothing, so Try again goes
    /// through.
    fn create(
        &mut self,
        at: ProjectAt,
        (id, source): (Option<WorkspaceId>, SourceRequest),
        open: bool,
        window: Option<AnyWindowHandle>,
        cx: &mut Context<'_, Self>,
    ) -> Task<Result<Option<WorkspaceId>, ClientError>> {
        let project = at.id;
        if !self.creating.insert(at) {
            return Task::ready(Ok(None));
        }
        cx.notify();
        let spacing = cx.background_executor().timer(CREATE_SPACING);
        let new = NewWorkspace {
            id,
            project,
            source,
            base: None,
            name: None,
            prompt: None,
        };
        let remembered = new.clone();
        let created = self.answer_in(
            at.env,
            move |client| async move { client.create_workspace(new).await.map(changed) },
            window,
            cx,
        );
        cx.spawn(async move |this, cx| {
            let made = created.await;
            if let Ok(Some(id)) = made {
                let _gone = this.update(cx, |app, cx| {
                    app.remember_made(id, (at.env, remembered), None, cx);
                });
            }
            if open && let Ok(Some(id)) = made {
                let _gone = this.update(cx, |app, cx| {
                    cx.emit(super::Ask::Reveal(project));
                    app.select(id, cx);
                });
            }
            let refused = made.is_err();
            cx.spawn(async move |cx| {
                if !refused {
                    spacing.await;
                }
                let _gone = this.update(cx, |app, cx| {
                    app.creating.remove(&at);
                    cx.notify();
                });
            })
            .detach();
            made
        })
    }

    /// Keeps what `workspace` was made from, the request `new` and the
    /// Tracker `issue` when it had one, for a switch to ask another Machine
    /// for the same, and says `env` was the Environment last used for the
    /// Project.
    pub(crate) fn remember_made(
        &mut self,
        workspace: WorkspaceId,
        (env, new): (EnvironmentId, NewWorkspace),
        issue: Option<TrackerIssue>,
        cx: &mut Context<'_, Self>,
    ) {
        cx.emit(super::Ask::LastEnvironment(At::new(env, new.project)));
        self.sources.insert(workspace, (new, issue.map(Box::new)));
    }

    /// The clone of `project` that `+` makes a Workspace in: the one on the
    /// Environment last used for it while that is Ready, else the own
    /// Environment's (`model::environment_picker::target`).
    pub(crate) fn create_target(
        &self,
        project: &crate::model::project::AppProject,
        layout: &crate::state::layout::SavedLayout,
    ) -> ProjectId {
        let env = crate::model::environment_picker::target(project, layout, &self.environments);
        project
            .clone_in(env)
            .map_or_else(|| project.rep(), |clone| clone.id)
    }

    /// Whether a new Workspace is being made in `project`, which its `+`
    /// shows.
    pub(crate) fn is_creating(&self, project: ProjectId) -> bool {
        self.creating.iter().any(|creating| creating.id == project)
    }
}
