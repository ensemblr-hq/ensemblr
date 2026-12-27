//! What Ensemblr records in the shared log about Projects and Workspaces
//! (ADR 0113, 0117): whatever another Machine needs to carry on with them,
//! a Workspace's Session records included. Paths, ports, setup markers,
//! archive locations and Session timelines stay in the Machine's local
//! tables.
//!
//! Each event's Subject is the Project or Workspace it is about, under
//! [`PROJECT`] or [`WORKSPACE`]; the payload is the event's JSON, tagged by
//! `type`.

use std::collections::BTreeMap;

use ensemblr_event::SubjectKind;
use serde::{Deserialize, Serialize};

use ensemblr_base::ThinkingLevel;

use crate::branch::{BaseBranch, BranchName};
use crate::control::Lineage;
use crate::id::{
    EnvironmentId, HarnessSessionId, MoveId, ProjectId, SessionId, WorkspaceId, WorktreeId,
};
use crate::modes::{ModeEvent, SessionModes};
use crate::permission::PermissionMode;
use crate::project::{Project, ProjectName};
use crate::review::ReviewEvent;
use crate::review::merge::LinkedIssue;
use crate::session::{BranchOrigin, HarnessId, SessionRecord};
use crate::timeline::TimelineSeq;
use crate::workspace::{
    BoardColumn, Lifecycle, MovedTo, NameState, Ownership, Source, Workspace, WorkspaceName,
};
use crate::worktree::WorktreeEvent;

/// The Subject kind of a Project's events.
pub const PROJECT: SubjectKind = SubjectKind::new("ensemblr/project");

/// The Subject kind of a Workspace's events.
pub const WORKSPACE: SubjectKind = SubjectKind::new("ensemblr/workspace");

/// Every kind Ensemblr writes, for reading kinds back from the log.
pub const KINDS: [SubjectKind; 2] = [PROJECT, WORKSPACE];

/// Something that happened to a Project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ProjectEvent {
    /// The Project was opened or cloned.
    Registered {
        /// Its name.
        name: ProjectName,
        /// Its GitHub repository, as `owner/repo`.
        remote: Option<String>,
    },
    /// It was removed from Ensemblr. Its files stay.
    Removed,
}

/// Who gave a Workspace its name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NamedBy {
    /// A guess from the first prompt (ADR 0050).
    Provisional,
    /// An agent.
    Agent,
    /// The user.
    User,
}

/// Something that happened to a Workspace.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum WorkspaceEvent {
    /// The Workspace was created.
    Created {
        /// Its Project.
        project: ProjectId,
        /// Its first name.
        name: WorkspaceName,
        /// Where that name stands.
        naming: NameState,
        /// Its Owned branch.
        branch: BranchName,
        /// Whether it cut that branch.
        ownership: Ownership,
        /// Its Base branch, if one is known.
        base: Option<BaseBranch>,
        /// What it was created from.
        source: Source,
        /// Its Board column.
        column: BoardColumn,
        /// The issues of the batch it was made for (ADR 0281).
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        issues: Vec<LinkedIssue>,
    },
    /// Its name, its branch's name, or both changed.
    Named {
        /// The new name, if it changed.
        name: Option<WorkspaceName>,
        /// The branch's new name, if it changed.
        branch: Option<BranchName>,
        /// Who named it.
        by: NamedBy,
    },
    /// Its Base branch changed.
    BaseChanged {
        /// The new one.
        base: Option<BaseBranch>,
    },
    /// It moved to another Board column, or to another place in its own.
    ColumnChanged {
        /// The new column.
        column: BoardColumn,
        /// Its place there ([`crate::board`]); empty in phase 4's events.
        #[serde(default)]
        rank: String,
    },
    /// It was pinned or unpinned.
    PinChanged {
        /// Whether it is pinned now.
        pinned: bool,
    },
    /// Its archived Workspace lock changed.
    LockChanged {
        /// Whether bulk deletion is refused.
        locked: bool,
    },
    /// Its worktree was archived. The archive ref is derived from its id.
    Archived {
        /// Whether its cut branch was deleted with it.
        branch_deleted: bool,
    },
    /// Its worktree was restored.
    Restored,
    /// The Workspace arrived here by a Move. The target writes it after
    /// the source's events, which it took in unchanged, so the fold takes
    /// the Project from here on (ADR 0194).
    Arrived {
        /// The target's Project, which the source's events don't name.
        project: ProjectId,
        /// The Environment it came from.
        from: EnvironmentId,
        /// The Move.
        mv: MoveId,
    },
    /// The Workspace was moved away; the source writes it right after it
    /// archived its copy (ADR 0194).
    MovedAway {
        /// The target Environment.
        to: EnvironmentId,
        /// The name of the target's Machine.
        machine: String,
        /// The Move.
        mv: MoveId,
    },
    /// It was deleted for good.
    Deleted,
    /// A Session was opened in it, pinned to `harness` (ADR 0110).
    SessionOpened {
        /// The Session.
        session: SessionId,
        /// Its Harness.
        harness: HarnessId,
        /// The model id it was opened with.
        model: Option<String>,
        /// The thinking level it was opened with.
        #[serde(default)]
        thinking: Option<ThinkingLevel>,
        /// The Harness's id for its conversation, when the daemon picked
        /// it: Claude Code, Pi, the fake, and every branch's.
        #[serde(default)]
        harness_session: Option<HarnessSessionId>,
        /// The Session it was branched from.
        #[serde(default)]
        branch_of: Option<BranchOrigin>,
        /// Its modes from the start: a sub-agent's are a snapshot of its
        /// parent's, a new chat's what its draft tab set (phase 11).
        #[serde(default)]
        modes: SessionModes,
        /// Where it sits in its delegation tree (phase 12): a root's when
        /// the event predates it.
        #[serde(default)]
        lineage: Lineage,
        /// The Child worktree it runs in for its whole life; `None` is the
        /// root worktree (ADR 0205).
        #[serde(default)]
        worktree: Option<WorktreeId>,
    },
    /// The Harness picked its id for a Session's conversation: Codex's
    /// thread, recorded before the first message (Concierge ADR 0087).
    SessionHarnessStarted {
        /// The Session.
        session: SessionId,
        /// The Harness's id.
        harness_session: HarnessSessionId,
    },
    /// The Harness kept a message of the Session, so a restart resumes it.
    SessionResumable {
        /// The Session.
        session: SessionId,
    },
    /// A Session's chat tab was named.
    SessionRenamed {
        /// The Session.
        session: SessionId,
        /// Its name.
        name: String,
    },
    /// A Session moved to another model of its Harness.
    SessionModelChanged {
        /// The Session.
        session: SessionId,
        /// The model id; `None` for the Harness's default.
        model: Option<String>,
    },
    /// A Session's thinking level changed.
    SessionThinkingChanged {
        /// The Session.
        session: SessionId,
        /// The level; `None` for the model's default.
        thinking: Option<ThinkingLevel>,
    },
    /// The user read a Session up to an entry (phase 6 Q3: unread is
    /// recorded; whether it runs isn't).
    SessionRead {
        /// The Session.
        session: SessionId,
        /// The last entry read.
        through: TimelineSeq,
    },
    /// A Session was closed: its Harness doesn't run again until it is
    /// reopened.
    SessionClosed {
        /// The Session.
        session: SessionId,
        /// When, in milliseconds since the Unix epoch; `None` in an event
        /// written before it was recorded.
        #[serde(default)]
        at: Option<i64>,
    },
    /// A closed Session was reopened from the Closed tabs list: its tab
    /// shows again, and its Harness resumes on its next message. A Machine
    /// that predates it keeps the Session closed.
    SessionReopened {
        /// The Session.
        session: SessionId,
    },
    /// The user promoted a sub-agent to an Orchestrator: it is a root of
    /// its own from now on, with a composer, and the Session that spawned
    /// it no longer owns it. A Machine that predates it keeps the
    /// sub-agent.
    SessionPromoted {
        /// The Session.
        session: SessionId,
    },
    /// A Session's chat tab moved among its Workspace's (phase 8).
    SessionMoved {
        /// The Session.
        session: SessionId,
        /// Its place now ([`crate::board::rank_between`]).
        rank: String,
    },
    /// The Workspace's own Permission mode changed (ADR 0109; phase 6 Q2).
    PermissionModeChanged {
        /// The mode; `None` goes back to config.json's.
        mode: Option<PermissionMode>,
    },
    /// Something happened to its review (phase 10), folded apart from the
    /// record ([`crate::review::ReviewState`]): the record ignores it.
    Review(ReviewEvent),
    /// A Session's modes or plan changed (phase 11, [`crate::modes::fold`]).
    Mode(ModeEvent),
    /// A Child worktree was cut, merged back or discarded (phase 21,
    /// [`crate::worktree::fold`]).
    Worktree(WorktreeEvent),
}

impl NamedBy {
    /// Where a name given this way leaves the Workspace's [`NameState`].
    const fn naming(self) -> NameState {
        match self {
            Self::Provisional => NameState {
                placeholder: false,
                provisional: true,
                named: false,
            },
            Self::Agent => NameState {
                placeholder: false,
                provisional: false,
                named: true,
            },
            Self::User => NameState {
                placeholder: false,
                provisional: false,
                named: false,
            },
        }
    }
}

/// `state`, the Project `id` as it was, after `event`. `None` once it is
/// removed, or for an event that can't come first.
#[must_use]
pub fn fold_project(
    state: Option<Project>,
    id: ProjectId,
    event: &ProjectEvent,
) -> Option<Project> {
    // Registering again, from another Machine or after a removal, renames.
    match (state, event) {
        (_, ProjectEvent::Registered { name, remote }) => Some(Project {
            id,
            name: name.clone(),
            remote: remote.clone(),
        }),
        (_, ProjectEvent::Removed) => None,
    }
}

/// `state`, the Workspace `id` as it was, after `event`. `None` once it is
/// deleted, or for an event that can't come first. A second `Created`
/// changes nothing.
#[must_use]
pub fn fold_workspace(
    state: Option<Workspace>,
    id: WorkspaceId,
    event: &WorkspaceEvent,
) -> Option<Workspace> {
    match (state, event) {
        (None, WorkspaceEvent::Created { .. }) => created(id, event),
        (None, _) | (Some(_), WorkspaceEvent::Deleted) => None,
        (Some(workspace), event) => Some(changed(workspace, event)),
    }
}

/// The Workspace a `Created` event makes.
fn created(id: WorkspaceId, event: &WorkspaceEvent) -> Option<Workspace> {
    let WorkspaceEvent::Created {
        project,
        name,
        naming,
        branch,
        ownership,
        base,
        source,
        column,
        issues,
    } = event
    else {
        return None;
    };
    Some(Workspace {
        id,
        project: *project,
        name: name.clone(),
        naming: *naming,
        branch: branch.clone(),
        ownership: *ownership,
        base: base.clone(),
        source: source.clone(),
        issues: issues.clone(),
        column: *column,
        rank: String::new(),
        pinned: false,
        locked: false,
        lifecycle: Lifecycle::Live,
        sessions: BTreeMap::new(),
        permission_mode: None,
        moved_to: None,
        children: BTreeMap::new(),
    })
}

/// `workspace` after any event but `Deleted`.
fn changed(workspace: Workspace, event: &WorkspaceEvent) -> Workspace {
    match event {
        WorkspaceEvent::Created { .. } | WorkspaceEvent::Deleted | WorkspaceEvent::Review(_) => {
            workspace
        }
        WorkspaceEvent::Named { name, branch, by } => Workspace {
            name: name.clone().unwrap_or(workspace.name),
            branch: branch.clone().unwrap_or(workspace.branch),
            naming: by.naming(),
            ..workspace
        },
        WorkspaceEvent::BaseChanged { base } => Workspace {
            base: base.clone(),
            ..workspace
        },
        WorkspaceEvent::ColumnChanged { column, rank } => Workspace {
            column: *column,
            rank: rank.clone(),
            ..workspace
        },
        WorkspaceEvent::PinChanged { pinned } => Workspace {
            pinned: *pinned,
            ..workspace
        },
        WorkspaceEvent::LockChanged { locked } => Workspace {
            locked: workspace.lifecycle == Lifecycle::Archived && *locked,
            ..workspace
        },
        WorkspaceEvent::Archived { .. } => Workspace {
            lifecycle: Lifecycle::Archived,
            ..workspace
        },
        WorkspaceEvent::Restored => Workspace {
            locked: false,
            lifecycle: Lifecycle::Live,
            moved_to: None,
            ..workspace
        },
        WorkspaceEvent::Arrived { project, .. } => Workspace {
            project: *project,
            locked: false,
            lifecycle: Lifecycle::Live,
            moved_to: None,
            ..workspace
        },
        WorkspaceEvent::MovedAway { to, machine, mv } => Workspace {
            moved_to: Some(MovedTo {
                environment: *to,
                machine: machine.clone(),
                mv: *mv,
            }),
            ..workspace
        },
        WorkspaceEvent::PermissionModeChanged { mode } => Workspace {
            permission_mode: *mode,
            ..workspace
        },
        WorkspaceEvent::SessionOpened {
            session,
            harness,
            model,
            thinking,
            harness_session,
            branch_of,
            modes,
            lineage,
            worktree,
        } => {
            let mut sessions = workspace.sessions;
            // A second open of the same Session keeps the first record.
            sessions.entry(*session).or_insert_with(|| SessionRecord {
                thinking: *thinking,
                harness_session: *harness_session,
                branch_of: *branch_of,
                modes: modes.normalized(),
                lineage: *lineage,
                worktree: *worktree,
                ..SessionRecord::opened(*harness, model.clone())
            });
            Workspace {
                sessions,
                ..workspace
            }
        }
        WorkspaceEvent::Mode(event) => Workspace {
            sessions: crate::modes::fold(workspace.sessions, event),
            ..workspace
        },
        WorkspaceEvent::Worktree(event) => Workspace {
            children: crate::worktree::fold(workspace.children, event),
            ..workspace
        },
        session_event => Workspace {
            sessions: session_changed(workspace.sessions, session_event),
            ..workspace
        },
    }
}

/// `sessions` after one of the `Session*` events that follow its open. An
/// event about a Session that wasn't opened changes nothing.
fn session_changed(
    mut sessions: BTreeMap<SessionId, SessionRecord>,
    event: &WorkspaceEvent,
) -> BTreeMap<SessionId, SessionRecord> {
    let (WorkspaceEvent::SessionHarnessStarted { session, .. }
    | WorkspaceEvent::SessionResumable { session }
    | WorkspaceEvent::SessionRenamed { session, .. }
    | WorkspaceEvent::SessionModelChanged { session, .. }
    | WorkspaceEvent::SessionThinkingChanged { session, .. }
    | WorkspaceEvent::SessionRead { session, .. }
    | WorkspaceEvent::SessionClosed { session, .. }
    | WorkspaceEvent::SessionReopened { session }
    | WorkspaceEvent::SessionPromoted { session }
    | WorkspaceEvent::SessionMoved { session, .. }) = event
    else {
        return sessions;
    };
    let Some(record) = sessions.get_mut(session) else {
        return sessions;
    };
    match event {
        WorkspaceEvent::SessionHarnessStarted {
            harness_session, ..
        } => record.harness_session = Some(*harness_session),
        WorkspaceEvent::SessionResumable { .. } => record.resumable = true,
        WorkspaceEvent::SessionRenamed { name, .. } => record.name = Some(name.clone()),
        WorkspaceEvent::SessionModelChanged { model, .. } => record.model.clone_from(model),
        WorkspaceEvent::SessionThinkingChanged { thinking, .. } => record.thinking = *thinking,
        WorkspaceEvent::SessionRead { through, .. } => {
            record.read_through = record.read_through.max(*through);
        }
        WorkspaceEvent::SessionClosed { at, .. } => {
            record.closed = true;
            record.closed_at = *at;
        }
        WorkspaceEvent::SessionReopened { .. } => {
            record.closed = false;
            record.closed_at = None;
        }
        WorkspaceEvent::SessionMoved { rank, .. } => record.rank.clone_from(rank),
        WorkspaceEvent::SessionPromoted { .. } => record.lineage = Lineage::ROOT,
        _ => {}
    }
    sessions
}

#[cfg(test)]
mod move_tests;

#[cfg(test)]
mod tests {
    use super::{NamedBy, ProjectEvent, WorkspaceEvent, fold_project, fold_workspace};
    use crate::control::Lineage;
    use crate::modes::{ModeEvent, SessionModes};
    use crate::permission::PermissionMode;
    use crate::review::merge::LinkedIssue;
    use crate::timeline::TimelineSeq;
    use crate::{
        BaseBranch, BoardColumn, BranchName, HarnessId, Lifecycle, NameState, Ownership, Project,
        ProjectId, ProjectName, SessionRecord, Source, Tracker, Workspace, WorkspaceId,
        WorkspaceName,
    };

    fn ids() -> (ProjectId, WorkspaceId) {
        (
            "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d6e".parse().unwrap(),
            "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d6f".parse().unwrap(),
        )
    }

    fn created() -> WorkspaceEvent {
        WorkspaceEvent::Created {
            project: ids().0,
            name: WorkspaceName::new("poulenc").unwrap(),
            naming: NameState {
                placeholder: true,
                ..NameState::default()
            },
            branch: BranchName::new("octocat/poulenc").unwrap(),
            ownership: Ownership::Cut,
            base: Some(BaseBranch::new("main").unwrap()),
            source: Source::DefaultBranch,
            column: BoardColumn::InProgress,
            issues: Vec::new(),
        }
    }

    fn fold(events: &[WorkspaceEvent]) -> Option<Workspace> {
        events
            .iter()
            .fold(None, |state, event| fold_workspace(state, ids().1, event))
    }

    #[test]
    fn created_makes_a_live_unpinned_workspace() {
        let workspace = fold(&[created()]).unwrap();

        assert_eq!(workspace.id, ids().1);
        assert_eq!(workspace.project, ids().0);
        assert_eq!(workspace.name.as_str(), "poulenc");
        assert!(workspace.naming.placeholder);
        assert!(!workspace.pinned);
        assert_eq!(workspace.lifecycle, Lifecycle::Live);
    }

    #[test]
    fn a_created_event_without_issues_reads_and_writes_the_same_bytes() {
        let written = concat!(
            r#"{"type":"created","project":"0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d6e","#,
            r#""name":"poulenc","naming":{"placeholder":true,"provisional":false,"named":false},"#,
            r#""branch":"octocat/poulenc","ownership":"cut","base":"main","#,
            r#""source":{"kind":"default_branch"},"column":"in_progress"}"#
        );
        let read: WorkspaceEvent = serde_json::from_str(written).unwrap();
        assert_eq!(read, created());
        assert_eq!(serde_json::to_string(&created()).unwrap(), written);
    }

    #[test]
    fn a_batchs_issues_are_recorded_and_folded() {
        let issue = LinkedIssue {
            url: "https://github.com/acme/app/issues/3".to_owned(),
            tracker: Tracker::Github {
                number: 3,
                id: Some("I_3".to_owned()),
            },
        };
        let WorkspaceEvent::Created {
            project,
            name,
            naming,
            branch,
            ownership,
            base,
            source,
            column,
            ..
        } = created()
        else {
            panic!("not created")
        };
        let event = WorkspaceEvent::Created {
            project,
            name,
            naming,
            branch,
            ownership,
            base,
            source,
            column,
            issues: vec![issue.clone()],
        };
        let text = serde_json::to_string(&event).unwrap();
        let read: WorkspaceEvent = serde_json::from_str(&text).unwrap();
        assert_eq!(fold(&[read]).unwrap().issues, [issue]);
    }

    #[test]
    fn an_event_before_created_is_dropped() {
        assert_eq!(fold(&[WorkspaceEvent::Restored]), None);
        assert_eq!(
            fold(&[WorkspaceEvent::PinChanged { pinned: true }, created()]).map(|w| w.pinned),
            Some(false)
        );
    }

    #[test]
    fn a_second_created_changes_nothing() {
        let pinned = [created(), WorkspaceEvent::PinChanged { pinned: true }];
        let again = [&pinned[..], &[created()]].concat();

        assert_eq!(fold(&again), fold(&pinned));
    }

    #[test]
    fn archive_and_restore_flip_the_lifecycle() {
        let archived = [
            created(),
            WorkspaceEvent::Archived {
                branch_deleted: false,
            },
        ];
        let restored = [&archived[..], &[WorkspaceEvent::Restored]].concat();

        assert_eq!(fold(&archived).unwrap().lifecycle, Lifecycle::Archived);
        assert_eq!(fold(&restored).unwrap().lifecycle, Lifecycle::Live);
    }

    /// Projects lock changes only while archived and clears the lock on Restore.
    #[test]
    fn archive_lock_follows_the_lifecycle() {
        let lock = WorkspaceEvent::LockChanged { locked: true };
        let unlock = WorkspaceEvent::LockChanged { locked: false };
        let archive = WorkspaceEvent::Archived {
            branch_deleted: false,
        };

        assert!(!fold(&[created(), lock.clone()]).unwrap().locked);
        assert!(
            fold(&[created(), archive.clone(), lock.clone()])
                .unwrap()
                .locked
        );
        assert!(
            !fold(&[created(), archive.clone(), lock.clone(), unlock])
                .unwrap()
                .locked
        );
        assert!(
            !fold(&[created(), archive, lock, WorkspaceEvent::Restored])
                .unwrap()
                .locked
        );
    }

    #[test]
    fn deleted_ends_it() {
        assert_eq!(fold(&[created(), WorkspaceEvent::Deleted]), None);
    }

    #[test]
    fn column_pin_and_base_changes_apply() {
        let workspace = fold(&[
            created(),
            WorkspaceEvent::ColumnChanged {
                column: BoardColumn::InReview,
                rank: "V".to_owned(),
            },
            WorkspaceEvent::PinChanged { pinned: true },
            WorkspaceEvent::BaseChanged { base: None },
        ])
        .unwrap();

        assert_eq!(workspace.column, BoardColumn::InReview);
        assert_eq!(workspace.rank, "V");
        assert!(workspace.pinned);
        assert_eq!(workspace.base, None);
    }

    #[test]
    fn each_namer_leaves_its_own_name_state() {
        let named = |by| {
            fold(&[
                created(),
                WorkspaceEvent::Named {
                    name: Some(WorkspaceName::new("Dark mode").unwrap()),
                    branch: Some(BranchName::new("octocat/dark-mode").unwrap()),
                    by,
                },
            ])
            .unwrap()
        };
        let state = |placeholder, provisional, named| NameState {
            placeholder,
            provisional,
            named,
        };

        assert_eq!(
            named(NamedBy::Provisional).naming,
            state(false, true, false)
        );
        assert_eq!(named(NamedBy::Agent).naming, state(false, false, true));
        assert_eq!(named(NamedBy::User).naming, state(false, false, false));
        assert_eq!(named(NamedBy::User).name.as_str(), "Dark mode");
        assert_eq!(named(NamedBy::User).branch.as_str(), "octocat/dark-mode");
    }

    #[test]
    fn a_name_without_a_branch_keeps_the_branch() {
        let workspace = fold(&[
            created(),
            WorkspaceEvent::Named {
                name: Some(WorkspaceName::new("Dark mode").unwrap()),
                branch: None,
                by: NamedBy::User,
            },
        ])
        .unwrap();

        assert_eq!(workspace.branch.as_str(), "octocat/poulenc");
    }

    #[test]
    fn an_opened_session_is_recorded_once() {
        let session = "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d70".parse().unwrap();
        let opened = |model: &str| WorkspaceEvent::SessionOpened {
            session,
            harness: HarnessId::Fake,
            model: Some(model.to_owned()),
            thinking: None,
            harness_session: None,
            branch_of: None,
            modes: SessionModes::OFF,
            lineage: Lineage::ROOT,
            worktree: None,
        };

        let workspace = fold(&[created(), opened("fake/mix-a"), opened("fake/mix-b")]).unwrap();

        assert_eq!(
            workspace.sessions.get(&session),
            Some(&SessionRecord::opened(
                HarnessId::Fake,
                Some("fake/mix-a".to_owned())
            ))
        );
        assert_eq!(workspace.sessions.len(), 1);
    }

    #[test]
    fn a_promoted_sub_agent_becomes_a_root_of_its_own() {
        let parent = "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d70".parse().unwrap();
        let session = "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d72".parse().unwrap();
        let leaf = Lineage::spawned(
            parent,
            Some(&Lineage::spawned(
                parent,
                Some(&Lineage::ROOT),
                true,
                crate::control::SpawnKind::Child,
            )),
            true,
            crate::control::SpawnKind::Child,
        );
        assert_eq!(leaf.depth, 2);
        let opened = WorkspaceEvent::SessionOpened {
            session,
            harness: HarnessId::Fake,
            model: None,
            thinking: None,
            harness_session: None,
            branch_of: None,
            modes: SessionModes::OFF,
            lineage: leaf,
            worktree: None,
        };

        let workspace = fold(&[
            created(),
            opened,
            WorkspaceEvent::SessionPromoted { session },
        ])
        .unwrap();

        assert_eq!(workspace.sessions[&session].lineage, Lineage::ROOT);
    }

    #[test]
    fn a_sessions_later_events_change_its_record() {
        let session = "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d70".parse().unwrap();
        let thread = "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d71".parse().unwrap();
        let opened = WorkspaceEvent::SessionOpened {
            session,
            harness: HarnessId::Codex,
            model: None,
            thinking: None,
            harness_session: None,
            branch_of: None,
            // A stale spawn that states both opens in Plan Mode.
            modes: SessionModes {
                plan: true,
                afk: true,
            },
            lineage: Lineage::ROOT,
            worktree: None,
        };

        let inherited = fold(&[created(), opened.clone()]).unwrap();
        assert_eq!(
            inherited.sessions[&session].modes,
            SessionModes {
                plan: true,
                afk: false
            }
        );
        let workspace = fold(&[
            created(),
            opened,
            WorkspaceEvent::Mode(ModeEvent::ModesChanged {
                session,
                modes: SessionModes {
                    plan: false,
                    afk: true,
                },
            }),
            WorkspaceEvent::SessionHarnessStarted {
                session,
                harness_session: thread,
            },
            WorkspaceEvent::SessionResumable { session },
            WorkspaceEvent::SessionRenamed {
                session,
                name: "Parser".to_owned(),
            },
            WorkspaceEvent::SessionRead {
                session,
                through: TimelineSeq(7),
            },
            WorkspaceEvent::SessionRead {
                session,
                through: TimelineSeq(3),
            },
            WorkspaceEvent::SessionMoved {
                session,
                rank: "V".to_owned(),
            },
            WorkspaceEvent::SessionClosed {
                session,
                at: Some(1_700_000_000_000),
            },
            WorkspaceEvent::PermissionModeChanged {
                mode: Some(PermissionMode::ReadOnly),
            },
        ])
        .unwrap();

        let record = &workspace.sessions[&session];
        assert_eq!(record.harness_session, Some(thread));
        assert!(record.resumable);
        assert_eq!(record.name.as_deref(), Some("Parser"));
        assert_eq!(record.read_through, TimelineSeq(7));
        assert_eq!(record.rank, "V");
        assert!(record.closed);
        assert_eq!(record.closed_at, Some(1_700_000_000_000));
        assert!(record.modes.afk && !record.modes.plan);
        assert_eq!(workspace.permission_mode, Some(PermissionMode::ReadOnly));
    }

    #[test]
    fn a_project_is_registered_then_removed() {
        let (id, _) = ids();
        let registered = ProjectEvent::Registered {
            name: ProjectName::new("concierge").unwrap(),
            remote: Some("octocat/concierge".to_owned()),
        };

        let project = fold_project(None, id, &registered);

        assert_eq!(
            project,
            Some(Project {
                id,
                name: ProjectName::new("concierge").unwrap(),
                remote: Some("octocat/concierge".to_owned()),
            })
        );
        assert_eq!(fold_project(project, id, &ProjectEvent::Removed), None);
    }

    #[test]
    fn an_event_is_written_tagged_by_its_type() {
        let json = serde_json::to_value(WorkspaceEvent::PinChanged { pinned: true }).unwrap();

        assert_eq!(
            json,
            serde_json::json!({ "type": "pin_changed", "pinned": true })
        );
    }

    #[test]
    fn a_reopened_session_is_open_again_and_an_old_close_has_no_time() {
        let session = "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d70".parse().unwrap();
        let opened = WorkspaceEvent::SessionOpened {
            session,
            harness: HarnessId::Codex,
            model: None,
            thinking: None,
            harness_session: None,
            branch_of: None,
            modes: SessionModes::OFF,
            lineage: Lineage::ROOT,
            worktree: None,
        };
        // Written before the time was recorded.
        let old: WorkspaceEvent = serde_json::from_value(serde_json::json!({
            "type": "session_closed",
            "session": session,
        }))
        .unwrap();
        let closed = fold(&[created(), opened.clone(), old]).unwrap();
        assert!(closed.sessions[&session].closed);
        assert_eq!(closed.sessions[&session].closed_at, None);

        let reopened = fold(&[
            created(),
            opened,
            WorkspaceEvent::SessionClosed {
                session,
                at: Some(5),
            },
            WorkspaceEvent::SessionReopened { session },
        ])
        .unwrap();
        let record = &reopened.sessions[&session];
        assert!(!record.closed);
        assert_eq!(record.closed_at, None);
    }

    #[test]
    fn a_worktree_event_folds_into_the_workspaces_children_and_an_old_open_is_in_the_root() {
        use crate::bundle::GitOid;
        use crate::worktree::{WorktreeEvent, WorktreeName, WorktreeState};

        let worktree = "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d80".parse().unwrap();
        let cut = WorkspaceEvent::Worktree(WorktreeEvent::Cut {
            worktree,
            name: WorktreeName::new("Parser").unwrap(),
            slug: "parser".to_owned(),
            branch: BranchName::new("octocat/poulenc--parser").unwrap(),
            fork: GitOid::parse(&"a".repeat(40)).unwrap(),
            cut_by: None,
        });
        let discarded = WorkspaceEvent::Worktree(WorktreeEvent::Discarded { worktree });
        let workspace = fold(&[created(), cut.clone()]).unwrap();
        assert_eq!(workspace.live_children().count(), 1);
        let workspace = fold(&[created(), cut, discarded]).unwrap();
        assert_eq!(workspace.live_children().count(), 0);
        assert_eq!(
            workspace.children[&worktree].state,
            WorktreeState::Discarded
        );

        let session = "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d71".parse().unwrap();
        let old: WorkspaceEvent = serde_json::from_value(serde_json::json!({
            "type": "session_opened",
            "session": session,
            "harness": "fake",
            "model": null,
        }))
        .unwrap();
        let opened = fold(&[created(), old]).unwrap();
        assert_eq!(opened.sessions[&session].worktree, None);
    }
}
