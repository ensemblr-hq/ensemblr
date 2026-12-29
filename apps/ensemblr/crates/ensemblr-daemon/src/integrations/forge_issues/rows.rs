//! An issue as either forge gives it, and the row the Issues view shows for
//! it (ADR 0314).

use ensemblr_core::forge::Forge;
use ensemblr_core::integrations::{IssueState, Person, TrackerIssue, TrackerKey};
use ensemblr_protocol::ForgeIssueRow;
use serde::Deserialize;

use super::index::Repository;

/// One issue, whichever call gave it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Issue {
    /// Its number, GitLab's `iid`.
    pub(super) number: u64,
    /// The forge's own id (ADR 0271).
    pub(super) id: Option<String>,
    /// Its title.
    pub(super) title: String,
    /// Its page.
    pub(super) url: String,
    /// RFC 3339.
    pub(super) updated_at: String,
    /// Open, completed or canceled.
    pub(super) state: IssueState,
    /// Everyone who has it, by login.
    pub(super) assignees: Vec<Person>,
}

impl Issue {
    /// The row of this issue of `repository`, as `viewer` sees it.
    pub(super) fn row(&self, repository: &Repository, viewer: &str) -> ForgeIssueRow {
        let repo = &repository.repo;
        let key = match repo.forge {
            Forge::Github => TrackerKey::Github {
                repo: repo.path.clone(),
                number: self.number,
            },
            Forge::Gitlab => TrackerKey::Gitlab {
                repo: repo.host_path(),
                iid: self.number,
            },
        };
        let assignee = self
            .assignees
            .iter()
            .find(|person| person.id == viewer)
            .or_else(|| self.assignees.first())
            .cloned();
        ForgeIssueRow {
            issue: TrackerIssue {
                key,
                identifier: format!("#{}", self.number),
                title: self.title.clone(),
                url: self.url.clone(),
                container: Some(repository.container()),
                project_name: None,
                priority: 0,
                state: self.state,
                state_name: String::new(),
                assignee,
                viewer: Some(viewer.to_owned()),
                owner: None,
                account: None,
                takers: repository.projects.clone(),
                updated_at: self.updated_at.clone(),
            },
            id: self.id.clone(),
        }
    }
}

/// The number a row shows.
pub(super) fn number(row: &ForgeIssueRow) -> u64 {
    match row.issue.key {
        TrackerKey::Github { number, .. } => number,
        TrackerKey::Gitlab { iid, .. } => iid,
        TrackerKey::Linear { .. } | TrackerKey::Kaneo { .. } => 0,
    }
}

/// A person of a forge: their login, and their name when they have one.
#[derive(Debug, Clone, Default, Deserialize)]
pub(super) struct User {
    /// GitHub calls it `login`, GitLab `username`.
    #[serde(alias = "username")]
    pub(super) login: String,
    /// Their display name, if they set one.
    #[serde(default)]
    pub(super) name: Option<String>,
    /// GitLab's numeric id; GitHub's is left out.
    #[serde(default, deserialize_with = "numeric")]
    pub(super) id: Option<u64>,
}

impl User {
    /// As the Issues view names them: by login, which is what a write takes.
    pub(super) fn person(&self) -> Person {
        let name = self.name.as_deref().filter(|name| !name.is_empty());
        Person {
            id: self.login.clone(),
            name: name.unwrap_or(&self.login).to_owned(),
        }
    }
}

/// An id that is a number on GitLab and a string on GitHub: the number, or
/// none.
fn numeric<'de, D: serde::Deserializer<'de>>(read: D) -> Result<Option<u64>, D::Error> {
    Ok(serde_json::Value::deserialize(read)?.as_u64())
}

/// Everyone in `users`.
pub(super) fn people(users: &[User]) -> Vec<Person> {
    users.iter().map(User::person).collect()
}

/// GitHub's state words, in either case: closed is completed unless it was
/// closed as not planned or as a duplicate.
pub(super) fn github_state(state: &str, reason: Option<&str>) -> IssueState {
    if state.eq_ignore_ascii_case("open") {
        return IssueState::Open;
    }
    match reason {
        Some(reason)
            if reason.eq_ignore_ascii_case("not_planned")
                || reason.eq_ignore_ascii_case("duplicate") =>
        {
            IssueState::Canceled
        }
        _ => IssueState::Completed,
    }
}

/// A row of `gh issue list --json`.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct GhListed {
    number: u64,
    #[serde(default)]
    id: Option<String>,
    title: String,
    url: String,
    updated_at: String,
    #[serde(default)]
    assignees: Vec<User>,
}

impl From<GhListed> for Issue {
    /// The list asks for open issues alone.
    fn from(row: GhListed) -> Self {
        Self {
            number: row.number,
            id: row.id,
            title: row.title,
            url: row.url,
            updated_at: row.updated_at,
            state: IssueState::Open,
            assignees: people(&row.assignees),
        }
    }
}

/// An issue of GitHub's REST API, as a search finds it and a write answers.
#[derive(Deserialize)]
pub(super) struct GhRest {
    pub(super) number: u64,
    #[serde(default)]
    node_id: Option<String>,
    title: String,
    html_url: String,
    updated_at: String,
    state: String,
    #[serde(default)]
    state_reason: Option<String>,
    #[serde(default)]
    assignees: Vec<User>,
    #[serde(default)]
    pub(super) body: Option<String>,
    /// Set on a pull request, which the search and REST mix in.
    #[serde(default)]
    pub(super) pull_request: Option<serde_json::Value>,
}

impl From<&GhRest> for Issue {
    /// The issue a search hit or a write's answer holds.
    fn from(row: &GhRest) -> Self {
        Self {
            number: row.number,
            id: row.node_id.clone(),
            title: row.title.clone(),
            url: row.html_url.clone(),
            updated_at: row.updated_at.clone(),
            state: github_state(&row.state, row.state_reason.as_deref()),
            assignees: people(&row.assignees),
        }
    }
}

/// An issue of GitLab's REST API.
#[derive(Deserialize)]
pub(super) struct GitlabIssue {
    #[serde(default)]
    id: Option<u64>,
    pub(super) iid: u64,
    title: String,
    web_url: String,
    updated_at: String,
    state: String,
    /// `issue`, `incident`, `task` or `test_case`.
    #[serde(default)]
    pub(super) issue_type: Option<String>,
    #[serde(default)]
    pub(super) assignees: Vec<User>,
    #[serde(default, rename = "_links")]
    links: Option<Links>,
}

/// The addresses GitLab gives beside an issue.
#[derive(Deserialize)]
struct Links {
    #[serde(default)]
    closed_as_duplicate_of: Option<String>,
}

impl GitlabIssue {
    /// Whether it is an issue proper, not a task or an incident.
    pub(super) fn is_issue(&self) -> bool {
        self.issue_type
            .as_deref()
            .is_none_or(|kind| kind == "issue")
    }
}

impl From<&GitlabIssue> for Issue {
    /// GitLab gives no reason for a closed issue but a duplicate's link.
    fn from(row: &GitlabIssue) -> Self {
        let duplicate = row
            .links
            .as_ref()
            .is_some_and(|links| links.closed_as_duplicate_of.is_some());
        let state = match row.state.as_str() {
            "opened" => IssueState::Open,
            _ if duplicate => IssueState::Canceled,
            _ => IssueState::Completed,
        };
        Self {
            number: row.iid,
            id: row.id.map(|id| id.to_string()),
            title: row.title.clone(),
            url: row.web_url.clone(),
            updated_at: row.updated_at.clone(),
            state,
            assignees: people(&row.assignees),
        }
    }
}
