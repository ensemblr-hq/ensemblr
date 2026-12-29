//! Stable control reply and write shapes, independent of the protocol.
use ensemblr_core::integrations::LinearProjectRef;
use serde::Serialize;

/// An issue, as an op shows it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Issue {
    pub(crate) id: String,
    pub(crate) identifier: String,
    pub(crate) title: String,
    pub(crate) team_id: String,
    /// The team key for matching a Project's Issue links.
    #[serde(skip)]
    pub(crate) team_key: String,
    /// Its Linear project, for the same.
    #[serde(skip)]
    pub(crate) project: Option<LinearProjectRef>,
    pub(crate) state_id: String,
    pub(crate) state: Option<String>,
    pub(crate) assignee_id: Option<String>,
    pub(crate) priority: u8,
    pub(crate) url: Option<String>,
    pub(crate) account_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) description: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) cycle: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) comments: Vec<IssueComment>,
    /// Labels that could not be attached after the issue was created.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) failed_labels: Vec<String>,
    /// Its parent, as a detail read finds it; `get_issue` alone answers it.
    #[serde(skip)]
    pub(crate) parent: Option<Parent>,
    /// The instance answers no task relations, so `parent` says nothing.
    #[serde(skip)]
    pub(crate) parent_unavailable: bool,
}

/// The issue another one is a sub-issue of.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct Parent {
    pub(crate) id: String,
    pub(crate) identifier: String,
}

/// A comment on an issue.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct IssueComment {
    pub(crate) id: String,
    pub(crate) body: String,
    pub(crate) author: Option<String>,
    pub(crate) created_at: String,
}

/// A workflow state.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct WorkflowState {
    pub(crate) id: String,
    pub(crate) name: String,
    /// Linear's workflow type (`backlog`, `unstarted`, `started`,
    /// `completed`, `canceled`, `triage`); `None` when the row carries none.
    #[serde(rename = "type")]
    pub(crate) kind: Option<String>,
    pub(crate) team_id: String,
}

/// A team, or a Kaneo numbering project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Team {
    pub(crate) id: String,
    /// The key a Project's `[linear] teams` names a Linear team by; a Kaneo
    /// numbering project has none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) key: Option<String>,
    pub(crate) name: String,
}

/// A user, a project or a label.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Named {
    pub(crate) id: String,
    pub(crate) name: String,
}

/// One account's tables.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Metadata {
    pub(crate) states: Vec<WorkflowState>,
    pub(crate) teams: Vec<Team>,
    pub(crate) users: Vec<Named>,
    pub(crate) projects: Vec<Named>,
    pub(crate) labels: Vec<Named>,
    /// The user the account is authorized as.
    pub(crate) viewer: Option<String>,
    /// Whether a table stops at its page with more left in Linear.
    pub(crate) truncated: bool,
}

/// A new issue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct NewIssue {
    pub(crate) team_id: String,
    pub(crate) title: String,
    pub(crate) description: Option<String>,
    pub(crate) state_id: Option<String>,
    pub(crate) assignee_id: Option<String>,
    pub(crate) priority: Option<u8>,
    pub(crate) label_ids: Vec<String>,
    pub(crate) project_id: Option<String>,
}

/// What an update changes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Change {
    /// Resolved id of the original issue; linked before moving this issue.
    pub(crate) duplicate_of: Option<String>,
    pub(crate) state_id: Option<String>,
    pub(crate) assignee_id: Option<String>,
    pub(crate) priority: Option<u8>,
    pub(crate) title: Option<String>,
    pub(crate) description: Option<String>,
    /// The parent's id; empty detaches. Sent alone, after the other fields.
    pub(crate) parent_id: Option<String>,
}

/// Why the backend couldn't answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Trouble {
    /// The duplicate relation succeeded, but the following move failed.
    DuplicateLinkedMoveFailed,
    /// The account isn't connected, or must be authorized again.
    NotConnected,
    /// What was named isn't there.
    NotFound,
    /// Linear refused the account the call.
    PermissionDenied,
    /// Linear limits the rate; when to come back, if it said.
    RateLimited { retry_after_s: Option<u64> },
    /// Linear couldn't be reached.
    Network,
    /// Linear refused the call's ids or values.
    InvalidRequest,
}
