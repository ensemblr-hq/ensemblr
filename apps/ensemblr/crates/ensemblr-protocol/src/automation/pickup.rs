//! What issue pickup says of itself (ADR 0275): how a block stands, and the
//! record of one run. Neither holds an issue's title or body.

use ensemblr_core::automation::pickup::{PickupLimit, PickupScope};
use ensemblr_core::integrations::IssueSource;
use ensemblr_core::{SessionId, WorkspaceId};
use serde::{Deserialize, Serialize};

use crate::failure::Failure;
use crate::integrations::SourceProblem;

/// How a pickup block stands on this Environment.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PickupStatus {
    /// The scope the checkout declares.
    pub scope: PickupScope,
    /// The limit in force: this Environment's own, else the block's
    /// `max_active`.
    pub limit: PickupLimit,
    /// What keeps issues from being found: the trackers without a scope or an
    /// account now, and what the latest run met.
    pub notices: Vec<PickupNotice>,
}

/// The repository the pickups of a Project read their forge issues from, as
/// the daemon last worked it out.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum PickupRepository {
    /// It was read.
    Read {
        /// `host/owner/name`; `None` when the forge is off or the remote is
        /// nowhere.
        name: Option<String>,
    },
    /// It can't be told which one it is, for this reason.
    Unknown {
        /// The notice a run would record.
        why: PickupNotice,
    },
}

/// The record of one pickup run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PickupReport {
    /// The ready marker the run looked for.
    pub marker: String,
    /// The issues it started, or was starting when it stopped.
    pub started: Vec<PickedUp>,
    /// The first issues it left out.
    pub left_out: Vec<LeftOut>,
    /// How many more it left out than `left_out` holds.
    pub more_left_out: u32,
    /// What it met while looking.
    pub notices: Vec<PickupNotice>,
}

/// An issue, named without its title.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PickupIssue {
    /// Its tracker.
    pub source: IssueSource,
    /// `ENG-1` or `#42`.
    pub identifier: String,
    /// Its page.
    pub url: String,
}

/// An issue a run made a Workspace and a Session for. The issues of a batch
/// share theirs (ADR 0281).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PickedUp {
    /// The issue.
    pub issue: PickupIssue,
    /// The Workspace made for it.
    pub workspace: WorkspaceId,
    /// The Session started in it.
    pub session: SessionId,
    /// How far the start got.
    pub state: PickedUpState,
}

/// How far the start of a picked-up issue got.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum PickedUpState {
    /// The Workspace or the Session is being made.
    Starting,
    /// The Session has its first message.
    Started,
    /// The Workspace was made and the Session wasn't started.
    NotStarted {
        /// Why.
        why: StartProblem,
    },
}

/// An issue a run didn't start.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LeftOut {
    /// The issue.
    pub issue: PickupIssue,
    /// Why.
    pub reason: LeftOutReason,
}

/// Why a run didn't start an issue.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "reason", rename_all = "snake_case")]
pub enum LeftOutReason {
    /// A live Workspace came from it.
    Taken {
        /// That Workspace.
        workspace: WorkspaceId,
    },
    /// As many Sessions were at work as the limit allows, or, for a batch block,
    /// it waits for the next run.
    OverLimit,
    /// Its Workspace couldn't be made.
    NotCreated {
        /// Why.
        failure: Failure,
    },
    /// The daemon stopped before the Workspace was recorded.
    Interrupted,
}

/// Why a Workspace's Session didn't start.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "problem", rename_all = "snake_case")]
pub enum StartProblem {
    /// The daemon refused to open it.
    Failed {
        /// Why.
        failure: Failure,
    },
    /// The daemon stopped first.
    Interrupted,
}

/// What a tracker lacked, or did, while issues were looked for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "notice", rename_all = "snake_case")]
pub enum PickupNotice {
    /// It is connected, and the repository names no team or project of it: its
    /// list there can't be read, or it names none of any other tracker either.
    NoScope {
        /// The tracker.
        tracker: IssueSource,
    },
    /// It is connected, and the user's pick of its Issue links can't be read.
    LinksUnreadable {
        /// The tracker.
        tracker: IssueSource,
    },
    /// The repository scopes it, and no account is connected.
    NotConnected {
        /// The tracker.
        tracker: IssueSource,
    },
    /// A team or project key names one in more than one organization, so it
    /// was skipped.
    Ambiguous {
        /// The tracker.
        tracker: IssueSource,
        /// The key.
        key: String,
    },
    /// A link names a team or a project that no connected account knows, so
    /// nothing is taken by it.
    UnknownLink {
        /// The tracker.
        tracker: IssueSource,
        /// The name the link carries.
        name: String,
    },
    /// No tracker that was searched has a status or a label of the ready
    /// marker.
    UnknownMarker {
        /// The marker.
        marker: String,
        /// The trackers that were searched.
        trackers: Vec<IssueSource>,
    },
    /// The pickup was turned on for another repository than its forge issues
    /// come from now, so it is off and nothing was started.
    RepositoryChanged {
        /// `host/owner/name` it was turned on for; `None` when none was read.
        approved: Option<String>,
        /// The one a run found; `None` when none is read.
        now: Option<String>,
    },
    /// `git.forge` is `auto` and nothing told which forge the repository's
    /// remote is on, so its issues weren't read.
    ForgeUnknown,
    /// It couldn't be read.
    Unread {
        /// The tracker.
        tracker: IssueSource,
        /// Why.
        problem: SourceProblem,
    },
    /// It has more issues than one look reads.
    Truncated {
        /// The tracker.
        tracker: IssueSource,
    },
}
