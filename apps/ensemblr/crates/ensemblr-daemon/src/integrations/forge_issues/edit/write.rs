//! The one call that writes an edit, its JSON on standard input.

use std::sync::Arc;

use ensemblr_core::forge::{Forge, GITHUB_HOST, parse_issue_url};
use ensemblr_protocol::ForgeIssueRefusal;
use serde::Deserialize;
use serde_json::{Map, Value, json};

use super::super::call::{self, Ask};
use super::super::detail::{Read, Target};
use super::super::rows::{GhRest, GitlabIssue, Issue};
use super::Change;
use crate::shared::Shared;

/// What the forge says the issue holds after the write.
pub(super) struct Answer {
    pub(super) issue: Issue,
    /// Its description; none is "".
    pub(super) description: String,
}

/// The fields both forges name the same, and `description` under `text`.
fn text_fields(change: &Change, text: &str) -> Map<String, Value> {
    let mut body = Map::new();
    if let Some(title) = &change.title {
        body.insert("title".to_owned(), json!(title));
    }
    if let Some(description) = &change.description {
        body.insert(text.to_owned(), json!(description));
    }
    body
}

/// GitHub's `PATCH`, addressed to where the issue just read says it is: a
/// write to a renamed repository's old path is not redirected.
async fn github(
    ask: Ask<'_>,
    target: &Target,
    read: &Read,
    change: &Change,
) -> Result<Answer, ForgeIssueRefusal> {
    let path = parse_issue_url(&read.detail.row.issue.url)
        .filter(|page| page.host == GITHUB_HOST)
        .map_or_else(|| target.repository.repo.path.clone(), |page| page.path);
    let mut body = text_fields(change, "body");
    if let Some(open) = change.open {
        let state = if open { "open" } else { "closed" };
        body.insert("state".to_owned(), json!(state));
        if !open {
            body.insert("state_reason".to_owned(), json!("completed"));
        }
    }
    if let Some(assignees) = &change.assignees {
        body.insert("assignees".to_owned(), json!(assignees));
    }
    let path = format!("repos/{path}/issues/{}", target.number);
    let answer = ask
        .github("PATCH", &path, Some(&Value::Object(body)))
        .await?;
    let answer: GhRest = call::read(&answer, Forge::Github)?;
    Ok(Answer {
        issue: Issue::from(&answer),
        description: answer.body.unwrap_or_default(),
    })
}

/// GitLab's `PUT`, addressed to the project's number.
async fn gitlab(
    ask: Ask<'_>,
    target: &Target,
    read: &Read,
    change: &Change,
) -> Result<Answer, ForgeIssueRefusal> {
    #[derive(Deserialize)]
    struct Written {
        #[serde(flatten)]
        issue: GitlabIssue,
        #[serde(default)]
        description: Option<String>,
    }
    let mut body = text_fields(change, "description");
    if let Some(open) = change.open {
        let event = if open { "reopen" } else { "close" };
        body.insert("state_event".to_owned(), json!(event));
    }
    if let Some(assignees) = &change.assignees {
        let ids: Vec<u64> = assignees
            .iter()
            .filter_map(|login| read.ids.get(login).copied())
            .collect();
        let ids = if ids.is_empty() { vec![0] } else { ids };
        body.insert("assignee_ids".to_owned(), json!(ids));
    }
    let project = read.project.ok_or(ForgeIssueRefusal::NotFound)?;
    let path = format!("projects/{project}/issues/{}", target.number);
    let host = &target.repository.repo.host;
    let answer = ask
        .gitlab(host, "PUT", &path, Some(&Value::Object(body)))
        .await?;
    let answer: Written = call::read(&answer, Forge::Gitlab)?;
    Ok(Answer {
        issue: Issue::from(&answer.issue),
        description: answer.description.unwrap_or_default(),
    })
}

/// Writes `change` to the issue `read`.
///
/// # Errors
///
/// The refusal of a write the forge didn't take.
pub(super) async fn write(
    shared: &Arc<Shared>,
    target: &Target,
    read: &Read,
    change: &Change,
) -> Result<Answer, ForgeIssueRefusal> {
    let ask = Ask {
        shared,
        dir: &target.dir,
        waited: true,
    };
    match target.repository.repo.forge {
        Forge::Github => github(ask, target, read, change).await,
        Forge::Gitlab => gitlab(ask, target, read, change).await,
    }
}
