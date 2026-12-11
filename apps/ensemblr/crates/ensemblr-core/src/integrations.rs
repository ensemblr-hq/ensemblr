//! Phase 14's domain (frozen in step 0): Linear's and Infisical's account
//! ids on this Machine, the Tracker issues the Board's Backlog shows, team
//! scoping, workflow states, and Secret scopes and names. Pure, no I/O.
//!
//! Accounts are this Machine's and never travel (ADR 0113): what syncs, a
//! Workspace's [`crate::Tracker::Linear`], names Linear's organization, and
//! each Machine finds its own account for it.

use serde::{Deserialize, Serialize};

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
    SignInId
}

crate::id::as_string!(LinearAccountId, InfisicalAccountId, SignInId);

/// An id Linear gave: opaque text, compared exactly.
macro_rules! linear_id {
    ($($(#[$doc:meta])* $name:ident),* $(,)?) => {$(
        $(#[$doc])*
        #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        #[serde(transparent)]
        pub struct $name(String);

        impl $name {
            /// Linear's `id`.
            #[must_use]
            pub fn new(id: impl Into<String>) -> Self {
                Self(id.into())
            }

            /// It, as Linear spells it.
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

linear_id!(
    /// A Linear organization (a workspace, in Linear's own words).
    LinearOrganizationId,
    /// A Linear issue's id (not its `ENG-1` identifier).
    LinearIssueId,
    /// A Linear team's id (not its `ENG` key).
    LinearTeamId,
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

/// Which tracker an issue is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IssueSource {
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
    /// The state of Linear's workflow type `kind`; `None` for one it
    /// doesn't know, which every rule treats as unsafe.
    #[must_use]
    pub fn of_linear(kind: &str) -> Option<Self> {
        Some(match kind {
            "triage" => Self::Triage,
            "backlog" => Self::Backlog,
            "unstarted" => Self::Unstarted,
            "started" => Self::Started,
            "completed" => Self::Completed,
            "canceled" => Self::Canceled,
            _ => return None,
        })
    }

    /// Whether it is done with: completed or canceled.
    #[must_use]
    pub const fn is_terminal(self) -> bool {
        matches!(self, Self::Completed | Self::Canceled)
    }
}

/// A person on an issue.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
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

/// A Tracker issue as the Backlog, the picker and the Linear view list
/// it: no description, no comments.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrackerIssue {
    /// What names it.
    pub key: TrackerKey,
    /// `TSC-326`, or `#42`.
    pub identifier: String,
    /// Its title.
    pub title: String,
    /// Its page.
    pub url: String,
    /// Its Linear team.
    pub team: Option<TeamRef>,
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
    /// Its Linear organization's name, the tag merged lists carry.
    pub organization_name: Option<String>,
    /// The Linear account on this Machine it came through.
    pub account: Option<LinearAccountId>,
    /// The Projects whose repositories take it ([`takers`]); a GitHub
    /// issue's is its own Project's.
    pub takers: Vec<ProjectId>,
    /// When it last changed, RFC 3339.
    pub updated_at: String,
}

/// Whether `teams`, a repository's `[linear] teams`, claims `team`: a key
/// matches case-insensitively, an id exactly.
#[must_use]
pub fn team_claims(teams: &[String], team: &TeamRef) -> bool {
    teams
        .iter()
        .any(|named| *named == team.id.as_str() || named.eq_ignore_ascii_case(&team.key))
}

/// The Projects that take an issue of `team`, from each Project's
/// `[linear] teams`: one that names none (or isn't set) takes every
/// issue. An issue no Project takes stays off the Backlog.
#[must_use]
pub fn takers<'a>(
    repos: impl IntoIterator<Item = (ProjectId, Option<&'a [String]>)>,
    team: &TeamRef,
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
    /// Its workflow type, as Linear spells it ([`IssueState::of_linear`]).
    #[serde(rename = "type")]
    pub kind: String,
    /// Where the team's board puts it.
    pub position: f64,
}

/// The state a merge moves a team's issue to: a completed one, the one
/// named Done if there is one, else the first by position.
#[must_use]
pub fn completed_state(states: &[WorkflowState]) -> Option<&WorkflowState> {
    let completed = states.iter().filter(|state| state.kind == "completed");
    completed
        .clone()
        .find(|state| state.name.eq_ignore_ascii_case("done"))
        .or_else(|| completed.min_by(|a, b| a.position.total_cmp(&b.position)))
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
