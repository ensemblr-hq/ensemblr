//! Finding the Linear issues a closing line names (ADR 0300): by key in every
//! account, or by page in the organization the page is of.

use std::sync::Arc;

use ensemblr_core::Tracker;
use ensemblr_core::integrations::{
    IssueLink, IssueState, LinearIssueId, LinearIssueRef, LinearTeamId, LinkTracker, TeamRef,
    links_name,
};
use ensemblr_core::review::closing::Reference;
use ensemblr_core::review::merge::LinkedIssue;
use ensemblr_linear::model::Issue;
use ensemblr_protocol::Failure;

use super::problem::Problem;
use super::{accounts, mapping, reads};
use crate::integrations::closing::{Named, Scope};
use crate::integrations::links;
use crate::shared::Shared;

/// What Linear's issue pages start with.
const PAGES: &str = "https://linear.app/";

/// Returns what `reference` names in the Linear accounts of `shared` that
/// need no reconnecting, each with whether `scope` takes it.
///
/// # Errors
///
/// The accounts can't be read, or one couldn't answer.
pub(super) async fn named(
    shared: &Arc<Shared>,
    reference: &Reference,
    scope: &Scope,
) -> Result<Vec<Named>, Failure> {
    let (key, organization) = match reference {
        Reference::Key(key) => (key.clone(), None),
        Reference::Page(page) => match of_page(page) {
            Some((organization, key)) => (key, Some(organization)),
            None => return Ok(Vec::new()),
        },
    };
    let links = links::in_effect(shared, scope.project, &scope.root, LinkTracker::Linear)
        .inspect_err(|failure| tracing::warn!(%failure, "the Issue links name nothing to close"))
        .unwrap_or_default();
    let rows = accounts::try_all(shared).map_err(|error| {
        tracing::warn!(%error, "couldn't read the Linear accounts");
        Failure::Internal
    })?;
    let mut hits = Vec::new();
    for account in rows.into_iter().filter(|row| !row.reconnect) {
        let found = match reads::lookup(shared, account.id, &key).await {
            Ok(found) => found,
            Err(Problem::NotFound | Problem::Invalid) => continue,
            Err(problem) => return Err(problem.failure(account.id, &key)),
        };
        let elsewhere = organization
            .as_deref()
            .is_some_and(|wanted| of_page(&found.url).is_none_or(|(own, _)| own != wanted));
        if !elsewhere {
            hits.push(hit(&account, found, &links, scope));
        }
    }
    Ok(hits)
}

/// Returns the organization, in lower case, and the issue key of a Linear
/// issue's page; `None` for any other page.
fn of_page(page: &str) -> Option<(String, String)> {
    let mut parts = page.strip_prefix(PAGES)?.split('/');
    let organization = parts.next().filter(|part| !part.is_empty())?;
    let key = parts
        .next()
        .filter(|part| *part == "issue")
        .and_then(|_| parts.next())
        .filter(|key| !key.is_empty())?;
    Some((organization.to_ascii_lowercase(), key.to_ascii_uppercase()))
}

/// Returns `found`, an issue of `account`, as a closing line's issue: in
/// scope when `links` name it, or it is a sub-issue of `scope`'s linked one.
fn hit(account: &accounts::Row, found: Issue, links: &[IssueLink], scope: &Scope) -> Named {
    let team = TeamRef {
        id: LinearTeamId::new(found.team.id),
        key: found.team.key,
    };
    let project = found.project.map(super::project_ref);
    let parent = found.parent.as_ref().map(|parent| parent.id.as_str());
    let sub_issue = scope.linked.as_ref().is_some_and(|linked| {
        matches!(&linked.tracker, Tracker::Linear(issue)
            if issue.organization == account.organization && Some(issue.issue.as_str()) == parent)
    });
    Named {
        in_scope: sub_issue || links_name(links, &team, project.as_ref()),
        done: mapping::of_linear(&found.state.kind).is_some_and(IssueState::is_terminal),
        identifier: found.identifier.clone(),
        issue: LinkedIssue {
            url: found.url,
            tracker: Tracker::Linear(Box::new(LinearIssueRef {
                organization: account.organization.clone(),
                issue: LinearIssueId::new(found.id),
                identifier: found.identifier,
                team: team.id,
            })),
        },
    }
}
