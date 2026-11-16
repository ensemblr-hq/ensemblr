//! Moving an untouched Workspace to another Environment (phase 19, ADR
//! 0189): the composer's Environment picker. The Workspace is made again on
//! the Environment picked, from the same request it was made from, and the
//! empty one is removed; if the Project isn't there yet it is cloned first,
//! its log shown in the composer.

use ensemblr_client::across::{self, AcrossError};
use ensemblr_client::settings::CloneLine;
use ensemblr_client::{
    ClientError, NewWorkspace, SourceRequest, WorkspaceSummary, WorkspacesEvent,
};
use ensemblr_core::{EnvironmentId, Ownership, WorkspaceId};
use gpui::{AnyWindowHandle, Context};

use super::{AppState, Ask, Feed};
use crate::model::environment::At;
use crate::model::environment_picker::{self, PickerFacts, Switching, environment_name, untouched};
use crate::model::project;
use crate::strings::{failures, picker as words};

/// What the work running on the I/O runtime tells the app.
enum Step {
    /// A line of the clone's progress.
    Line(CloneLine),
    /// The end: the new Workspace, or why not.
    Done(Box<Result<WorkspaceSummary, AcrossError>>),
}

/// What the I/O runtime does to move a Workspace.
struct Remake {
    from: ensemblr_client::Client,
    to: ensemblr_client::Client,
    workspace: WorkspaceId,
    /// The Project's clone on the target, when it has one.
    present: Option<ensemblr_core::ProjectId>,
    /// The Project's `origin` and the URL to clone it from.
    origin: Option<(String, String)>,
    new: NewWorkspace,
}

impl Remake {
    /// Clones the Project if it isn't there, then makes the Workspace on the
    /// target and removes the first, telling `sender` how it went.
    async fn run(mut self, sender: tokio::sync::mpsc::UnboundedSender<Step>) {
        let project = match (self.present, self.origin.take()) {
            (Some(id), _) => Ok(id),
            (None, Some((origin, url))) => {
                across::ensure_project(&self.to, &origin, &url, |line| {
                    let _gone = sender.send(Step::Line(line));
                })
                .await
                .map(|info| info.id)
            }
            (None, None) => Err(AcrossError::NoRemote),
        };
        let made = match project {
            Ok(project) => {
                self.new.project = project;
                across::recreate_on(&self.from, self.workspace, &self.to, self.new).await
            }
            Err(error) => Err(error),
        };
        let _gone = sender.send(Step::Done(Box::new(made)));
    }
}

impl AppState {
    /// The Machine `workspace` runs on, for its row and card, while the app
    /// has more than one Environment in its list.
    pub(crate) fn environment_mark(&self, workspace: WorkspaceId) -> Option<String> {
        self.has_several_environments()
            .then(|| environment_name(&self.environments, self.key(workspace).env))
    }

    /// Every Environment, This Machine first, for the footer's popover;
    /// empty while the app has only its own.
    pub(crate) fn listed_environments(&self) -> Vec<environment_picker::Down> {
        environment_picker::listed(&self.environments)
    }

    /// Whether `workspace` is untouched: no message sent, none on its way
    /// and no file changed.
    pub(crate) fn is_untouched(&self, workspace: WorkspaceId) -> bool {
        self.store().workspace(workspace).is_some_and(|summary| {
            untouched(summary, self.store(), self.chat.workspaces.get(&workspace))
        })
    }

    /// What the composer's Environment button shows for `workspace`: `None`
    /// unless the app has several Environments and the Workspace is
    /// untouched. `held`: the draft holds attachments, which stay in the
    /// first Workspace's store.
    pub(crate) fn environment_picker(
        &self,
        workspace: WorkspaceId,
        held: bool,
    ) -> Option<PickerFacts> {
        let summary = self.store().workspace(workspace)?;
        if !self.is_untouched(workspace) {
            return None;
        }
        let projects = project::merge(self.project_stores());
        let project = projects
            .iter()
            .find(|project| project.holds(summary.project))?;
        let current = self.key(workspace).env;
        let origin = self
            .environments
            .get(current)
            .and_then(|conn| conn.store.project(summary.project))
            .is_some_and(|info| info.origin.is_some());
        environment_picker::picker(
            &self.environments,
            project,
            current,
            origin,
            held,
            self.switching.get(&workspace),
        )
    }

    /// Moves `workspace` to Environment `to`: the Workspace is made there
    /// from the same request, the Project cloned first when it isn't there,
    /// and the empty one removed. The draft stays with the new Workspace.
    /// A failure leaves the first as it was and says why in the composer.
    pub(crate) fn switch_environment(
        &mut self,
        workspace: WorkspaceId,
        to: EnvironmentId,
        window: Option<AnyWindowHandle>,
        cx: &mut Context<'_, Self>,
    ) {
        let from = self.key(workspace);
        if from.env == to
            || self
                .switching
                .get(&workspace)
                .is_some_and(Switching::running)
        {
            return;
        }
        let Some(summary) = self.store().workspace(workspace).cloned() else {
            return;
        };
        if !self.is_untouched(workspace) {
            return;
        }
        let machine = environment_name(&self.environments, to);
        let (Some(from_client), Some(to_client), Some(io)) = (
            self.client_for(from.env).cloned(),
            self.client_for(to).cloned(),
            self.io.clone(),
        ) else {
            self.fail(
                workspace,
                &machine,
                &failures::of(&ClientError::Disconnected),
                cx,
            );
            return;
        };
        let projects = project::merge(self.project_stores());
        let Some(project) = projects.iter().find(|p| p.holds(summary.project)) else {
            return;
        };
        let source = self
            .environments
            .get(from.env)
            .and_then(|conn| conn.store.project(summary.project))
            .cloned();
        let present = project.clone_in(to).map(|clone| clone.id);
        let origin = source
            .and_then(|info| info.origin.zip(info.origin_url))
            .filter(|(origin, _)| !origin.is_empty());
        let mut new = self
            .sources
            .get(&workspace)
            .cloned()
            .unwrap_or_else(|| rebuilt(&summary));
        new.id = None;
        self.switching.insert(
            workspace,
            Switching {
                to: Some(to),
                to_name: machine.clone(),
                cloning: present.is_none(),
                ..Switching::default()
            },
        );
        cx.notify();
        let remake = Remake {
            from: from_client,
            to: to_client,
            workspace,
            present,
            origin,
            new,
        };
        let mut feed = io.forward(move |sender| remake.run(sender));
        let task = cx.spawn(async move |this, cx| {
            while let Some(step) = feed.recv().await {
                let finished = this
                    .update(cx, |app, cx| match step {
                        Step::Line(line) => {
                            if let Some(switching) = app.switching.get_mut(&workspace) {
                                switching.push(line);
                                cx.notify();
                            }
                            false
                        }
                        Step::Done(made) => {
                            app.switched(workspace, to, *made, window, cx);
                            true
                        }
                    })
                    .unwrap_or(true);
                if finished {
                    return;
                }
            }
        });
        self.switch_tasks.insert(workspace, task);
    }

    /// The Workspace a switch made again in place of `workspace`, once it
    /// has: the views that showed `workspace` follow it there.
    pub(crate) fn successor(&self, workspace: WorkspaceId) -> Option<WorkspaceId> {
        self.successors.get(&workspace).copied()
    }

    /// Stops a switch the user cancelled, or dismisses the one that failed:
    /// the first Workspace was never touched.
    pub(crate) fn cancel_switch(&mut self, workspace: WorkspaceId, cx: &mut Context<'_, Self>) {
        self.switch_tasks.remove(&workspace);
        if self.switching.remove(&workspace).is_some() {
            cx.notify();
        }
    }

    /// The work ended: the Workspace is on `to`, or it stays and the composer
    /// says why.
    pub(crate) fn switched(
        &mut self,
        workspace: WorkspaceId,
        to: EnvironmentId,
        made: Result<WorkspaceSummary, AcrossError>,
        _window: Option<AnyWindowHandle>,
        cx: &mut Context<'_, Self>,
    ) {
        self.switch_tasks.remove(&workspace);
        let machine = environment_name(&self.environments, to);
        let summary = match made {
            Ok(summary) => summary,
            Err(error) => {
                self.fail(workspace, &machine, &why(&error), cx);
                return;
            }
        };
        let from = self.key(workspace);
        let new = summary.id;
        if let Some(slot) = self.environments.slot_of(to) {
            let event = WorkspacesEvent::WorkspaceChanged(summary.clone());
            self.changed = Some(self.fold_slot(slot, Feed::Event(event)));
        }
        if let Some(source) = self.sources.remove(&workspace) {
            self.sources.insert(new, source);
        }
        self.successors.insert(workspace, new);
        self.switching.remove(&workspace);
        // The draft, its text and its model, stay: they move to the new
        // Workspace's tabs.
        if let Some(tabs) = self.chat.workspaces.remove(&workspace) {
            self.chat.workspaces.insert(new, tabs);
        }
        if let Some(slot) = self.environments.slot_of(from.env) {
            let event = WorkspacesEvent::WorkspaceRemoved(workspace);
            self.fold_slot(slot, Feed::Event(event));
        }
        cx.emit(Ask::LastEnvironment(At::new(to, summary.project)));
        self.select(new, cx);
        cx.notify();
    }

    /// Records why a switch failed, for the composer to show.
    fn fail(
        &mut self,
        workspace: WorkspaceId,
        machine: &str,
        reason: &str,
        cx: &mut Context<'_, Self>,
    ) {
        let mut switching = self.switching.remove(&workspace).unwrap_or_default();
        switching.cloning = false;
        switching.error = Some(format!("{} {reason}", words::failed(machine)));
        self.switching.insert(workspace, switching);
        cx.notify();
    }
}

/// The request `summary`'s Workspace most likely was made from, for one
/// the app didn't make itself: a branch it adopted is adopted again; one it
/// cut comes from the default branch, with its name when the user chose it.
fn rebuilt(summary: &WorkspaceSummary) -> NewWorkspace {
    let source = match summary.ownership {
        Ownership::Adopted => SourceRequest::Branch {
            name: summary.branch.to_string(),
            duplicate: false,
        },
        Ownership::Cut => SourceRequest::DefaultBranch,
    };
    NewWorkspace {
        id: None,
        project: summary.project,
        source,
        base: summary.base.as_ref().map(ToString::to_string),
        name: None,
        prompt: None,
    }
}

/// What an [`AcrossError`] says to the user.
fn why(error: &AcrossError) -> String {
    match error {
        AcrossError::Touched => words::TOUCHED.to_owned(),
        AcrossError::NoRemote => words::NO_REMOTE.to_owned(),
        AcrossError::Client(error) => failures::of(error),
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_client::WorkspacesEvent;
    use ensemblr_core::EnvironmentId;

    use super::*;
    use crate::model::sidebar::{self, Row};
    use crate::model::workspaces::Everything;
    use crate::model::workspaces::testing::{project, project_id, workspace, workspace_id};
    use crate::state::environments::Slot;
    use crate::state::layout::SavedLayout;

    fn env(n: u128) -> EnvironmentId {
        EnvironmentId::from_uuid(uuid::Uuid::from_u128(n))
    }

    /// Two Environments that both clone `github.com/o/r`, one Workspace each,
    /// and a Project and Workspace only the second has.
    fn two() -> AppState {
        let origin = Some("github.com/o/r".to_owned());
        let (mut mine, mut theirs) = (project(1, "r"), project(101, "r"));
        mine.origin.clone_from(&origin);
        theirs.origin = origin;
        let mut app = AppState::offline();
        app.fold(Feed::Event(WorkspacesEvent::Resubscribed {
            projects: vec![mine],
            workspaces: vec![workspace(1, 1, "mine")],
            sessions: Vec::new(),
            harnesses: Vec::new(),
        }));
        app.with_own_environment(env(1)).with_ready_environment(
            env(2),
            "Studio",
            Everything {
                projects: vec![theirs, project(102, "only there")],
                workspaces: vec![workspace(101, 101, "theirs"), workspace(102, 102, "alone")],
                ..Everything::default()
            },
        )
    }

    #[test]
    fn clones_of_one_origin_are_one_header_with_both_environments_workspaces() {
        let app = two();
        let layout = SavedLayout::default();
        let rows = sidebar::rows(app.store(), &app.projects(&layout), &layout, "");
        let headers = rows
            .iter()
            .filter(|row| matches!(row, Row::ProjectHeader { .. }))
            .count();
        let listed: Vec<_> = rows
            .iter()
            .filter_map(|row| match row {
                Row::Workspace { id, .. } => Some(*id),
                _ => None,
            })
            .collect();
        assert_eq!(headers, 2, "one for the shared Project, one for the other");
        assert_eq!(
            listed,
            [workspace_id(1), workspace_id(101), workspace_id(102)]
        );
        assert_eq!(app.key(workspace_id(101)).env, env(2));
        assert_eq!(app.key(workspace_id(1)).env, env(1));
        assert_eq!(app.project_key(project_id(101)).env, env(2));
    }

    #[test]
    fn an_environment_that_drops_out_takes_its_workspaces_off_the_lists() {
        let mut app = two();
        assert_eq!(app.store().workspaces().count(), 3);
        app.fold_into(Slot::Other(0), Feed::Event(WorkspacesEvent::Disconnected));
        let layout = SavedLayout::default();
        assert_eq!(app.store().workspaces().count(), 1);
        let rows = sidebar::rows(app.store(), &app.projects(&layout), &layout, "");
        assert_eq!(
            rows.iter()
                .filter(|row| matches!(row, Row::Workspace { .. }))
                .count(),
            1
        );
    }

    #[test]
    fn a_local_disconnection_keeps_the_remote_environment_usable() {
        let mut app = two();
        app.fold(Feed::Event(WorkspacesEvent::Disconnected));
        assert_eq!(app.store().workspaces().count(), 2);
        assert_eq!(app.projects(&SavedLayout::default()).len(), 2);
        assert_eq!(app.connection(), crate::model::Connection::Ready);
    }

    #[gpui::test]
    fn removing_a_connected_environment_clears_its_rows_and_selection(
        cx: &mut gpui::TestAppContext,
    ) {
        use gpui::AppContext as _;
        let app = cx.new(|_| two());
        app.update(cx, |app, cx| {
            app.select(workspace_id(101), cx);
            assert_eq!(app.selected(), Some(workspace_id(101)));
            app.remove_environment(0, cx);
            assert_eq!(app.store().workspaces().count(), 1);
            assert_eq!(app.selected(), None);
        });
    }

    #[test]
    fn a_change_in_one_environment_reaches_the_merged_store() {
        let mut app = two();
        let renamed = workspace(101, 101, "renamed there");
        app.fold_into(
            Slot::Other(0),
            Feed::Event(WorkspacesEvent::WorkspaceChanged(renamed)),
        );
        let name = app
            .store()
            .workspace(workspace_id(101))
            .map(|summary| summary.name.as_str().to_owned());
        assert_eq!(name.as_deref(), Some("renamed there"));
    }

    #[test]
    fn a_moved_workspace_stays_live_after_delayed_source_events() {
        let mut app = two();
        let moved = workspace(1, 101, "moved");
        app.fold_into(
            Slot::Other(0),
            Feed::Event(WorkspacesEvent::WorkspaceChanged(moved)),
        );
        let mut archived = workspace(1, 1, "mine");
        archived.lifecycle = ensemblr_core::Lifecycle::Archived;
        app.fold(Feed::Event(WorkspacesEvent::WorkspaceChanged(archived)));
        assert!(app.store().live().any(|ws| ws.id == workspace_id(1)));
        assert_eq!(
            app.store().workspace(workspace_id(1)).unwrap().project,
            project_id(101)
        );
        app.fold(Feed::Event(WorkspacesEvent::WorkspaceRemoved(
            workspace_id(1),
        )));
        assert!(app.store().live().any(|ws| ws.id == workspace_id(1)));
    }

    #[test]
    fn a_workspace_made_without_a_recorded_request_is_remade_from_the_default_branch() {
        let summary = workspace(1, 1, "x");
        let new = rebuilt(&summary);
        assert_eq!(new.source, SourceRequest::DefaultBranch);
        assert_eq!(new.project, summary.project);
        assert_eq!(new.id, None);
    }

    #[test]
    fn the_unreachable_environments_details_come_from_ssh_as_it_wrote_them() {
        use ensemblr_client::DialError;
        let error = ClientError::Unroutable(DialError::Ssh {
            target: "box".to_owned(),
            status: Some(255),
            stderr: "ssh: connect to host box port 22: Operation timed out\n".to_owned(),
        });
        assert_eq!(
            environment_picker::dial_details(&error),
            ["ssh: connect to host box port 22: Operation timed out"]
        );
    }
}
