//! GitHub and GitLab issues in the Issues view (ADR 0314): their rows, one in
//! full, an edit and what became of it. A forge is no Tracker account (ADR
//! 0253), so every [`TrackerIssue`] here has `account: None`.

use ensemblr_core::forge::Forge;
use ensemblr_core::integrations::{ContainerId, IssueContainer, Person, TrackerIssue};
use serde::{Deserialize, Serialize};

use super::info::{IssueDetail, SourceFreshness};

/// One GitHub or GitLab issue as the Issues view lists it.
///
/// # Remarks
///
/// The row's `issue` holds the signed-in user of the issue's host as
/// `viewer`, and as `assignee` that user when they are among the assignees,
/// else the first one. Its `container` is its repository's, as
/// [`ForgeRepository`] has it, its `takers` are the Projects on that
/// repository, and its `state` is `Open`, `Completed` or `Canceled` with an
/// empty `state_name`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ForgeIssueRow {
    /// The issue.
    pub issue: TrackerIssue,
    /// The forge's own id: GitHub's node id, GitLab's global id (ADR 0271).
    #[serde(default)]
    pub id: Option<String>,
}

/// A repository the Issues view can show and filter by, whether or not it has
/// a row.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ForgeRepository {
    /// Its forge.
    pub forge: Forge,
    /// Its identity as a row's `container`: `id` is `host/path` in lowercase,
    /// so every Machine gives one repository one id, `key` is the path and
    /// `name` the path's last segment.
    pub container: IssueContainer,
    /// The signed-in user its rows were read as. `None` when nobody is signed
    /// in there or nobody was asked, so rows held from another user are stale
    /// even when this answer has none.
    #[serde(default)]
    pub viewer: Option<String>,
}

/// The issues one Environment listed or found.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ForgeIssueList {
    /// The issues, the most recently updated first.
    #[serde(default)]
    pub rows: Vec<ForgeIssueRow>,
    /// Where each Project's source stands, as the Backlog says it, so a
    /// failed repository gets a banner.
    #[serde(default)]
    pub sources: Vec<SourceFreshness>,
    /// Every repository asked, one each, an empty or failed one included.
    #[serde(default)]
    pub repositories: Vec<ForgeRepository>,
    /// The repositories that have more issues than the rows say.
    #[serde(default)]
    pub cut: Vec<ContainerId>,
}

/// What a request for the listed issues answers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "answer", rename_all = "snake_case")]
pub enum ForgeListing {
    /// The list as it stands.
    List {
        /// Which state of the lists it is, to send with the request that
        /// follows it. It moves with every published change.
        revision: u64,
        /// The list.
        list: ForgeIssueList,
    },
    /// Nothing changed since the revision the request sent.
    Unchanged,
}

/// What the signed-in user may change on an issue.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ForgeIssueRights {
    /// Its title and description.
    pub text: bool,
    /// Whether it is open.
    pub state: bool,
    /// Who has it.
    pub assignees: bool,
}

/// One GitHub or GitLab issue in full.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ForgeIssueDetail {
    /// Its row, the same issue as `detail.issue`.
    pub row: ForgeIssueRow,
    /// Its description, comments and labels. A forge has no workflow state,
    /// so `state_id` and `state_name` are empty.
    pub detail: IssueDetail,
    /// Everyone who has it.
    #[serde(default)]
    pub assignees: Vec<Person>,
    /// Who may be given it: the repository's first hundred people, the
    /// signed-in user and whoever has it.
    #[serde(default)]
    pub assignable: Vec<Person>,
    /// What the signed-in user may change.
    #[serde(default)]
    pub may: ForgeIssueRights,
}

/// A text changed from what the user opened to what they wrote.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Edit {
    /// What the detail held; an issue without a description holds "".
    pub from: String,
    /// What it becomes.
    pub to: String,
}

/// One person given an issue, or taken off it; nobody else is touched.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AssigneeTick {
    /// Their [`Person::id`].
    pub id: String,
    /// Whether they have it afterwards.
    pub assigned: bool,
}

/// What an edit changes; a field left out stays.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ForgeIssuePatch {
    /// The title.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<Edit>,
    /// The description.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<Edit>,
    /// Whether it is open; closing it means completed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub open: Option<bool>,
    /// One assignee's tick.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assignee: Option<AssigneeTick>,
}

/// A field of an issue an edit can change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ForgeIssueField {
    /// The title.
    Title,
    /// The description.
    Description,
    /// Whether it is open.
    State,
    /// Who has it.
    Assignee,
}

/// What became of an edit. The answer carries the issue as it is now in every
/// case.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum ForgeIssueOutcome {
    /// All of it was saved.
    Saved,
    /// The forge took the edit and silently left some of it out.
    Partly {
        /// What it left out.
        dropped: Vec<ForgeIssueField>,
    },
    /// Nothing was written: someone else changed these since the `from` of the
    /// edit.
    Conflict {
        /// What they changed.
        changed: Vec<ForgeIssueField>,
    },
}
