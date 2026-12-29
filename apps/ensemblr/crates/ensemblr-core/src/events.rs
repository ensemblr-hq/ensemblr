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
        /// The pickup that created it, even when no Session started.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pickup: Option<crate::AutomationName>,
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
        pickup,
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
        pickup: *pickup,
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

/// Returns `workspace`'s pickup name, including legacy root lineage before a Project move.
fn pickup_name(workspace: &Workspace) -> Option<crate::AutomationName> {
    workspace.pickup.or_else(|| {
        workspace
            .sessions
            .values()
            .filter(|session| session.lineage.depth == 0)
            .filter_map(|session| session.lineage.automation)
            .find(|by| by.pickup && by.project == workspace.project)
            .map(|by| by.automation)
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
            pickup: pickup_name(&workspace),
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
mod tests;
