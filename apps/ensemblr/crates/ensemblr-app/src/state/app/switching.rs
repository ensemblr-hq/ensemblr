//! Moving an untouched Workspace to another Environment (phase 19, ADR
//! 0189): the composer's Environment picker. The Workspace is made again on
//! the Environment picked, from the same request it was made from, and the
//! empty one is removed; if the Project isn't there yet it is cloned first,
//! the composer saying so with a spinner.

use crate::model::project::AppProject;
use crate::state::environments::list::Choice;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use ensemblr_client::across::{self, AcrossError};
use ensemblr_client::{
    ClientError, NewWorkspace, SourceRequest, WorkspaceSummary, WorkspacesEvent,
};
use ensemblr_core::integrations::TrackerIssue;
use ensemblr_core::message::Message;
use ensemblr_core::queue::JobOwner;
use ensemblr_core::{EnvironmentId, Ownership, ProjectId, WorkspaceId};
use gpui::Context;

use super::place::{Place, why};
use super::{AppState, Ask, Feed};
use crate::model::chat::TabKey;
use crate::model::environment::At;
use crate::model::environment_picker::{self, PickerFacts, Switching, environment_name, untouched};
use crate::model::project;
use crate::strings::{failures, picker as words};

/// What the I/O runtime does to move a Workspace.
struct Remake {
    from: ensemblr_client::Client,
    to: ensemblr_client::Client,
    workspace: WorkspaceId,
    /// The Project on the target.
    place: Place,
    new: NewWorkspace,
    /// The Tracker issue the Workspace was made from, whose account is the
    /// target's to name.
    issue: Option<Box<TrackerIssue>>,
    /// Set when the user cancelled: checked before the Workspace is made
    /// again, the one step that can't be taken back.
    cancelled: Arc<AtomicBool>,
}

impl Remake {
    /// Finds the target's account for the issue, clones the Project if it
    /// isn't there, then makes the Workspace on the target and removes the
    /// first: the new Workspace, `None` when it was cancelled before that
    /// began, or why not.
    async fn run(mut self) -> Result<Option<WorkspaceSummary>, AcrossError> {
        if let Some(issue) = &self.issue {
            let (assigned_ok, id) = match &self.new.source {
                SourceRequest::Issue {
                    assigned_ok, id, ..
                } => (*assigned_ok, id.clone()),
                _ => (false, None),
            };
            self.new.source = across::issue_source(&self.to, issue, assigned_ok, id)
                .await?
                .ok_or(AcrossError::NotSignedIn)?;
        }
        let (project, _) = self.place.project().await?;
        if self.cancelled.load(Ordering::Acquire) {
            return Ok(None);
        }
        self.new.project = project;
        across::recreate_on(&self.from, self.workspace, &self.to, self.new)
            .await
            .map(Some)
    }
}

impl AppState {
    /// The Machine `workspace` runs on, for its row and card, while the app
    /// has more than one Environment in its list.
    pub(crate) fn environment_mark(&self, workspace: WorkspaceId) -> Option<String> {
        self.has_several_environments()
            .then(|| environment_name(&self.environments, self.key(workspace).env))
    }

    /// The Machine a job of `owner` runs on, as [`Self::environment_mark`]
    /// says it for a Workspace; an automation's job runs where its Project
    /// is cloned.
    pub(crate) fn owner_environment_mark(&self, owner: &JobOwner) -> Option<String> {
        match owner {
            JobOwner::Workspace { workspace } => self.environment_mark(*workspace),
            JobOwner::Automation { project, .. } => self.project_environment_mark(*project),
        }
    }

    /// The Machine that holds `project`'s clone, as a sentence names it.
    pub(crate) fn project_environment_name(&self, project: ProjectId) -> String {
        environment_name(&self.environments, self.project_key(project).env)
    }

    /// [`Self::project_environment_name`] while the app has more than one
    /// Environment, for a mark beside the repository.
    pub(crate) fn project_environment_mark(&self, project: ProjectId) -> Option<String> {
        self.has_several_environments()
            .then(|| self.project_environment_name(project))
    }

    /// `project`'s repository and the connected Environments that hold a
    /// clone of it, This Machine first; `None` when no connected one does.
    pub(crate) fn holders(&self, project: ProjectId) -> Option<(AppProject, Vec<Choice>)> {
        let held = project::merge(self.project_stores())
            .into_iter()
            .find(|held| held.holds(project))?;
        let choices = self
            .environment_choices()
            .into_iter()
            .filter(|choice| held.clone_in(choice.id).is_some())
            .collect();
        Some((held, choices))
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

    /// Returns whether a switch's work on `workspace` still runs, cancelled or
    /// not: its worktree may go at any moment, and every file in it.
    pub(crate) fn switch_works(&self, workspace: WorkspaceId) -> bool {
        self.switch_tasks.contains_key(&workspace)
    }

    /// Takes in an attachment about to be stored in `workspace`'s worktree
    /// and tells `cx`. Returns whether it may be: not from a switch's start
    /// until its work ended, cancelled or not, as that work removes the
    /// worktree. One let in is counted until [`Self::store_ended`].
    pub(crate) fn admit_store(
        &mut self,
        workspace: WorkspaceId,
        cx: &mut Context<'_, Self>,
    ) -> bool {
        if self.switch_works(workspace) {
            return false;
        }
        *self.storing.entry(workspace).or_default() += 1;
        cx.notify();
        true
    }

    /// Ends what [`Self::admit_store`] let into `workspace`, stored or not,
    /// once the draft it was for holds it, and tells `cx`.
    pub(crate) fn store_ended(&mut self, workspace: WorkspaceId, cx: &mut Context<'_, Self>) {
        if let Some(count) = self.storing.get_mut(&workspace) {
            *count -= 1;
            if *count == 0 {
                self.storing.remove(&workspace);
            }
        }
        cx.notify();
    }

    /// Whether a file is in `workspace`'s worktree for one of its draft tabs,
    /// which would lose it when they move, or on its way there. Links,
    /// Sessions and terminals are no file.
    fn drafts_hold_files(&self, workspace: WorkspaceId) -> bool {
        let holds_file = |message: &Message| {
            !message.tray.is_empty()
                || message
                    .tokens
                    .iter()
                    .any(|token| !token.attachment.kind.is_reference())
        };
        self.storing.contains_key(&workspace)
            || self
                .chat
                .workspaces
                .get(&workspace)
                .into_iter()
                .flat_map(|tabs| &tabs.drafts)
                .map(|draft| TabKey::Draft(*draft))
                .any(|tab| {
                    let draft = self.chat.drafts.get(&tab).map(|draft| &draft.message);
                    let refused = self.chat.given_back.get(&tab).map(|(message, _)| message);
                    draft.into_iter().chain(refused).any(holds_file)
                })
    }

    /// What the composer's Environment button shows for `workspace`: `None`
    /// unless the app has several Environments and the Workspace is
    /// untouched. It is held while any draft tab holds a file or has one on
    /// its way into the first Workspace.
    pub(crate) fn environment_picker(&self, workspace: WorkspaceId) -> Option<PickerFacts> {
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
            self.drafts_hold_files(workspace),
            self.switching.get(&workspace),
        )
    }

    /// Moves `workspace` to Environment `to`, notifying through `cx`: the Workspace is made there
    /// from the same request, the Project cloned first when it isn't there,
    /// and the empty one removed. The draft stays with the new Workspace.
    /// A failure leaves the first as it was and says why in the composer, as
    /// does asking again while a cancelled switch's work still holds it. A
    /// Workspace whose drafts hold a file, or have one on its way, stays too.
    pub(crate) fn switch_environment(
        &mut self,
        workspace: WorkspaceId,
        to: EnvironmentId,
        cx: &mut Context<'_, Self>,
    ) {
        let from = self.key(workspace);
        if from.env == to
            || self
                .switching
                .get(&workspace)
                .is_some_and(|switching| switching.error.is_none())
        {
            return;
        }
        if self.switch_works(workspace) {
            let machine = environment_name(&self.environments, to);
            self.fail(workspace, &machine, words::CANCEL_FINISHING.get(), cx);
            return;
        }
        let Some(summary) = self.store().workspace(workspace).cloned() else {
            return;
        };
        if !self.is_untouched(workspace) || self.drafts_hold_files(workspace) {
            return;
        }
        let machine = environment_name(&self.environments, to);
        let (Some(from_client), Some(to_client), Some(place), Some(io)) = (
            self.client_for(from.env).cloned(),
            self.client_for(to).cloned(),
            self.place(summary.project, to),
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
        let (mut new, issue) = self
            .sources
            .get(&workspace)
            .cloned()
            .unwrap_or_else(|| (rebuilt(&summary), None));
        new.id = None;
        self.switching.insert(
            workspace,
            Switching {
                to: Some(to),
                to_name: machine.clone(),
                cloning: place.clones(),
                ..Switching::default()
            },
        );
        cx.notify();
        let cancelled = Arc::new(AtomicBool::new(false));
        let remake = Remake {
            from: from_client,
            to: to_client,
            workspace,
            place,
            new,
            issue,
            cancelled: Arc::clone(&cancelled),
        };
        let made = io.run(remake.run());
        let task = cx.spawn(async move |this, cx| {
            let made = made
                .await
                .unwrap_or(Err(AcrossError::Client(ClientError::Disconnected)));
            let _gone = this.update(cx, |app, cx| app.switched(workspace, to, made, cx));
        });
        self.switch_tasks.insert(workspace, (task, cancelled));
    }

    /// The Workspace a switch made again in place of `workspace`, once it
    /// has: the views that showed `workspace` follow it there.
    pub(crate) fn successor(&self, workspace: WorkspaceId) -> Option<WorkspaceId> {
        self.successors.get(&workspace).copied()
    }

    /// Cancels a switch, or dismisses the one that failed. A running one's
    /// work is told to stop before it makes the Workspace again; its result
    /// is still taken, as it may have begun that already.
    pub(crate) fn cancel_switch(&mut self, workspace: WorkspaceId, cx: &mut Context<'_, Self>) {
        if let Some((_, cancelled)) = self.switch_tasks.get(&workspace) {
            cancelled.store(true, Ordering::Release);
        }
        if self.switching.remove(&workspace).is_some() {
            cx.notify();
        }
    }

    /// The work ended with `made`: the Workspace is on `to`, or it stays and
    /// the composer says why, telling `cx`. A cancelled switch that made nothing ends quietly. The
    /// draft, its text and its model, move to the new Workspace's tabs.
    pub(crate) fn switched(
        &mut self,
        workspace: WorkspaceId,
        to: EnvironmentId,
        made: Result<Option<WorkspaceSummary>, AcrossError>,
        cx: &mut Context<'_, Self>,
    ) {
        let cancelled = self
            .switch_tasks
            .remove(&workspace)
            .is_some_and(|(_, cancelled)| cancelled.load(Ordering::Acquire));
        let machine = environment_name(&self.environments, to);
        let summary = match made {
            Ok(Some(summary)) => summary,
            Err(error) if !cancelled => {
                self.fail(workspace, &machine, &why(&error, &machine), cx);
                return;
            }
            Ok(None) | Err(_) => {
                if self.switching.remove(&workspace).is_some() {
                    cx.notify();
                }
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
        switching.error = Some(ensemblr_lang::join_sentences(&[
            &words::failed(machine),
            reason,
        ]));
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

#[cfg(test)]
mod tests {
    use ensemblr_client::WorkspacesEvent;
    use ensemblr_core::EnvironmentId;

    use super::*;
    use crate::model::sidebar::{self, Row};
    use crate::model::workspaces::testing::{project, project_id, workspace, workspace_id};
    use crate::state::environments::Slot;
    use crate::state::layout::SavedLayout;

    fn env(n: u128) -> EnvironmentId {
        EnvironmentId::from_uuid(uuid::Uuid::from_u128(n))
    }

    #[test]
    fn clones_of_one_origin_are_one_header_with_both_environments_workspaces() {
        let app = AppState::two_environments();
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
        let mut app = AppState::two_environments();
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
        let mut app = AppState::two_environments();
        app.fold(Feed::Event(WorkspacesEvent::Disconnected));
        assert_eq!(app.store().workspaces().count(), 2);
        assert_eq!(app.projects(&SavedLayout::default()).len(), 2);
        assert_eq!(app.connection(), crate::model::Connection::Ready);
    }

    #[test]
    fn a_disconnected_copy_gives_way_to_a_connected_clone() {
        let mut app = AppState::two_environments();
        let theirs = app.store().project(project_id(101)).cloned().unwrap();
        let alone = app.store().project(project_id(102)).cloned().unwrap();
        assert_eq!(app.connected_copy(project_id(101)), Some(project_id(101)));
        app.fold_into(Slot::Other(0), Feed::Event(WorkspacesEvent::Disconnected));
        assert_eq!(app.connected_copy(project_id(101)), Some(project_id(1)));
        assert_eq!(app.connected_copy(project_id(102)), None);
        app.fold_into(
            Slot::Other(0),
            Feed::Event(WorkspacesEvent::Resubscribed {
                projects: vec![theirs, alone],
                workspaces: Vec::new(),
                sessions: Vec::new(),
                harnesses: Vec::new(),
            }),
        );
        assert_eq!(app.connected_copy(project_id(101)), Some(project_id(101)));
    }

    #[gpui::test]
    fn removing_a_connected_environment_clears_its_rows_and_selection(
        cx: &mut gpui::TestAppContext,
    ) {
        use gpui::AppContext as _;
        let app = cx.new(|_| AppState::two_environments());
        app.update(cx, |app, cx| {
            app.select(workspace_id(101), cx);
            assert_eq!(app.selected(), Some(workspace_id(101)));
            app.remove_environment(0, cx);
            assert_eq!(app.store().workspaces().count(), 1);
            assert_eq!(app.selected(), None);
        });
    }

    /// A switch cancelled after its work had begun making the Workspace again
    /// still moves the Workspace.
    #[gpui::test]
    fn a_cancelled_switch_still_takes_the_workspace_its_work_made(cx: &mut gpui::TestAppContext) {
        use gpui::AppContext as _;
        let app = cx.new(|_| AppState::two_environments());
        app.update(cx, |app, cx| {
            let (mine, cancelled) = (workspace_id(1), Arc::new(AtomicBool::new(false)));
            app.switch_tasks
                .insert(mine, (gpui::Task::ready(()), Arc::clone(&cancelled)));
            app.switching.insert(
                mine,
                Switching {
                    to: Some(env(2)),
                    cloning: true,
                    ..Switching::default()
                },
            );
            app.cancel_switch(mine, cx);
            assert!(
                cancelled.load(Ordering::Acquire),
                "the work is told to stop"
            );
            assert!(
                app.switch_tasks.contains_key(&mine),
                "its result is awaited"
            );
            app.switch_environment(mine, env(2), cx);
            let refused = app.switching.get(&mine).and_then(|s| s.error.as_deref());
            assert!(
                refused.is_some_and(|error| error.ends_with(words::CANCEL_FINISHING.get())),
                "no second switch starts while the first one's work runs, and the composer says why"
            );
            let made = Ok(Some(workspace(103, 101, "mine")));
            app.switched(mine, env(2), made, cx);
            assert_eq!(app.successor(mine), Some(workspace_id(103)));
        });
    }

    #[test]
    fn a_change_in_one_environment_reaches_the_merged_store() {
        let mut app = AppState::two_environments();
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
        let mut app = AppState::two_environments();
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

    /// The Move's source keeps an archived copy, its Session as it was.
    #[test]
    fn a_session_closed_after_a_move_stays_closed_whatever_the_source_copy_says() {
        use ensemblr_client::{SessionState, SessionSummary};
        use ensemblr_core::{HarnessId, SessionId};
        let session = |state| {
            let id = SessionId::from_uuid(uuid::Uuid::from_u128(7));
            SessionSummary::new(id, workspace_id(1), HarnessId::ClaudeCode, None, state)
        };
        let states = |app: &AppState| -> Vec<SessionState> {
            app.store().sessions.values().map(|s| s.state).collect()
        };
        let source = Slot::Other(0);
        let mut left = workspace(1, 101, "moved");
        left.lifecycle = ensemblr_core::Lifecycle::Archived;
        let mut app = AppState::two_environments();
        app.fold_into(
            source,
            Feed::Event(WorkspacesEvent::WorkspaceChanged(left.clone())),
        );
        app.fold(Feed::Event(WorkspacesEvent::SessionsChanged(vec![
            session(SessionState::Closed),
        ])));
        app.fold_into(
            source,
            Feed::Event(WorkspacesEvent::SessionsChanged(vec![session(
                SessionState::Idle,
            )])),
        );
        assert_eq!(states(&app), [SessionState::Closed], "folded in place");
        app.fold_into(source, Feed::Event(WorkspacesEvent::Disconnected));
        app.fold_into(
            source,
            Feed::Event(WorkspacesEvent::Resubscribed {
                projects: vec![project(101, "r")],
                workspaces: vec![left],
                sessions: vec![session(SessionState::Idle)],
                harnesses: Vec::new(),
            }),
        );
        assert_eq!(states(&app), [SessionState::Closed], "merged again");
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

    /// A Workspace made from a Linear issue is made again on the other
    /// Machine through the account that Machine holds for it.
    #[gpui::test]
    fn a_switch_names_the_issue_through_the_targets_account(cx: &mut gpui::TestAppContext) {
        use crate::state::fake_daemon::{FakeDaemon, done, overview, subscribed, wait_until};
        use crate::ui::create_from::testing::linear_issue;
        use ensemblr_client::{Client, NewWorkspace};
        use ensemblr_core::integrations::LinearAccountId;
        use serde_json::json;

        FakeDaemon::allow(cx);
        let fake = FakeDaemon::start(|request| match request["type"].as_str() {
            Some("subscribe_workspaces") => {
                subscribed(&json!([project(1, "r")]), &json!([workspace(1, 1, "mine")]))
            }
            Some("create_workspace") => json!({"ok": {"type": "workspace",
                "summary": workspace(201, 101, "made"), "notices": []}}),
            _ if request["integrations"] == "overview" => overview(&[(9, "org-acme")], &[]),
            _ => done(),
        });
        let runtime = crate::runtime::start().expect("the runtime starts");
        let io = crate::runtime::Io::new(runtime.handle().clone());
        let client = runtime
            .block_on(Client::connect(fake.socket(), "switch tests"))
            .expect("the fake answers");
        let state = AppState::two_environments()
            .with_io(&io)
            .with_environment_client(env(1), client.clone())
            .with_environment_client(env(2), client);
        let app = gpui::AppContext::new(cx, |_| state);
        let theirs = LinearAccountId::from_uuid(uuid::Uuid::from_u128(5));
        let issue = linear_issue(40, ("org-acme", "Acme"), None, (project_id(1), 5));
        app.update(cx, |app, cx| {
            let new = NewWorkspace {
                id: None,
                project: project_id(1),
                source: SourceRequest::LinearIssue {
                    account: theirs,
                    issue: ensemblr_core::integrations::LinearIssueId::new("org-acme-issue-40"),
                },
                base: None,
                name: None,
                prompt: None,
            };
            app.remember_made(workspace_id(1), (env(1), new), Some(issue), cx);
            app.switch_environment(workspace_id(1), env(2), cx);
        });

        wait_until(cx, |_| !fake.requests("create_workspace").is_empty());
        let asked = &fake.requests("create_workspace")[0];
        assert_eq!(asked["project"], json!(project_id(101)));
        assert_eq!(
            asked["source"]["account"],
            "00000000-0000-0000-0000-000000000009"
        );
    }

    /// A Workspace the Issues view made from an assigned issue is made again
    /// as one.
    #[gpui::test]
    fn a_switch_keeps_what_the_first_create_asked_of_an_assigned_issue(
        cx: &mut gpui::TestAppContext,
    ) {
        use crate::state::fake_daemon::{FakeDaemon, done, subscribed, wait_until};
        use ensemblr_client::{Client, NewWorkspace};
        use ensemblr_core::integrations::TrackerKey;
        use serde_json::json;

        FakeDaemon::allow(cx);
        let fake = FakeDaemon::start(|request| match request["type"].as_str() {
            Some("subscribe_workspaces") => {
                subscribed(&json!([project(1, "r")]), &json!([workspace(1, 1, "mine")]))
            }
            Some("create_workspace") => json!({"ok": {"type": "workspace",
                "summary": workspace(201, 101, "made"), "notices": []}}),
            _ => done(),
        });
        let runtime = crate::runtime::start().expect("the runtime starts");
        let io = crate::runtime::Io::new(runtime.handle().clone());
        let client = runtime
            .block_on(Client::connect(fake.socket(), "switch tests"))
            .expect("the fake answers");
        let state = AppState::two_environments()
            .with_io(&io)
            .with_environment_client(env(1), client.clone())
            .with_environment_client(env(2), client);
        let app = gpui::AppContext::new(cx, |_| state);
        let mut issue = crate::ui::create_from::testing::long_backlog().remove(0);
        issue.key = TrackerKey::Github {
            repo: "o/r".to_owned(),
            number: 42,
        };
        app.update(cx, |app, cx| {
            let new = NewWorkspace {
                id: None,
                project: project_id(1),
                source: SourceRequest::Issue {
                    repo: Some("o/r".to_owned()),
                    number: 42,
                    assigned_ok: true,
                    id: Some("node-42".to_owned()),
                },
                base: None,
                name: None,
                prompt: None,
            };
            app.remember_made(workspace_id(1), (env(1), new), Some(issue), cx);
            app.switch_environment(workspace_id(1), env(2), cx);
        });

        wait_until(cx, |_| !fake.requests("create_workspace").is_empty());
        let asked = &fake.requests("create_workspace")[0];
        assert_eq!(asked["source"]["assigned_ok"], json!(true));
        assert_eq!(asked["source"]["id"], json!("node-42"));
    }

    /// A target that isn't signed in to the issue's account is found before
    /// anything is cloned to it.
    #[gpui::test]
    fn a_switch_to_a_machine_not_signed_in_clones_nothing(cx: &mut gpui::TestAppContext) {
        use crate::state::fake_daemon::cloning::{Clones, tower, with_tower};
        use crate::state::fake_daemon::{FakeDaemon, done, wait_until};
        use crate::ui::create_from::testing::linear_issue;
        use ensemblr_client::{Client, NewWorkspace};
        use ensemblr_core::integrations::LinearAccountId;

        let fake = tower(Clones::default());
        let own = FakeDaemon::start(|_| done());
        let (state, runtime) = with_tower(AppState::two_environments(), &fake, cx);
        let client = runtime
            .block_on(Client::connect(own.socket(), "switch tests"))
            .expect("the fake answers");
        let state = state.with_environment_client(env(1), client);
        let app = gpui::AppContext::new(cx, |_| state);
        let issue = linear_issue(40, ("org-other", "Other"), None, (project_id(1), 5));
        app.update(cx, |app, cx| {
            let new = NewWorkspace {
                id: None,
                project: project_id(1),
                source: SourceRequest::LinearIssue {
                    account: LinearAccountId::from_uuid(uuid::Uuid::from_u128(5)),
                    issue: ensemblr_core::integrations::LinearIssueId::new("other-issue-40"),
                },
                base: None,
                name: None,
                prompt: None,
            };
            app.remember_made(workspace_id(1), (env(1), new), Some(issue), cx);
            app.switch_environment(workspace_id(1), env(3), cx);
        });

        wait_until(cx, |cx| {
            cx.run_until_parked();
            app.read_with(cx, |app, _| {
                app.switching
                    .get(&workspace_id(1))
                    .is_some_and(|switching| switching.error.is_some())
            })
        });
        assert_eq!(
            fake.requests("clone_project"),
            Vec::<serde_json::Value>::new()
        );
    }
}
