//! An issue's comments past the page its detail carries, read with
//! `IssueComments` from the cursor that page ended at.

use std::sync::Arc;

use ensemblr_core::integrations::LinearAccountId;
use ensemblr_linear::model::{Issue, IssueComments};
use ensemblr_linear::queries;
use serde_json::json;

use super::call;
use crate::shared::Shared;

/// How many more pages of comments one read follows.
/// shortcut: an issue past 50 + 20 × 100 comments shows its oldest 2,050
/// and its `pageInfo` still says it goes on; ask the newest first
/// (`last`/`before`) if an issue ever gets that long.
const MOST_PAGES: usize = 20;

/// `issue` with every comment Linear has for it, up to [`MOST_PAGES`]
/// more pages. A page that fails ends the reading there: the issue keeps
/// what was read, and its `pageInfo` says more follow.
pub(super) async fn complete(
    shared: &Arc<Shared>,
    account: LinearAccountId,
    issue: Issue,
) -> Issue {
    let mut comments = match &issue.comments {
        Some(comments) if comments.has_next_page() => comments.clone(),
        _ => return issue,
    };
    for _ in 0..MOST_PAGES {
        let Some(after) = comments
            .page_info
            .as_ref()
            .filter(|page| page.has_next_page)
            .and_then(|page| page.end_cursor.clone())
        else {
            break;
        };
        let read: Result<IssueComments, _> = call::run(
            shared,
            account,
            queries::ISSUE_COMMENTS,
            json!({"id": issue.id, "after": after}),
        )
        .await;
        match read {
            Ok(IssueComments { issue: Some(page) }) => {
                comments.nodes.extend(page.comments.nodes);
                comments.page_info = page.comments.page_info;
            }
            Ok(IssueComments { issue: None }) => break,
            Err(problem) => {
                tracing::warn!(?problem, issue = %issue.identifier, "couldn't read more of a Linear issue's comments");
                break;
            }
        }
    }
    Issue {
        comments: Some(comments),
        ..issue
    }
}
