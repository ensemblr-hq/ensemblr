//! Every summary the daemon sends (ADR 0108: the sidebar, the Board and
//! the tray read only these): Projects, Workspaces, Sessions and
//! Harnesses, folded from the summaries subscription, with a revision that
//! changes whenever anything does, so views recompute only then (phase 7,
//! Builder B folds the feeds; the reads below are frozen).

use std::collections::BTreeMap;

use ensemblr_client::{
    AutomationHost, AutomationList, HarnessInfo, ProjectInfo, SessionState, SessionSummary,
    WorkspaceSummary, WorkspacesEvent,
};
use ensemblr_core::activity::Mark;
use ensemblr_core::{Lifecycle, ProjectId, SessionId, WorkspaceId};

/// The summaries, as the daemon last sent them.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Store {
    pub(crate) revision: u64,
    pub(crate) projects: BTreeMap<ProjectId, ProjectInfo>,
    pub(crate) workspaces: BTreeMap<WorkspaceId, WorkspaceSummary>,
    pub(crate) sessions: BTreeMap<SessionId, SessionSummary>,
    pub(crate) harnesses: Vec<HarnessInfo>,
    /// Each Project's automations, as the daemon last pushed them; a
    /// Project's list is absent until one of its automations changes.
    pub(crate) automations: BTreeMap<ProjectId, AutomationList>,
    /// Who runs automations, as this Environment last said (ADR 0276);
    /// absent until it answers. A merged Store holds none.
    pub(crate) automation_host: Option<AutomationHost>,
    /// How many times the subscription started over, across the Stores
    /// merged here: a view that read something the daemon pushes while it
    /// was away reads it again when this moves.
    pub(crate) resubscriptions: u64,
    /// Changes whenever something the automation pages and notices read does:
    /// a list, a host, a Project, the set of Workspaces, or a pickup Session
    /// starting or stopping work. A streamed line never moves it.
    pub(crate) automations_revision: u64,
}

impl Store {
    /// Changes whenever anything in the store does.
    pub(crate) const fn revision(&self) -> u64 {
        self.revision
    }

    /// Every Project, by id.
    pub(crate) fn projects(&self) -> impl Iterator<Item = &ProjectInfo> {
        self.projects.values()
    }

    /// A Project.
    pub(crate) fn project(&self, project: ProjectId) -> Option<&ProjectInfo> {
        self.projects.get(&project)
    }

    /// Every Workspace, live and archived, by id: by creation, since ids
    /// are UUID v7.
    pub(crate) fn workspaces(&self) -> impl Iterator<Item = &WorkspaceSummary> {
        self.workspaces.values()
    }

    /// A Workspace.
    pub(crate) fn workspace(&self, workspace: WorkspaceId) -> Option<&WorkspaceSummary> {
        self.workspaces.get(&workspace)
    }

    /// `workspace`'s Sessions, by id.
    pub(crate) fn sessions_of(
        &self,
        workspace: WorkspaceId,
    ) -> impl Iterator<Item = &SessionSummary> {
        self.sessions
            .values()
            .filter(move |session| session.workspace == workspace)
    }

    /// `project`'s active pickups on this Environment, counted as its daemon
    /// does: the Sessions a pickup of it started, in a live Workspace, that
    /// are starting, running or waiting for the user or for a Continue at
    /// reset. The number in an [`AutomationList`] is right only as of when the
    /// list was built, so a row counts from here.
    pub(crate) fn active_pickups(&self, project: ProjectId) -> usize {
        self.sessions
            .values()
            .filter(|session| self.pickup_at_work(session) == Some(project))
            .count()
    }

    /// The Project whose pickup `session` counts as at work, when it counts:
    /// see [`Self::active_pickups`].
    fn pickup_at_work(&self, session: &SessionSummary) -> Option<ProjectId> {
        let by = session.started_by_automation.filter(|by| by.pickup)?;
        let at_work = session.continue_at.is_some()
            || session.state.in_turn()
            || session.state == SessionState::AwaitingPlanReview;
        let live = self
            .workspace(session.workspace)
            .is_some_and(|workspace| workspace.lifecycle == Lifecycle::Live);
        (at_work && live).then_some(by.project)
    }

    /// How many times the subscription started over.
    pub(crate) const fn resubscriptions(&self) -> u64 {
        self.resubscriptions
    }

    /// `project`'s automations, as the daemon last pushed them.
    pub(crate) fn automations(&self, project: ProjectId) -> Option<&AutomationList> {
        self.automations.get(&project)
    }

    /// Every Harness, as the daemon last probed it.
    pub(crate) fn harnesses(&self) -> &[HarnessInfo] {
        &self.harnesses
    }

    /// How many Sessions run a turn or wait for the user: what "Stop all
    /// agents and quit" would stop.
    pub(crate) fn running_sessions(&self) -> u32 {
        let running = self
            .sessions
            .values()
            .filter(|session| session.state.in_turn());
        u32::try_from(running.count()).unwrap_or(u32::MAX)
    }

    /// Whether one of `workspace`'s agents runs a turn or waits for the
    /// user inside one: nothing merges under it.
    pub(crate) fn turns_running(&self, workspace: WorkspaceId) -> bool {
        self.sessions_of(workspace)
            .any(|session| session.state.in_turn())
    }
}

/// Which of `stores` the merged Store shows `workspace` and its Sessions
/// from: the first whose copy is live, else the first that lists it, as
/// `Environments::holding` sends its requests. Ids are UUID v7, so one
/// Store lists it, except after a Move: its source keeps an archived copy,
/// and the Sessions in it as they were, under the same ids.
pub(crate) fn holder<'a>(
    stores: impl IntoIterator<Item = &'a Store>,
    workspace: WorkspaceId,
) -> Option<usize> {
    let mut first = None;
    for (at, store) in stores.into_iter().enumerate() {
        match store.workspace(workspace) {
            Some(summary) if summary.lifecycle == Lifecycle::Live => return Some(at),
            Some(_) => {
                first.get_or_insert(at);
            }
            None => {}
        }
    }
    first
}

/// Everything at once, as a subscription starts from.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Everything {
    /// Every Project.
    pub(crate) projects: Vec<ProjectInfo>,
    /// Every Workspace, live and archived.
    pub(crate) workspaces: Vec<WorkspaceSummary>,
    /// Every Session.
    pub(crate) sessions: Vec<SessionSummary>,
    /// Every Harness.
    pub(crate) harnesses: Vec<HarnessInfo>,
}

/// What one change did to the store, so a view redoes only what it must.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Changed {
    /// Nothing: the store holds that already.
    Nothing,
    /// One Workspace's summary changed in place: its row and card, and
    /// nothing around them.
    Workspace(WorkspaceId),
    /// Something rows and cards are made of changed: one added, removed,
    /// renamed, moved, pinned or archived, or a Project.
    Structure,
    /// Sessions or Harnesses: the footer and the counts.
    Other,
    /// One Project's automations: the open Automations section, and
    /// nothing else.
    Automations(ProjectId),
}

impl Store {
    /// The summaries of `stores` together, at `revision`: each Project of
    /// each, each Workspace and Session from the Store that [`holder`]
    /// picks for its Workspace, and the Harnesses of the first (the own
    /// Environment's).
    pub(crate) fn merged<'a>(stores: impl IntoIterator<Item = &'a Self>, revision: u64) -> Self {
        let stores: Vec<&Self> = stores.into_iter().collect();
        let shown_by = |at: usize, workspace| {
            holder(stores.iter().copied(), workspace).is_none_or(|held| held == at)
        };
        let mut merged = Self {
            revision,
            ..Self::default()
        };
        for (at, store) in stores.iter().enumerate() {
            merged.projects.extend(store.projects.clone());
            merged.automations.extend(store.automations.clone());
            merged.resubscriptions += store.resubscriptions;
            merged.workspaces.extend(
                store
                    .workspaces
                    .iter()
                    .filter(|(id, _)| shown_by(at, **id))
                    .map(|(id, summary)| (*id, summary.clone())),
            );
            merged.sessions.extend(
                store
                    .sessions
                    .iter()
                    .filter(|(_, summary)| shown_by(at, summary.workspace))
                    .map(|(id, summary)| (*id, summary.clone())),
            );
            if at == 0 {
                merged.harnesses.clone_from(&store.harnesses);
            }
        }
        merged
    }

    /// Holds `everything` instead of what it held, and forgets every
    /// Project's pushed automations: a push may have been missed while the
    /// subscription was down, so the next one must count as new.
    ///
    /// # Arguments
    ///
    /// * `everything` - What the daemon now says exists.
    ///
    /// # Returns
    ///
    /// What changed, for the views to redo.
    pub(crate) fn reset(&mut self, everything: Everything) -> Changed {
        let next = Self {
            revision: self.revision,
            projects: everything
                .projects
                .into_iter()
                .map(|project| (project.id, project))
                .collect(),
            workspaces: everything
                .workspaces
                .into_iter()
                .map(|workspace| (workspace.id, workspace))
                .collect(),
            sessions: everything
                .sessions
                .into_iter()
                .map(|session| (session.id, session))
                .collect(),
            harnesses: everything.harnesses,
            automations: BTreeMap::new(),
            automation_host: None,
            resubscriptions: self.resubscriptions,
            automations_revision: self.automations_revision,
        };
        if next == *self {
            return Changed::Nothing;
        }
        *self = Self {
            revision: self.revision + 1,
            automations_revision: self.automations_revision + 1,
            ..next
        };
        Changed::Structure
    }

    /// Folds one event of the summaries subscription in. A dropped
    /// connection changes nothing here: the store keeps what it last knew
    /// until the subscription starts over.
    ///
    /// # Arguments
    ///
    /// * `event` - The event to fold in.
    ///
    /// # Returns
    ///
    /// What changed, for the views to redo.
    pub(crate) fn apply(&mut self, event: WorkspacesEvent) -> Changed {
        let changed = match event {
            WorkspacesEvent::ProjectChanged(project) => {
                if self.projects.get(&project.id) == Some(&project) {
                    Changed::Nothing
                } else {
                    self.projects.insert(project.id, project);
                    Changed::Structure
                }
            }
            WorkspacesEvent::ProjectRemoved(project) => {
                if self.projects.remove(&project).is_some() {
                    Changed::Structure
                } else {
                    Changed::Nothing
                }
            }
            WorkspacesEvent::WorkspaceChanged(summary) => self.workspace_changed(summary),
            WorkspacesEvent::WorkspaceRemoved(workspace) => {
                if self.workspaces.remove(&workspace).is_some() {
                    Changed::Structure
                } else {
                    Changed::Nothing
                }
            }
            WorkspacesEvent::SessionsChanged(sessions) => self.sessions_changed(sessions),
            WorkspacesEvent::HarnessesChanged(harnesses) => {
                if self.harnesses == harnesses {
                    Changed::Nothing
                } else {
                    self.harnesses = harnesses;
                    Changed::Other
                }
            }
            WorkspacesEvent::AutomationsChanged(list) => self.automations_changed(list),
            WorkspacesEvent::AutomationHostChanged(host) => self.automation_host_changed(*host),
            WorkspacesEvent::FleetChanged | WorkspacesEvent::Disconnected => Changed::Nothing,
            WorkspacesEvent::Resubscribed {
                projects,
                workspaces,
                sessions,
                harnesses,
            } => {
                let changed = self.reset(Everything {
                    projects,
                    workspaces,
                    sessions,
                    harnesses,
                });
                self.resubscriptions += 1;
                if changed == Changed::Nothing {
                    self.revision += 1;
                    return Changed::Other;
                }
                return changed;
            }
        };
        if changed != Changed::Nothing {
            self.revision += 1;
        }
        if changed == Changed::Structure {
            self.automations_revision += 1;
        }
        changed
    }

    /// The new summaries of `sessions`. One that a pickup started and that
    /// starts or stops being at work changes what the automations show.
    fn sessions_changed(&mut self, sessions: Vec<SessionSummary>) -> Changed {
        let mut changed = Changed::Nothing;
        for session in sessions {
            let old = self.sessions.get(&session.id);
            if old == Some(&session) {
                continue;
            }
            let before = old.and_then(|old| self.pickup_at_work(old));
            if before != self.pickup_at_work(&session) {
                self.automations_revision += 1;
            }
            self.sessions.insert(session.id, session);
            changed = Changed::Other;
        }
        changed
    }

    /// The Environment's new word of who runs automations.
    fn automation_host_changed(&mut self, host: AutomationHost) -> Changed {
        if self.automation_host.as_ref() == Some(&host) {
            return Changed::Nothing;
        }
        self.automation_host = Some(host);
        self.automations_revision += 1;
        Changed::Other
    }

    /// One Project's new automations, kept for the views that show them.
    fn automations_changed(&mut self, list: AutomationList) -> Changed {
        let project = list.project;
        if self.automations.get(&project) == Some(&list) {
            return Changed::Nothing;
        }
        self.automations.insert(project, list);
        self.automations_revision += 1;
        Changed::Automations(project)
    }

    /// One Workspace's new summary: in place when only what its row shows
    /// inside itself changed (its mark, last line, unread, stats).
    fn workspace_changed(&mut self, summary: WorkspaceSummary) -> Changed {
        let changed = match self.workspaces.get(&summary.id) {
            Some(old) if *old == summary => return Changed::Nothing,
            Some(old) if same_place(old, &summary) => Changed::Workspace(summary.id),
            _ => Changed::Structure,
        };
        self.workspaces.insert(summary.id, summary);
        changed
    }

    /// The live Workspaces, by id.
    pub(crate) fn live(&self) -> impl Iterator<Item = &WorkspaceSummary> {
        self.workspaces
            .values()
            .filter(|workspace| workspace.lifecycle == Lifecycle::Live)
    }

    /// The live Workspaces that wait for the user, by id.
    pub(crate) fn needing_you(&self) -> impl Iterator<Item = &WorkspaceSummary> {
        self.live()
            .filter(|workspace| matches!(workspace.activity.mark, Mark::NeedsYou { .. }))
    }

    /// How many live Workspaces wait for the user.
    pub(crate) fn needs_you(&self) -> u32 {
        u32::try_from(self.needing_you().count()).unwrap_or(u32::MAX)
    }
}

/// Whether `one` and `two` sit in the same place in every list: the same
/// Project, name, pin, lifecycle, column and rank, so only the inside of
/// their row and card differs.
fn same_place(one: &WorkspaceSummary, two: &WorkspaceSummary) -> bool {
    one.project == two.project
        && one.name == two.name
        && one.branch == two.branch
        && one.pinned == two.pinned
        && one.lifecycle == two.lifecycle
        && one.column == two.column
        && one.rank == two.rank
}

/// Summaries with fixed ids and literal paths, for the model's tests and
/// the snapshots' fixtures (phase 7 §4.2 rule 4).
#[cfg(any(test, feature = "ui-snapshots"))]
#[expect(clippy::unwrap_used, reason = "literal snapshot fixtures are valid")]
pub(crate) mod testing {
    use std::path::PathBuf;

    #[cfg(test)]
    use ensemblr_client::WorktreeSummary;
    use ensemblr_client::{ProjectInfo, WorkspaceSummary};
    use ensemblr_core::{BranchName, ProjectId, ProjectName, WorkspaceId, WorkspaceName};
    #[cfg(test)]
    use ensemblr_core::{WorktreeId, WorktreeName, WorktreeState};

    /// Child worktree `id`, named `name`, in `state`, with nothing in it yet.
    #[cfg(test)]
    pub(crate) fn child_worktree(
        id: WorktreeId,
        name: &str,
        state: WorktreeState,
    ) -> WorktreeSummary {
        WorktreeSummary {
            id,
            name: WorktreeName::new(name).unwrap(),
            branch: BranchName::new(format!("you/alpha--{name}")).unwrap(),
            state,
            ahead: None,
            behind: None,
            dirty: None,
            sessions: 0,
            working: 0,
            path: None,
        }
    }

    /// The Project numbered `n`.
    pub(crate) fn project_id(n: u128) -> ProjectId {
        ProjectId::from_uuid(uuid::Uuid::from_u128(
            0x0192_0000_0000_7000_8000_0000_0000_0000 + n,
        ))
    }

    /// The Workspace numbered `n`: ids sort by `n`, as creation does.
    pub(crate) fn workspace_id(n: u128) -> WorkspaceId {
        WorkspaceId::from_uuid(uuid::Uuid::from_u128(
            0x0193_0000_0000_7000_8000_0000_0000_0000 + n,
        ))
    }

    /// Project `n`, called `name`.
    pub(crate) fn project(n: u128, name: &str) -> ProjectInfo {
        ProjectInfo {
            id: project_id(n),
            name: ProjectName::new(name).unwrap(),
            remote: Some(format!("you/{name}")),
            path: PathBuf::from(format!("/home/you/code/{name}")),
            cloned: false,
            origin: None,
            origin_url: None,
            forge: None,
        }
    }

    /// Workspace `n` of Project `project`, called `name`, idle, In
    /// progress, never moved. Returns its summary.
    pub(crate) fn workspace(n: u128, project: u128, name: &str) -> WorkspaceSummary {
        let slug: String = name
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() {
                    c.to_ascii_lowercase()
                } else {
                    '-'
                }
            })
            .collect();
        ensemblr_client::testing::workspace_summary(
            workspace_id(n),
            project_id(project),
            WorkspaceName::new(name).unwrap(),
            BranchName::new(format!("you/{slug}")).unwrap(),
        )
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_client::WorkspacesEvent;
    use ensemblr_core::activity::{Activity, Mark, NeedsYou};

    use ensemblr_client::AutomationList;

    use super::testing::{project, project_id, workspace, workspace_id};
    use super::{Changed, Everything, Store};

    fn store() -> Store {
        let mut store = Store::default();
        store.reset(Everything {
            projects: vec![project(1, "ensemblr")],
            workspaces: vec![
                workspace(1, 1, "Sidebar rows"),
                workspace(2, 1, "Board drag"),
            ],
            ..Everything::default()
        });
        store
    }

    #[test]
    fn an_automations_push_is_kept_and_a_repeat_changes_nothing() {
        let mut store = store();
        let revision = store.revision();
        let list = AutomationList {
            project: project_id(1),
            automations: Vec::new(),
            busy: true,
            repository_unreadable: false,
            fetch_error: None,
            active_pickups: 0,
            links: Vec::new(),
            links_shown: [0; 32],
            repository: None,
        };

        let first = store.apply(WorkspacesEvent::AutomationsChanged(list.clone()));
        let again = store.apply(WorkspacesEvent::AutomationsChanged(list.clone()));

        assert_eq!(first, Changed::Automations(project_id(1)));
        assert_eq!(again, Changed::Nothing);
        assert_eq!(store.automations(project_id(1)), Some(&list));
        assert_eq!(store.revision(), revision + 1);
    }

    #[test]
    fn a_resubscription_forgets_the_pushed_automations() {
        let mut store = store();
        store.apply(WorkspacesEvent::AutomationsChanged(AutomationList {
            project: project_id(1),
            automations: Vec::new(),
            busy: false,
            repository_unreadable: false,
            fetch_error: None,
            active_pickups: 0,
            links: Vec::new(),
            links_shown: [0; 32],
            repository: None,
        }));
        store.apply(WorkspacesEvent::Resubscribed {
            projects: store.projects.values().cloned().collect(),
            workspaces: store.workspaces.values().cloned().collect(),
            sessions: Vec::new(),
            harnesses: Vec::new(),
        });
        assert_eq!(store.automations(project_id(1)), None);
    }

    #[test]
    fn active_pickups_are_the_pickup_sessions_still_at_work() {
        use ensemblr_client::{SessionState, SessionSummary};
        use ensemblr_core::{AutomationRef, HarnessId, SessionId};

        let mut store = store();
        let session = |n: u128, state: SessionState, pickup: bool| {
            let mut summary = SessionSummary::new(
                SessionId::from_uuid(uuid::Uuid::from_u128(n)),
                workspace_id(1),
                HarnessId::Fake,
                None,
                state,
            );
            summary.started_by_automation = Some(AutomationRef {
                project: project_id(1),
                automation: ensemblr_core::AutomationName::new("implement").unwrap(),
                run: ensemblr_core::AutomationRunId::from_uuid(uuid::Uuid::from_u128(1)),
                pickup,
            });
            summary
        };
        let armed = |n: u128, state: SessionState| {
            let mut summary = session(n, state, true);
            summary.continue_at = Some(ensemblr_client::ContinueAt {
                at: 1,
                by: ensemblr_core::ContinueBy::Afk,
            });
            summary
        };
        store.apply(WorkspacesEvent::SessionsChanged(vec![
            session(1, SessionState::Running, true),
            session(2, SessionState::AwaitingPlanReview, true),
            session(3, SessionState::Idle, true),
            session(4, SessionState::Running, false),
        ]));

        assert_eq!(store.active_pickups(project_id(1)), 2);
        assert_eq!(store.active_pickups(project_id(2)), 0);

        store.apply(WorkspacesEvent::SessionsChanged(vec![armed(
            5,
            SessionState::Idle,
        )]));
        assert_eq!(
            store.active_pickups(project_id(1)),
            3,
            "an armed one holds its place"
        );

        store.apply(WorkspacesEvent::SessionsChanged(vec![session(
            5,
            SessionState::Idle,
            true,
        )]));
        assert_eq!(store.active_pickups(project_id(1)), 2, "disarmed");

        store.apply(WorkspacesEvent::SessionsChanged(vec![session(
            5,
            SessionState::Running,
            true,
        )]));
        assert_eq!(store.active_pickups(project_id(1)), 3, "resumed");
    }

    #[test]
    fn the_automations_revision_moves_for_pickups_at_work_and_never_for_a_streamed_line() {
        use ensemblr_client::{SessionState, SessionSummary};
        use ensemblr_core::{AutomationRef, HarnessId, SessionId};

        let mut store = store();
        let session = |state: SessionState, last_line: &str, pickup: bool| {
            let mut summary = SessionSummary::new(
                SessionId::from_uuid(uuid::Uuid::from_u128(9)),
                workspace_id(1),
                HarnessId::Fake,
                None,
                state,
            );
            last_line.clone_into(&mut summary.last_line);
            summary.started_by_automation = Some(AutomationRef {
                project: project_id(1),
                automation: ensemblr_core::AutomationName::new("implement").unwrap(),
                run: ensemblr_core::AutomationRunId::from_uuid(uuid::Uuid::from_u128(1)),
                pickup,
            });
            summary
        };
        let mut moved_by = |session: SessionSummary| {
            let before = store.automations_revision;
            store.apply(WorkspacesEvent::SessionsChanged(vec![session]));
            store.automations_revision != before
        };

        assert!(
            moved_by(session(SessionState::Running, "a", true)),
            "started"
        );
        assert!(
            !moved_by(session(SessionState::Running, "b", true)),
            "a later line of the same turn"
        );
        assert!(moved_by(session(SessionState::Idle, "b", true)), "stopped");
        assert!(
            !moved_by(session(SessionState::Running, "b", false)),
            "a Session no pickup started"
        );
    }

    #[test]
    fn a_resubscription_is_counted_even_when_nothing_else_changed() {
        let mut store = store();
        let result = store.apply(WorkspacesEvent::Resubscribed {
            projects: store.projects.values().cloned().collect(),
            workspaces: store.workspaces.values().cloned().collect(),
            sessions: Vec::new(),
            harnesses: Vec::new(),
        });

        assert_ne!(result, Changed::Nothing);
        assert_eq!(store.resubscriptions(), 1);
    }

    #[test]
    fn a_new_last_line_changes_one_workspace_in_place() {
        let mut store = store();
        let revision = store.revision();
        let mut changed = workspace(1, 1, "Sidebar rows");
        changed.activity = Activity {
            mark: Mark::Working,
            last_line: Some("Reading model/sidebar.rs".to_owned()),
            ..Activity::default()
        };

        let result = store.apply(WorkspacesEvent::WorkspaceChanged(changed));

        assert_eq!(result, Changed::Workspace(workspace_id(1)));
        assert_eq!(store.revision(), revision + 1);
    }

    #[test]
    fn a_rename_or_a_new_workspace_changes_the_structure() {
        let mut store = store();
        assert_eq!(
            store.apply(WorkspacesEvent::WorkspaceChanged(workspace(
                1, 1, "Renamed"
            ))),
            Changed::Structure
        );
        assert_eq!(
            store.apply(WorkspacesEvent::WorkspaceChanged(workspace(3, 1, "Third"))),
            Changed::Structure
        );
        assert_eq!(
            store.apply(WorkspacesEvent::WorkspaceRemoved(workspace_id(2))),
            Changed::Structure
        );
        assert_eq!(store.workspaces().count(), 2);
    }

    #[test]
    fn the_same_summary_again_changes_nothing() {
        let mut store = store();
        let revision = store.revision();
        assert_eq!(
            store.apply(WorkspacesEvent::WorkspaceChanged(workspace(
                1,
                1,
                "Sidebar rows"
            ))),
            Changed::Nothing
        );
        assert_eq!(store.apply(WorkspacesEvent::Disconnected), Changed::Nothing);
        assert_eq!(store.revision(), revision);
    }

    #[test]
    fn resubscribing_starts_over_from_what_the_daemon_has_now() {
        let mut store = store();

        let result = store.apply(WorkspacesEvent::Resubscribed {
            projects: vec![project(1, "ensemblr")],
            workspaces: vec![workspace(2, 1, "Board drag")],
            sessions: Vec::new(),
            harnesses: Vec::new(),
        });

        assert_eq!(result, Changed::Structure);
        assert!(store.workspace(workspace_id(1)).is_none());
    }

    #[test]
    fn needs_you_counts_live_workspaces_that_wait() {
        let mut store = store();
        let mut waiting = workspace(2, 1, "Board drag");
        waiting.activity.mark = Mark::NeedsYou {
            why: NeedsYou::Question,
        };
        store.apply(WorkspacesEvent::WorkspaceChanged(waiting));
        assert_eq!(store.needs_you(), 1);
    }

    #[test]
    fn a_workspace_s_turns_run_while_one_of_its_sessions_is_inside_one() {
        use ensemblr_client::{SessionState, SessionSummary};
        use ensemblr_core::{HarnessId, SessionId};

        let session = |n: u128, workspace: u128, state| {
            SessionSummary::new(
                SessionId::from_uuid(uuid::Uuid::from_u128(n)),
                workspace_id(workspace),
                HarnessId::ClaudeCode,
                None,
                state,
            )
        };
        let mut store = store();
        store.apply(WorkspacesEvent::SessionsChanged(vec![
            session(1, 1, SessionState::Idle),
            session(2, 1, SessionState::AwaitingPlanReview),
            session(3, 2, SessionState::AwaitingApproval),
        ]));
        assert!(!store.turns_running(workspace_id(1)));
        assert!(store.turns_running(workspace_id(2)));
        assert_eq!(store.running_sessions(), 1);
    }
}
