//! A GitHub issue in full: one GraphQL query with variables, asked again for
//! each further page of comments.

use std::collections::HashMap;

use ensemblr_core::forge::Forge;
use ensemblr_core::integrations::Person;
use ensemblr_protocol::{
    ForgeIssueDetail, ForgeIssueRefusal, ForgeIssueRights, IssueComment, IssueDetail, NamedChoice,
    SourceProblem,
};
use serde::Deserialize;
use serde_json::{Value, json};

use super::super::call::{self, Ask};
use super::super::rows::{Issue, User, github_state, people};
use super::{PAGES, Read, Target, joined};

/// What is asked about one issue number, a page of comments at a time.
const QUERY: &str = "query($owner: String!, $name: String!, $number: Int!, $after: String) {
  viewer { login }
  repository(owner: $owner, name: $name) {
    isArchived
    assignableUsers(first: 100) { nodes { login name } }
    issueOrPullRequest(number: $number) {
      __typename
      ... on Issue {
        id number title url state stateReason body updatedAt
        viewerCanUpdate viewerCanClose viewerCanReopen viewerCanAssign
        labels(first: 50) { nodes { id name } }
        assignees(first: 100) { totalCount nodes { login name } }
        comments(first: 100, after: $after) {
          pageInfo { hasNextPage endCursor }
          nodes { id body createdAt author { login } }
        }
      }
    }
  }
}";

#[derive(Deserialize)]
struct Answer {
    #[serde(default)]
    data: Option<Data>,
    #[serde(default)]
    errors: Vec<Refused>,
}

#[derive(Deserialize)]
struct Refused {
    #[serde(default, rename = "type")]
    kind: String,
}

#[derive(Deserialize)]
struct Data {
    viewer: User,
    #[serde(default)]
    repository: Option<Repository>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Repository {
    is_archived: bool,
    assignable_users: Connection<User>,
    #[serde(default, rename = "issueOrPullRequest")]
    found: Option<Value>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Connection<T> {
    nodes: Vec<T>,
    #[serde(default)]
    total_count: Option<usize>,
    #[serde(default)]
    page_info: Option<PageInfo>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PageInfo {
    has_next_page: bool,
    #[serde(default)]
    end_cursor: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
#[expect(clippy::struct_excessive_bools, reason = "GraphQL's own fields")]
struct Found {
    id: String,
    number: u64,
    title: String,
    url: String,
    state: String,
    #[serde(default)]
    state_reason: Option<String>,
    #[serde(default)]
    body: String,
    updated_at: String,
    viewer_can_update: bool,
    viewer_can_close: bool,
    viewer_can_reopen: bool,
    viewer_can_assign: bool,
    labels: Connection<Label>,
    assignees: Connection<User>,
    comments: Connection<Comment>,
}

#[derive(Deserialize)]
struct Label {
    id: String,
    name: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Comment {
    id: String,
    body: String,
    created_at: String,
    #[serde(default)]
    author: Option<User>,
}

/// One page of the query: the viewer, the repository and the issue.
async fn page(
    ask: Ask<'_>,
    target: &Target,
    after: Option<&str>,
) -> Result<(User, Repository, Found), ForgeIssueRefusal> {
    let unread = ForgeIssueRefusal::Unread {
        problem: SourceProblem::GhFailed,
    };
    let (owner, name) = target
        .repository
        .repo
        .path
        .split_once('/')
        .ok_or(ForgeIssueRefusal::UnknownRepository)?;
    let body = json!({
        "query": QUERY,
        "variables": {"owner": owner, "name": name, "number": target.number, "after": after},
    });
    let answer = ask.github("POST", "graphql", Some(&body)).await?;
    let answer: Answer = call::read(&answer, Forge::Github)?;
    let data = answer.data;
    let found = data.and_then(|data| {
        let mut repository = data.repository?;
        let found = repository.found.take()?;
        Some((data.viewer, repository, found))
    });
    let Some((viewer, repository, found)) = found else {
        return Err(
            match answer.errors.first().map(|error| error.kind.as_str()) {
                Some("NOT_FOUND") => ForgeIssueRefusal::NotFound,
                Some("FORBIDDEN") => ForgeIssueRefusal::Denied,
                Some("RATE_LIMITED") => ForgeIssueRefusal::Unread {
                    problem: SourceProblem::GhRateLimited,
                },
                _ => unread,
            },
        );
    };
    if found.get("__typename").and_then(Value::as_str) != Some("Issue") {
        return Err(ForgeIssueRefusal::NotAnIssue);
    }
    let found = serde_json::from_value(found).map_err(|_| unread)?;
    Ok((viewer, repository, found))
}

/// Reads `target`, with as many pages of comments as there are, up to
/// [`PAGES`].
///
/// # Errors
///
/// The refusal for an issue that is gone, is a pull request, or couldn't be
/// read.
pub(super) async fn read(ask: Ask<'_>, target: &Target) -> Result<Read, ForgeIssueRefusal> {
    let (viewer, repository, mut found) = page(ask, target, None).await?;
    if found.number != target.number {
        return Err(ForgeIssueRefusal::NotFound);
    }
    let mut comments = std::mem::take(&mut found.comments.nodes);
    let mut next = found.comments.page_info.take();
    for _ in 1..PAGES {
        let Some(after) = next
            .as_ref()
            .filter(|page| page.has_next_page)
            .and_then(|page| page.end_cursor.clone())
        else {
            break;
        };
        let (_, _, more) = page(ask, target, Some(&after)).await?;
        comments.extend(more.comments.nodes);
        next = more.comments.page_info;
    }
    let incomplete = next.is_some_and(|page| page.has_next_page);

    let assignees = people(&found.assignees.nodes);
    let complete = found
        .assignees
        .total_count
        .is_none_or(|total| total <= assignees.len());
    let issue = Issue {
        number: found.number,
        id: Some(found.id),
        title: found.title,
        url: found.url,
        updated_at: found.updated_at,
        state: github_state(&found.state, found.state_reason.as_deref()),
        assignees: assignees.clone(),
    };
    let open = found.state.eq_ignore_ascii_case("open");
    let writable = !repository.is_archived;
    let may = ForgeIssueRights {
        text: writable && found.viewer_can_update,
        state: writable
            && if open {
                found.viewer_can_close
            } else {
                found.viewer_can_reopen
            },
        assignees: writable && found.viewer_can_assign && complete,
    };
    let me = Person {
        id: viewer.login.clone(),
        name: viewer.login.clone(),
    };
    let assignable = joined(people(&repository.assignable_users.nodes), [me]);
    let assignable = joined(assignable, assignees.clone());
    let row = issue.row(&target.repository, &viewer.login);
    let detail = IssueDetail {
        due_date: None,
        labels: found
            .labels
            .nodes
            .into_iter()
            .map(|label| NamedChoice {
                id: label.id,
                name: label.name,
            })
            .collect(),
        issue: row.issue.clone(),
        state_id: String::new(),
        state_name: String::new(),
        description: Some(found.body).filter(|body| !body.is_empty()),
        comments: comments
            .into_iter()
            .map(|comment| IssueComment {
                id: comment.id,
                author: comment.author.map(|author| author.login),
                body: comment.body,
                created_at: comment.created_at,
            })
            .collect(),
        comments_incomplete: incomplete,
        cycle: None,
        branch_name: None,
    };
    Ok(Read {
        detail: ForgeIssueDetail {
            row,
            detail,
            assignees,
            assignable,
            may,
        },
        project: None,
        ids: HashMap::new(),
    })
}
