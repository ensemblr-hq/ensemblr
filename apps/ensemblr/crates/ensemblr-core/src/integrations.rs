//! Phase 14's domain (frozen in step 0): Linear's and Infisical's account
//! ids on this Machine, the Tracker issues the Board's Backlog shows, team
//! scoping, workflow states, and Secret scopes and names. Pure, no I/O.
//!
//! Accounts are this Machine's and never travel (ADR 0113): what syncs, a
//! Workspace's [`crate::Tracker::Linear`], names Linear's organization, and
//! each Machine finds its own account for it.

use serde::{Deserialize, Serialize};

mod account;
pub mod kaneo;
mod wire;
pub use kaneo::{KaneoColumn, KaneoProjectClaim, KaneoStates};

use crate::{ProjectId, WorkspaceId};

ensemblr_base::id! {
    /// A Linear account on this Machine: one per organization, local,
    /// never synced.
    LinearAccountId
}

ensemblr_base::id! {
    /// A Machine Identity on this Machine.
    InfisicalAccountId
}

ensemblr_base::id! {
    /// One Linear sign-in, from its URL to its callback.
    #[derive(Default)]
    SignInId
}

ensemblr_base::id! {
    /// A Kaneo account local to this Machine.
    #[derive(Default)]
    KaneoAccountId
}
crate::id::as_string!(
    LinearAccountId,
    KaneoAccountId,
    InfisicalAccountId,
    SignInId
);

/// A shared account selector: legacy scalar Linear id or tagged Kaneo id.
pub type IssueAccountId = TrackerAccountRef;

/// Opaque text identifying the Linear team or Kaneo project that numbers an issue.
pub type ContainerId = String;

/// A Tracker account local to this Machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(into = "account::Wire", from = "account::Wire")]
pub enum TrackerAccountRef {
    /// A Linear account.
    Linear(LinearAccountId),
    /// A Kaneo account.
    Kaneo(KaneoAccountId),
}

/// The container that numbers an issue.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct IssueContainer {
    /// Its opaque id.
    pub id: String,
    /// Its numbering prefix.
    pub key: String,
    /// Its display name; old Linear wire data does not carry it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
}

impl From<TeamRef> for IssueContainer {
    /// Converts the legacy team `team` to a container without a display name.
    fn from(team: TeamRef) -> Self {
        Self {
            id: team.id.to_string(),
            key: team.key,
            name: String::new(),
        }
    }
}

/// The organization that owns an issue.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IssueOwner {
    /// Its opaque id, unavailable in the legacy owner field.
    pub id: String,
    /// Its display name.
    pub name: String,
}

impl From<String> for IssueOwner {
    /// Converts the legacy owner `name` to an owner with no separate id.
    fn from(name: String) -> Self {
        Self {
            id: String::new(),
            name,
        }
    }
}

impl From<IssueOwner> for String {
    /// Returns `owner`'s display name in the legacy wire shape.
    fn from(owner: IssueOwner) -> Self {
        owner.name
    }
}

/// Controls and operations a Tracker account supports.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each flag advertises an independent Tracker capability"
)]
pub struct IssueCapabilities {
    /// Filter by label.
    pub label_filter: bool,
    /// Filter by assignee.
    pub assignee_filter: bool,
    /// Search issue text.
    pub search: bool,
    /// Create issues.
    pub create: bool,
    /// Change workflow state.
    pub update_state: bool,
    /// Filter by container.
    pub container_filter: bool,
    /// Change the assignee.
    pub update_assignee: bool,
    /// Change the priority.
    pub update_priority: bool,
    /// Read and write comments.
    pub comments: bool,
    /// Fetch issue assets.
    pub assets: bool,
}

impl IssueCapabilities {
    /// What Linear supports: every control and operation.
    pub const LINEAR: Self = Self {
        label_filter: true,
        assignee_filter: true,
        search: true,
        create: true,
        update_state: true,
        container_filter: true,
        update_assignee: true,
        update_priority: true,
        comments: true,
        assets: true,
    };
}

/// An id Linear gave: opaque text, compared exactly.
macro_rules! tracker_id {
    ($($(#[$doc:meta])* $name:ident),* $(,)?) => {$(
        $(#[$doc])*
        #[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        #[serde(transparent)]
        pub struct $name(String);

        impl $name {
            /// Wraps the remote `id`, returning its typed identity.
            #[must_use]
            pub fn new(id: impl Into<String>) -> Self {
                Self(id.into())
            }

            /// Returns the remote id as text.
            #[must_use]
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl ::std::fmt::Display for $name {
            fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
                f.write_str(&self.0)
            }
        }
    )*};
}

tracker_id!(
    /// A Linear organization (a workspace, in Linear's own words).
    LinearOrganizationId,
    /// A Linear issue's id (not its `ENG-1` identifier).
    LinearIssueId,
    /// A Linear team's id (not its `ENG` key).
    LinearTeamId,
    /// A Kaneo organization id.
    KaneoOrganizationId,
    /// A Kaneo project id.
    KaneoProjectId,
    /// A Kaneo issue id.
    KaneoIssueId,
);

/// A Linear issue as a Workspace's [`crate::Tracker::Linear`] names it, on
/// every Machine.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct LinearIssueRef {
    /// Its organization.
    pub organization: LinearOrganizationId,
    /// Its id.
    pub issue: LinearIssueId,
    /// `ENG-1`.
    pub identifier: String,
    /// Its team.
    pub team: LinearTeamId,
}

/// A Kaneo issue shared between Machines, without a local account id.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct KaneoIssueRef {
    /// Its organization.
    pub organization: KaneoOrganizationId,
    /// Its opaque issue id.
    pub issue: KaneoIssueId,
    /// Its issue key, such as KAN-12.
    pub key: String,
    /// Its numbering project.
    pub project: KaneoProjectId,
}

/// Which tracker an issue is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IssueSource {
    /// Kaneo.
    Kaneo,
    /// Linear.
    Linear,
    /// GitHub, through `gh`.
    Github,
    /// GitLab, through `glab`.
    Gitlab,
}

/// What names a Tracker issue on every Machine: Linear's by organization
/// and id, GitHub's by repository and number, GitLab's by `host/path` and iid.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "source", rename_all = "snake_case")]
pub enum TrackerKey {
    /// A Kaneo issue, identified within its organization.
    Kaneo {
        /// Its organization.
        organization: KaneoOrganizationId,
        /// Its issue key.
        key: String,
    },
    /// A Linear issue.
    Linear {
        /// Its organization.
        organization: LinearOrganizationId,
        /// Its id.
        issue: LinearIssueId,
    },
    /// A GitHub issue.
    Github {
        /// `owner/name`.
        repo: String,
        /// Its number.
        number: u64,
    },
    /// A GitLab issue.
    Gitlab {
        /// `host/path`, every namespace segment included.
        repo: String,
        /// Its project-scoped number (`iid`), not GitLab's global id.
        iid: u64,
    },
}

impl TrackerKey {
    /// Which tracker.
    #[must_use]
    pub const fn source(&self) -> IssueSource {
        match self {
            Self::Linear { .. } => IssueSource::Linear,
            Self::Kaneo { .. } => IssueSource::Kaneo,
            Self::Github { .. } => IssueSource::Github,
            Self::Gitlab { .. } => IssueSource::Gitlab,
        }
    }
}

/// Where an issue stands: Linear's workflow types, and GitHub's open.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IssueState {
    /// Linear's `triage`.
    Triage,
    /// Linear's `backlog`.
    Backlog,
    /// Linear's `unstarted`.
    Unstarted,
    /// Linear's `started`.
    Started,
    /// Linear's `completed`.
    Completed,
    /// Linear's `canceled`.
    Canceled,
    /// An open GitHub issue.
    Open,
}

impl IssueState {
    /// Whether it is done with: completed or canceled.
    #[must_use]
    pub const fn is_terminal(self) -> bool {
        matches!(self, Self::Completed | Self::Canceled)
    }
}

/// A person on an issue.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Person {
    /// The tracker's id: Linear's user id, GitHub's login.
    pub id: String,
    /// The name it shows.
    pub name: String,
}

/// A Linear team: its id and its key.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TeamRef {
    /// Its id.
    pub id: LinearTeamId,
    /// Its key, `ENG`.
    pub key: String,
}

/// A Tracker issue as the Backlog, the picker and the Issues view list
/// it: no description, no comments.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TrackerIssue {
    /// What names it.
    pub key: TrackerKey,
    /// `TSC-326`, or `#42`.
    pub identifier: String,
    /// Its title.
    pub title: String,
    /// Its page.
    pub url: String,
    /// Its numbering container, encoded as the legacy Linear team.
    #[serde(rename = "team")]
    pub container: Option<IssueContainer>,
    /// Its Linear project's name.
    pub project_name: Option<String>,
    /// 0 (none) to 4 (low), Linear's scale; 0 for GitHub.
    pub priority: u8,
    /// Where it stands.
    pub state: IssueState,
    /// Its Linear workflow state's own name, `In Review`; empty for a
    /// GitHub issue, and for a row cached before names were kept.
    #[serde(default)]
    pub state_name: String,
    /// Who has it.
    pub assignee: Option<Person>,
    /// The tracker's id of the user the account that listed it is signed in
    /// as, on the daemon that listed it; `None` where no account did
    /// (GitHub, GitLab).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub viewer: Option<String>,
    /// Its owner, encoded as the legacy Linear organization name.
    #[serde(rename = "organization_name", serialize_with = "wire::owner")]
    pub owner: Option<IssueOwner>,
    /// The Linear account on this Machine it came through.
    pub account: Option<TrackerAccountRef>,
    /// The Projects whose repositories take it ([`takers`]); a GitHub
    /// issue's is its own Project's.
    pub takers: Vec<ProjectId>,
    /// When it last changed, RFC 3339.
    pub updated_at: String,
}

impl TrackerIssue {
    /// Returns whether the account that listed it is its assignee's: the
    /// user's own issue.
    ///
    /// # Remarks
    ///
    /// Each row carries its own account's user, so a list from another
    /// Machine reads the same "Me" without this Machine's sign-ins.
    #[must_use]
    pub fn is_mine(&self) -> bool {
        self.viewer.as_ref().is_some_and(|viewer| {
            self.assignee
                .as_ref()
                .is_some_and(|held| held.id == *viewer)
        })
    }
}

/// A numbering container whose key or exact id can be claimed by a repository.
pub trait ClaimedContainer {
    /// Returns this container's opaque id as text.
    fn claim_id(&self) -> &str;
    /// Returns this container's numbering key.
    fn claim_key(&self) -> &str;
}

impl ClaimedContainer for TeamRef {
    /// Returns the Linear team's exact id.
    fn claim_id(&self) -> &str {
        self.id.as_str()
    }
    /// Returns the Linear team's numbering key.
    fn claim_key(&self) -> &str {
        &self.key
    }
}

/// The Kaneo project that numbers an issue.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KaneoProjectRef {
    /// Its exact id.
    pub id: KaneoProjectId,
    /// Its numbering key.
    pub key: String,
}
impl ClaimedContainer for KaneoProjectRef {
    /// Returns the Kaneo project's exact id.
    fn claim_id(&self) -> &str {
        self.id.as_str()
    }
    /// Returns the Kaneo project's numbering key.
    fn claim_key(&self) -> &str {
        &self.key
    }
}

/// Whether `teams`, a repository's `[linear] teams`, claims `team`: a key
/// matches case-insensitively, an id exactly.
#[must_use]
pub fn team_claims(teams: &[String], team: &impl ClaimedContainer) -> bool {
    teams
        .iter()
        .any(|named| *named == team.claim_id() || named.eq_ignore_ascii_case(team.claim_key()))
}

/// The Projects that take an issue of `team`, from each Project's
/// `[linear] teams`: one that names none (or isn't set) takes every
/// issue. An issue no Project takes stays off the Backlog.
#[must_use]
pub fn takers<'a>(
    repos: impl IntoIterator<Item = (ProjectId, Option<&'a [String]>)>,
    team: &impl ClaimedContainer,
) -> Vec<ProjectId> {
    repos
        .into_iter()
        .filter(|(_, teams)| match teams {
            Some(teams) if !teams.is_empty() => team_claims(teams, team),
            _ => true,
        })
        .map(|(project, _)| project)
        .collect()
}

/// A Linear workflow state.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WorkflowState {
    /// Its id.
    pub id: String,
    /// Its name: `Done`.
    pub name: String,
    /// Its workflow type, as Linear spells it (mapped by the daemon).
    #[serde(rename = "type")]
    pub kind: String,
    /// Where the team's board puts it.
    pub position: f64,
}

/// Where a secret environment variable applies; the narrower wins.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "scope", content = "id", rename_all = "snake_case")]
pub enum SecretScope {
    /// Every Workspace.
    App,
    /// One Project's Workspaces.
    Repository(ProjectId),
    /// One Workspace.
    Workspace(WorkspaceId),
}

/// Why a name can't be an environment variable's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EnvNameProblem {
    /// It is empty.
    Empty,
    /// It isn't `[A-Za-z_][A-Za-z0-9_]*`.
    Charset,
    /// It starts with `ENSEMBLR_`, which Ensemblr sets itself.
    Reserved,
}

/// Whether `name` may name a secret environment variable.
///
/// # Errors
///
/// The [`EnvNameProblem`].
pub fn valid_env_name(name: &str) -> Result<(), EnvNameProblem> {
    let mut chars = name.chars();
    let first = chars.next().ok_or(EnvNameProblem::Empty)?;
    let charset = (first.is_ascii_alphabetic() || first == '_')
        && chars.all(|char| char.is_ascii_alphanumeric() || char == '_');
    if !charset {
        return Err(EnvNameProblem::Charset);
    }
    if name.starts_with("ENSEMBLR_") {
        return Err(EnvNameProblem::Reserved);
    }
    Ok(())
}

#[cfg(test)]
mod tests;
