//! Where a Workspace is made, and the picker that moves an untouched one
//! (phase 19, ADR 0189): which Environment `+` makes it on, whether a
//! Workspace is still untouched, what each Environment is in the picker and
//! the sidebar, and what a switch in progress shows.

use ensemblr_client::settings::CloneLine;
use ensemblr_client::{ClientError, DialError, Older, WorkState, WorkspaceSummary};
use ensemblr_core::{EnvironmentId, Lifecycle};

use crate::model::chat::tabs::WorkspaceTabs;
use crate::model::environment::UNKNOWN;
use crate::model::project::AppProject;
use crate::model::workspaces::Store;
use crate::state::environments::{EnvironmentConn, Environments, Slot};
use crate::state::layout::SavedLayout;

/// Where `+` makes a Workspace of `project`: the Environment last used for
/// it while that is Ready and holds a clone; else the own, when it holds a
/// clone; else the first Ready Environment that does (so `+` never clones a
/// repository by itself: the picker does, in view).
pub(crate) fn target(
    project: &AppProject,
    layout: &SavedLayout,
    envs: &Environments,
) -> EnvironmentId {
    let usable = |env: EnvironmentId| {
        project.clone_in(env).is_some() && envs.get(env).is_some_and(EnvironmentConn::is_ready)
    };
    let own = envs.own_key();
    layout
        .last_environment_of(project)
        .filter(|env| usable(*env))
        .or_else(|| usable(own).then_some(own))
        .or_else(|| {
            project
                .clones
                .iter()
                .map(|clone| clone.env)
                .find(|env| usable(*env))
        })
        .unwrap_or(own)
}

/// ADR 0189: no message sent and no file changed, so the Workspace can be
/// made again elsewhere and this one thrown away. A setup script that ran
/// doesn't count, and neither does a terminal in the Dock; a tab whose first
/// message is on its way does.
pub(crate) fn untouched(
    summary: &WorkspaceSummary,
    store: &Store,
    tabs: Option<&WorkspaceTabs>,
) -> bool {
    summary.lifecycle == Lifecycle::Live
        && summary.state == WorkState::Ready
        && store.sessions_of(summary.id).next().is_none()
        && tabs.is_none_or(|tabs| tabs.opening.is_empty())
        && summary
            .changes
            .as_ref()
            .is_none_or(|changes| changes.files == 0 && changes.ahead == 0)
}

/// What the app says about this Machine in the list of Environments: the
/// Machine's name, and for the own one "This Mac" or "This computer".
pub(crate) fn environment_name(envs: &Environments, env: EnvironmentId) -> String {
    if env == envs.own_key() {
        return if cfg!(target_os = "macos") {
            "This Mac".to_owned()
        } else {
            "This computer".to_owned()
        };
    }
    envs.get(env)
        .and_then(|conn| conn.name.clone())
        .unwrap_or_else(|| "Another Machine".to_owned())
}

/// Where one Environment stands, as the picker and the footer's popover
/// tell it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum EnvState {
    /// It follows its daemon.
    Ready,
    /// It is dialing.
    Connecting,
    /// It can't be reached.
    Unreachable,
    /// Its daemon and this app speak other protocol versions.
    Incompatible(Option<Older>),
    /// Another entry of the list is the same Environment.
    Duplicate(EnvironmentId),
}

impl EnvState {
    /// The state of `conn`.
    pub(crate) fn of(conn: &EnvironmentConn) -> Self {
        if let Some(of) = conn.duplicate_of {
            return Self::Duplicate(of);
        }
        match conn.connection {
            crate::model::Connection::Ready => Self::Ready,
            crate::model::Connection::Connecting => Self::Connecting,
            crate::model::Connection::Unreachable => Self::Unreachable,
            crate::model::Connection::Incompatible => Self::Incompatible(conn.older),
        }
    }
}

/// An Environment as the footer's popover lists it, Ready or not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Down {
    /// Its place in the app's list: what a click retries.
    pub(crate) slot: Slot,
    /// Its Machine's name, as it last said it.
    pub(crate) name: String,
    /// Where it stands.
    pub(crate) state: EnvState,
    /// What went wrong: `ssh`'s own words, or the other Machine's log, as
    /// they were; empty when nothing was said.
    pub(crate) details: Vec<String>,
    /// Another entry's name, for a duplicate.
    pub(crate) same_as: Option<String>,
}

/// One Environment as the popover lists it, whatever its state.
fn row(envs: &Environments, slot: Slot, conn: &EnvironmentConn) -> Down {
    let state = EnvState::of(conn);
    let same_as = match state {
        EnvState::Duplicate(of) => Some(environment_name(envs, of)),
        _ => None,
    };
    Down {
        slot,
        name: if slot == Slot::Own {
            environment_name(envs, envs.own_key())
        } else {
            conn.name
                .clone()
                .unwrap_or_else(|| "Another Machine".to_owned())
        },
        state,
        details: conn.down_log.clone(),
        same_as,
    }
}

/// Every Environment the app has, This Machine first, Ready or not: what the
/// footer's Environments popover lists. Empty while the app has only its own,
/// since nothing Environment-related shows then.
pub(crate) fn listed(envs: &Environments) -> Vec<Down> {
    if envs.others.is_empty() {
        return Vec::new();
    }
    envs.all()
        .map(|(slot, conn)| row(envs, slot, conn))
        .collect()
}

/// How loudly a state speaks: the order of the tooltip's worst state.
const fn rank(state: EnvState) -> u8 {
    match state {
        EnvState::Ready => 0,
        EnvState::Duplicate(_) => 1,
        EnvState::Connecting => 2,
        EnvState::Unreachable => 3,
        EnvState::Incompatible(_) => 4,
    }
}

/// The worst state among `rows`, or `None` when all are Ready.
pub(crate) fn worst(rows: &[Down]) -> Option<EnvState> {
    rows.iter()
        .map(|row| row.state)
        .filter(|state| *state != EnvState::Ready)
        .max_by_key(|state| rank(*state))
}

/// Whether the globe wears a badge: only a real error, an Environment that
/// needs an update. A sleeping Machine (Unreachable), one still dialing or a
/// duplicate never badges it: Machines sleep, and the globe stays calm.
pub(crate) fn badged(rows: &[Down]) -> bool {
    rows.iter()
        .any(|row| matches!(row.state, EnvState::Incompatible(_)))
}

/// What a failed dial says, line by line, for the details popover: `ssh`'s
/// last lines as it wrote them, or what the other Machine's `ensemblr daemon
/// pipe` saw and its daemon's log.
pub(crate) fn dial_details(error: &ClientError) -> Vec<String> {
    let ClientError::Unroutable(dial) = error else {
        return vec![error.to_string()];
    };
    match dial {
        DialError::Ssh { stderr, .. } => stderr
            .lines()
            .map(str::trim_end)
            .filter(|line| !line.is_empty())
            .map(str::to_owned)
            .collect(),
        DialError::Pipe { failure, .. } => std::iter::once(failure.message.clone())
            .chain(failure.log_tail.iter().cloned())
            .collect(),
        other => vec![other.to_string()],
    }
}

/// Why an Environment can't be picked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Unavailable {
    /// It isn't Ready.
    Down(EnvState),
    /// The Project has no remote, so no other Environment can clone it.
    NoRemote,
}

/// One entry of the picker's menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Choice {
    /// Which.
    pub(crate) env: EnvironmentId,
    /// Its Machine's name.
    pub(crate) name: String,
    /// It is where the Workspace is now.
    pub(crate) current: bool,
    /// Why it can't be picked, when it can't.
    pub(crate) unavailable: Option<Unavailable>,
    /// It holds no clone of the Project yet: picking it clones one first.
    pub(crate) clones: bool,
}

/// A switch in progress, which the composer shows in place of its field.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Switching {
    /// Where the Workspace is going.
    pub(crate) to: Option<EnvironmentId>,
    /// The Machine's name.
    pub(crate) to_name: String,
    /// The Project is being cloned there.
    pub(crate) cloning: bool,
    /// What the clone said, the last lines of it.
    pub(crate) log: Vec<CloneLine>,
    /// Why it stopped, when it did; the first Workspace is as it was.
    pub(crate) error: Option<String>,
}

/// The most clone lines the composer keeps and shows.
pub(crate) const LOG_MAX: usize = 6;

impl Switching {
    /// `line` added to the log, in place of an open one before it.
    pub(crate) fn push(&mut self, line: CloneLine) {
        if self.log.last().is_some_and(|last| last.open) {
            self.log.pop();
        }
        self.log.push(line);
        if self.log.len() > LOG_MAX {
            self.log.drain(..self.log.len() - LOG_MAX);
        }
    }

    /// Whether the composer shows the clone in place of its field.
    pub(crate) const fn running(&self) -> bool {
        self.cloning && self.error.is_none()
    }
}

/// What the composer's Environment button shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PickerFacts {
    /// The Machine the Workspace is on.
    pub(crate) current: String,
    /// Every Environment in the list.
    pub(crate) choices: Vec<Choice>,
    /// Why the button is held: the draft holds attachments.
    pub(crate) held: bool,
    /// A switch under way or that failed.
    pub(crate) switching: Option<Switching>,
}

/// The picker for a Workspace on `current` of `project`, or `None` when the
/// app has only one Environment.
pub(crate) fn picker(
    envs: &Environments,
    project: &AppProject,
    current: EnvironmentId,
    origin: bool,
    held: bool,
    switching: Option<&Switching>,
) -> Option<PickerFacts> {
    if envs.others.is_empty() {
        return None;
    }
    let choices = envs
        .all()
        .filter(|(_, conn)| conn.duplicate_of.is_none())
        .map(|(_, conn)| {
            let env = conn.id.unwrap_or(UNKNOWN);
            let state = EnvState::of(conn);
            let clones = project.clone_in(env).is_none();
            let unavailable = if state != EnvState::Ready {
                Some(Unavailable::Down(state))
            } else if clones && !origin {
                Some(Unavailable::NoRemote)
            } else {
                None
            };
            Choice {
                env,
                name: environment_name(envs, env),
                current: env == current,
                unavailable,
                clones,
            }
        })
        .collect();
    Some(PickerFacts {
        current: environment_name(envs, current),
        choices,
        held,
        switching: switching.cloned(),
    })
}

#[cfg(test)]
mod tests {
    use ensemblr_client::{ChangeTotals, WorkspacesEvent};
    use ensemblr_core::{ProjectId, SessionId};

    use super::*;
    use crate::model::Connection;
    use crate::model::chat::tabs::Opening;
    use crate::model::environment::{At, Reach};
    use crate::model::project::{self, AppProject, ProjectKey};
    use crate::model::workspaces::testing::{project as info, project_id, workspace};

    fn env(n: u128) -> EnvironmentId {
        EnvironmentId::from_uuid(uuid::Uuid::from_u128(n))
    }

    fn fresh() -> (WorkspaceSummary, Store) {
        (workspace(1, 1, "new"), Store::default())
    }

    fn down_row(state: EnvState) -> Down {
        Down {
            slot: Slot::Other(0),
            name: "Mini".to_owned(),
            state,
            details: Vec::new(),
            same_as: None,
        }
    }

    #[test]
    fn only_a_needed_update_badges_the_globe() {
        assert!(!badged(&[]), "nothing listed");
        assert!(!badged(&[down_row(EnvState::Ready)]));
        assert!(!badged(&[down_row(EnvState::Unreachable)]), "asleep");
        assert!(!badged(&[down_row(EnvState::Connecting)]));
        assert!(!badged(&[down_row(EnvState::Duplicate(env(2)))]));
        assert!(badged(&[
            down_row(EnvState::Unreachable),
            down_row(EnvState::Incompatible(None)),
        ]));
    }

    #[test]
    fn the_worst_state_names_the_loudest_problem() {
        assert_eq!(worst(&[down_row(EnvState::Ready)]), None);
        assert_eq!(
            worst(&[
                down_row(EnvState::Connecting),
                down_row(EnvState::Unreachable),
            ]),
            Some(EnvState::Unreachable)
        );
        assert_eq!(
            worst(&[
                down_row(EnvState::Unreachable),
                down_row(EnvState::Incompatible(None)),
            ]),
            Some(EnvState::Incompatible(None))
        );
    }

    #[test]
    fn a_new_workspace_is_untouched() {
        let (summary, store) = fresh();
        assert!(untouched(&summary, &store, None));
        assert!(untouched(&summary, &store, Some(&WorkspaceTabs::default())));
    }

    #[test]
    fn a_session_makes_it_touched() {
        let (summary, mut store) = fresh();
        let mut session =
            crate::ui::chat::view::tests::session(1, ensemblr_client::SessionState::Running, 0);
        session.workspace = summary.id;
        store.apply(WorkspacesEvent::SessionsChanged(vec![session]));
        assert!(!untouched(&summary, &store, None));
    }

    #[test]
    fn a_tab_opening_its_first_session_makes_it_touched() {
        let (summary, store) = fresh();
        let tabs = WorkspaceTabs {
            opening: vec![Opening {
                draft: 1,
                session: SessionId::from_uuid(uuid::Uuid::from_u128(9)),
                adopted: false,
            }],
            ..WorkspaceTabs::default()
        };
        assert!(!untouched(&summary, &store, Some(&tabs)));
    }

    #[test]
    fn a_changed_file_or_a_commit_makes_it_touched() {
        let (mut summary, store) = fresh();
        let totals = |files, ahead| ChangeTotals {
            files,
            added: 0,
            removed: 0,
            ahead,
            behind: 0,
        };
        summary.changes = Some(totals(0, 0));
        assert!(untouched(&summary, &store, None), "no change at all");
        summary.changes = Some(totals(1, 0));
        assert!(!untouched(&summary, &store, None), "a changed file");
        summary.changes = Some(totals(0, 1));
        assert!(!untouched(&summary, &store, None), "a commit");
    }

    #[test]
    fn an_archived_or_deleting_workspace_is_not_untouched() {
        let (mut summary, store) = fresh();
        summary.lifecycle = Lifecycle::Archived;
        assert!(!untouched(&summary, &store, None));
        summary.lifecycle = Lifecycle::Live;
        summary.state = WorkState::Deleting;
        assert!(!untouched(&summary, &store, None));
    }

    fn envs_with(ready: &[(u128, bool)]) -> Environments {
        let mut all = Environments::default();
        all.own.id = Some(env(ready[0].0));
        all.own.connection = Connection::Ready;
        for (n, up) in &ready[1..] {
            let mut conn =
                EnvironmentConn::saved(env(*n), format!("machine {n}"), Reach::default());
            conn.connection = if *up {
                Connection::Ready
            } else {
                Connection::Unreachable
            };
            all.others.push(conn);
        }
        all
    }

    fn app_project(clones: &[u128]) -> AppProject {
        AppProject {
            key: ProjectKey::Origin("github.com/o/r".to_owned()),
            name: info(1, "r").name,
            clones: clones
                .iter()
                .map(|n| At::new(env(*n), project_id(*n)))
                .collect(),
        }
    }

    #[test]
    fn plus_goes_to_the_last_environment_while_it_is_ready_else_to_the_own() {
        let envs = envs_with(&[(1, true), (2, true), (3, false)]);
        let project = app_project(&[1, 2, 3]);
        let mut layout = SavedLayout::default();
        assert_eq!(target(&project, &layout, &envs), env(1), "first time: own");
        layout.set_last_environment(&project, env(2));
        assert_eq!(target(&project, &layout, &envs), env(2), "last used");
        layout.set_last_environment(&project, env(3));
        assert_eq!(target(&project, &layout, &envs), env(1), "it isn't Ready");
    }

    #[test]
    fn plus_goes_where_the_project_is_when_the_own_has_no_clone() {
        let envs = envs_with(&[(1, true), (2, true)]);
        let project = app_project(&[2]);
        assert_eq!(target(&project, &SavedLayout::default(), &envs), env(2));
    }

    #[test]
    fn the_picker_lists_every_environment_and_greys_what_cannot_be_picked() {
        let envs = envs_with(&[(1, true), (2, true), (3, false)]);
        let project = app_project(&[1]);
        let facts = picker(&envs, &project, env(1), true, false, None).expect("several");
        assert_eq!(facts.choices.len(), 3);
        assert!(facts.choices[0].current);
        assert_eq!(facts.choices[1].unavailable, None);
        assert!(facts.choices[1].clones, "no clone there yet");
        assert_eq!(
            facts.choices[2].unavailable,
            Some(Unavailable::Down(EnvState::Unreachable))
        );
        let no_remote = picker(&envs, &project, env(1), false, false, None).expect("several");
        assert_eq!(
            no_remote.choices[1].unavailable,
            Some(Unavailable::NoRemote)
        );
    }

    #[test]
    fn with_one_environment_there_is_no_picker() {
        let mut envs = Environments::default();
        envs.own.id = Some(env(1));
        assert!(picker(&envs, &app_project(&[1]), env(1), true, false, None).is_none());
    }

    #[test]
    fn the_popover_lists_every_environment_this_machine_first() {
        let mut envs = envs_with(&[(1, true), (2, true), (3, false)]);
        envs.others[1].down_log =
            vec!["ssh: connect to host box port 22: Operation timed out".into()];
        let rows = listed(&envs);
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0].slot, Slot::Own);
        assert_eq!(rows[0].state, EnvState::Ready);
        assert_eq!(rows[1].state, EnvState::Ready);
        assert_eq!(rows[2].slot, Slot::Other(1));
        assert_eq!(rows[2].state, EnvState::Unreachable);
        assert_eq!(rows[2].details.len(), 1);
        assert!(!badged(&rows), "a sleeping Machine doesn't badge the globe");
    }

    #[test]
    fn with_only_its_own_the_popover_lists_nothing() {
        let mut envs = Environments::default();
        envs.own.id = Some(env(1));
        assert_eq!(listed(&envs), Vec::<Down>::new());
    }

    #[test]
    fn two_clones_of_one_origin_are_one_project_with_each_environments_clone() {
        let mut one = Store::default();
        let mut two = Store::default();
        let mut a = info(1, "r");
        a.origin = Some("github.com/o/r".into());
        let mut b = info(2, "r");
        b.origin = Some("github.com/o/r".into());
        one.apply(WorkspacesEvent::ProjectChanged(a));
        two.apply(WorkspacesEvent::ProjectChanged(b));
        let merged = project::merge([(env(1), &one), (env(2), &two)]);
        assert_eq!(merged.len(), 1);
        assert_eq!(
            merged[0].clone_in(env(2)).map(|clone| clone.id),
            Some(ProjectId::from_uuid(uuid::Uuid::from_u128(
                0x0192_0000_0000_7000_8000_0000_0000_0000 + 2
            )))
        );
    }
}
