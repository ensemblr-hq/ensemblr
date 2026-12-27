//! What Linear's answers hold, as the documents in [`crate::queries`] ask
//! for them. Plain rows; the daemon decides what they mean.

use serde::{Deserialize, Serialize};

/// A list of nodes.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Nodes<T> {
    /// The nodes.
    pub nodes: Vec<T>,
    /// Where the page ends, when the document asks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page_info: Option<PageInfo>,
}

impl<T> Nodes<T> {
    /// Whether Linear said another page follows.
    #[must_use]
    pub fn has_next_page(&self) -> bool {
        self.page_info
            .as_ref()
            .is_some_and(|page| page.has_next_page)
    }
}

/// A user.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct User {
    /// Linear's id.
    pub id: String,
    /// The name it shows.
    pub name: String,
}

/// Something only named.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Named {
    /// Linear's id.
    pub id: String,
    /// Its name.
    pub name: String,
}

/// A name alone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NameOnly {
    /// The name.
    pub name: Option<String>,
}

/// The project an issue is in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectRef {
    /// Its id; `None` in a row cached before ids were kept.
    #[serde(default)]
    pub id: Option<String>,
    /// Its name.
    pub name: Option<String>,
}

/// An organization.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Organization {
    /// Linear's id.
    pub id: String,
    /// Its name.
    pub name: String,
    /// Its slug.
    pub url_key: String,
}

/// `Viewer`'s answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Viewer {
    /// Who signed in.
    pub viewer: User,
    /// Where.
    pub organization: Organization,
}

/// A workflow state.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct State {
    /// Linear's id.
    pub id: String,
    /// Its name.
    pub name: String,
    /// Its workflow type.
    #[serde(rename = "type")]
    pub kind: String,
    /// Where the team's board puts it.
    pub position: f64,
}

/// A team with its states.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Team {
    /// Linear's id.
    pub id: String,
    /// `ENG`.
    pub key: String,
    /// Its name.
    pub name: String,
    /// Its states.
    pub states: Nodes<State>,
}

/// `Metadata`'s answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Metadata {
    /// Who the account is.
    pub viewer: User,
    /// Its teams.
    pub teams: Nodes<Team>,
    /// Its users.
    pub users: Nodes<User>,
    /// Its projects.
    pub projects: Nodes<Named>,
    /// Its labels.
    pub issue_labels: Nodes<Named>,
}

impl Metadata {
    /// Whether any table is cut: a list Linear says goes on, or a team
    /// whose states fill their page (the document asks no `pageInfo` of
    /// them, to stay under Linear's complexity limit).
    #[must_use]
    pub fn truncated(&self) -> bool {
        self.teams.has_next_page()
            || self.users.has_next_page()
            || self.projects.has_next_page()
            || self.issue_labels.has_next_page()
            || self
                .teams
                .nodes
                .iter()
                .any(|team| team.states.nodes.len() >= crate::queries::STATES_PER_TEAM)
    }
}

/// An issue's state, as a row carries it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StateRef {
    /// Linear's id.
    pub id: String,
    /// Its name.
    pub name: String,
    /// Its workflow type.
    #[serde(rename = "type")]
    pub kind: String,
}

/// An issue's team, as a row carries it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TeamKey {
    /// Linear's id.
    pub id: String,
    /// `ENG`.
    pub key: String,
}

/// A cycle.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Cycle {
    /// Its name, if it has one.
    pub name: Option<String>,
    /// Its number.
    pub number: Option<f64>,
}

/// A comment.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Comment {
    /// Linear's id.
    pub id: String,
    /// Markdown.
    pub body: String,
    /// RFC 3339.
    pub created_at: String,
    /// Who wrote it.
    pub user: Option<NameOnly>,
}

/// An issue's parent, as its sub-issue names it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParentRef {
    /// Linear's id.
    pub id: String,
    /// `ENG-1`.
    pub identifier: String,
}

/// An issue: a row's fields, and its detail's when asked for.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Issue {
    /// Linear's id.
    pub id: String,
    /// `ENG-1`.
    pub identifier: String,
    /// Its title.
    pub title: String,
    /// 0 (none) to 4 (low).
    pub priority: f64,
    /// Its page.
    pub url: String,
    /// The branch name Linear suggests.
    pub branch_name: Option<String>,
    /// RFC 3339.
    pub updated_at: String,
    /// Its state.
    pub state: StateRef,
    /// Its team.
    pub team: TeamKey,
    /// Who has it.
    pub assignee: Option<User>,
    /// Its project.
    pub project: Option<ProjectRef>,
    /// Markdown, in a detail.
    #[serde(default)]
    pub description: Option<String>,
    /// Its cycle, in a detail.
    #[serde(default)]
    pub cycle: Option<Cycle>,
    /// The issue it is a sub-issue of, in a detail.
    #[serde(default)]
    pub parent: Option<ParentRef>,
    /// Its comments, in a detail.
    #[serde(default)]
    pub comments: Option<Nodes<Comment>>,
    /// When it was archived, if it was.
    pub archived_at: Option<String>,
    /// Whether Linear marked it as trashed.
    pub trashed: Option<bool>,
}

/// Where a page ends.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PageInfo {
    /// Whether another page follows.
    pub has_next_page: bool,
    /// The cursor to ask it with.
    pub end_cursor: Option<String>,
}

/// A page of issues.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Page {
    /// The issues.
    pub nodes: Vec<Issue>,
    /// Where it ends.
    pub page_info: PageInfo,
}

/// `IssuesPage`'s and `ReadyIssues`' answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IssuesPage {
    /// The page.
    pub issues: Page,
}

/// `ReadyTeams`' answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReadyTeams {
    /// A page of the claimed teams this account sees.
    pub teams: Nodes<TeamKey>,
}

/// Something only identified.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ref {
    /// Linear's id.
    pub id: String,
}

/// A Linear project with the teams it is in.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReadyProject {
    /// Linear's id.
    pub id: String,
    /// Its name.
    pub name: String,
    /// The first 50 of its teams.
    pub teams: Nodes<Ref>,
}

/// `ReadyStates`' answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReadyStates {
    /// The first status the filter keeps, if it keeps any.
    pub workflow_states: Nodes<Ref>,
}

/// `ReadyProjects`' answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReadyProjects {
    /// A page of the claimed projects this account sees.
    pub projects: Nodes<ReadyProject>,
}

/// `SearchIssues`' answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchIssues {
    /// The hits.
    pub search_issues: Nodes<Issue>,
}

/// The answer to an issue lookup or detail request.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IssueDetail {
    /// The issue, `None` when there is none such.
    pub issue: Option<Issue>,
}

/// An issue's comments alone.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CommentsOf {
    /// A page of them.
    pub comments: Nodes<Comment>,
}

/// `IssueComments`' answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IssueComments {
    /// The issue, `None` when there is none such.
    pub issue: Option<CommentsOf>,
}

/// A mutation's answer about an issue.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IssuePayload {
    /// Whether it took.
    pub success: bool,
    /// The issue as it is now.
    pub issue: Option<Issue>,
}

/// `IssueUpdate`'s answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IssueUpdate {
    /// What happened.
    pub issue_update: IssuePayload,
}

/// `IssueCreate`'s answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IssueCreate {
    /// What happened.
    pub issue_create: IssuePayload,
}

/// A new comment's id.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommentId {
    /// Linear's id.
    pub id: String,
}

/// `CommentCreate`'s answer's payload.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommentPayload {
    /// Whether it took.
    pub success: bool,
    /// The comment.
    pub comment: Option<CommentId>,
}

/// `CommentCreate`'s answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommentCreate {
    /// What happened.
    pub comment_create: CommentPayload,
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::Metadata;

    fn metadata(states: usize, labels_go_on: Option<bool>) -> Metadata {
        let states: Vec<_> = (0..states)
            .map(
                |n| json!({"id": format!("s{n}"), "name": "S", "type": "started", "position": 0.0}),
            )
            .collect();
        let mut labels = json!({"nodes": []});
        if let Some(more) = labels_go_on {
            labels["pageInfo"] = json!({"hasNextPage": more});
        }
        serde_json::from_value(json!({
            "viewer": {"id": "u", "name": "U"},
            "teams": {"nodes": [{"id": "t", "key": "ENG", "name": "Eng", "states": {"nodes": states}}],
                      "pageInfo": {"hasNextPage": false}},
            "users": {"nodes": []},
            "projects": {"nodes": []},
            "issueLabels": labels,
        }))
        .unwrap()
    }

    #[test]
    fn metadata_is_truncated_when_a_list_goes_on_or_a_teams_states_fill_their_page() {
        assert!(!metadata(6, Some(false)).truncated());
        assert!(
            !metadata(6, None).truncated(),
            "a cached answer without pageInfo"
        );
        assert!(metadata(6, Some(true)).truncated());
        assert!(metadata(crate::queries::STATES_PER_TEAM, Some(false)).truncated());
    }
}
