//! Finding the Kaneo issues a closing line names (ADR 0300): by key in the
//! projects whose slug the key starts with, or by page on the instance the
//! page is of.

use std::sync::Arc;

use ensemblr_core::Tracker;
use ensemblr_core::integrations::{
    IssueLink, KaneoIssueId, KaneoIssueRef, KaneoOrganizationId, KaneoProjectId, LinkTracker,
    TrackerKey,
};
use ensemblr_core::kaneo_links;
use ensemblr_core::review::closing::Reference;
use ensemblr_core::review::merge::LinkedIssue;
use ensemblr_kaneo::model::Task;
use ensemblr_protocol::{Failure, KaneoAccountInfo, TrackerProblem};

use super::implementation::usable;
use super::{accounts, cache, claimed, close_out, control, problem, reads, relations, sync};
use crate::integrations::closing::{Named, Scope};
use crate::integrations::links;
use crate::shared::Shared;

/// Returns what `reference` names in the usable Kaneo accounts of `shared`,
/// each with whether `scope` takes it.
///
/// # Errors
///
/// The accounts can't be read, or one couldn't answer.
pub(super) async fn named(
    shared: &Arc<Shared>,
    reference: &Reference,
    scope: &Scope,
) -> Result<Vec<Named>, Failure> {
    let rows = accounts::try_all(shared).map_err(|error| {
        tracing::warn!(%error, "couldn't read the Kaneo accounts");
        Failure::Internal
    })?;
    let links = links::in_effect(shared, scope.project, &scope.root, LinkTracker::Kaneo)
        .inspect_err(|failure| tracing::warn!(%failure, "the Issue links name nothing to close"))
        .unwrap_or_default();
    let mut hits = Vec::new();
    for account in rows.into_iter().filter(|account| usable(&account.state)) {
        let tasks = match reference {
            Reference::Key(key) => by_key(shared, &account, key).await?,
            Reference::Page(page) => by_page(shared, &account, page).await?,
        };
        for task in tasks {
            hits.push(hit(shared, &account, &task, &links, scope).await?);
        }
    }
    Ok(hits)
}

/// Returns `answer`, `None` for an issue `account` doesn't have.
///
/// # Errors
///
/// Any other failure.
fn or_missing<T>(answer: Result<T, Failure>) -> Result<Option<T>, Failure> {
    match answer {
        Ok(found) => Ok(Some(found)),
        Err(failure) if problem::code(&failure) == TrackerProblem::NotFound => Ok(None),
        Err(failure) => Err(failure),
    }
}

/// Returns the tasks `key` names in `account`: those of the cached projects
/// whose slug it starts with, which spares Kaneo's request window.
///
/// # Errors
///
/// The sync or a lookup failed.
async fn by_key(
    shared: &Arc<Shared>,
    account: &KaneoAccountInfo,
    key: &str,
) -> Result<Vec<Task>, Failure> {
    let Some((prefix, _)) = key.rsplit_once('-') else {
        return Ok(Vec::new());
    };
    let mut tables = cache::tables(shared, account.id)?;
    if tables.projects.is_empty() {
        sync::refresh(shared, account.id, true).await?;
        tables = cache::tables(shared, account.id)?;
    }
    let mut found: Vec<Task> = Vec::new();
    for project in tables.projects {
        if !project.slug.eq_ignore_ascii_case(prefix) {
            continue;
        }
        let organization = account
            .organizations
            .iter()
            .find(|organization| organization.id == project.workspace_id);
        let Some(organization) = organization else {
            continue;
        };
        let task = or_missing(reads::by_ticket(shared, account.id, key, &organization.slug).await)?;
        found.extend(task.filter(|task| !found.iter().any(|known| known.id == task.id)));
    }
    Ok(found)
}

/// Returns the task the page `url` shows, when it is one of `account`'s
/// instance.
///
/// # Errors
///
/// A lookup failed.
async fn by_page(
    shared: &Arc<Shared>,
    account: &KaneoAccountInfo,
    url: &str,
) -> Result<Vec<Task>, Failure> {
    if kaneo_links::parse(&account.address, url).is_none() {
        return Ok(Vec::new());
    }
    let Some(id) = or_missing(control::resolve_link(shared, account.id, url).await)? else {
        return Ok(Vec::new());
    };
    let task = or_missing(reads::task(shared, account.id, id.as_str()).await)?;
    Ok(task.into_iter().collect())
}

/// Returns `task` of `account` as a closing line's issue: in scope when
/// `links` name its project, or it is a sub-task of `scope`'s linked issue.
///
/// # Errors
///
/// Its project is unknown, or its relations couldn't be read.
async fn hit(
    shared: &Arc<Shared>,
    account: &KaneoAccountInfo,
    task: &Task,
    links: &[IssueLink],
    scope: &Scope,
) -> Result<Named, Failure> {
    let mut tables = cache::tables(shared, account.id)?;
    if !tables.projects.iter().any(|p| p.id == task.project_id) {
        sync::refresh(shared, account.id, true).await?;
        tables = cache::tables(shared, account.id)?;
    }
    let row = reads::row(account, &tables, task)?;
    let TrackerKey::Kaneo { organization, key } = row.key else {
        return Err(Failure::Internal);
    };
    let slug = tables
        .projects
        .iter()
        .find(|project| project.id == task.project_id)
        .map(|project| project.slug.as_str())
        .ok_or(Failure::Internal)?;
    let done = close_out::finished(task, &tables.columns);
    let listed = !links.is_empty() && claimed(shared, scope.project, links, &task.project_id, slug);
    let in_scope =
        listed || (!done && sub_task(shared, account, task, &organization, scope).await?);
    Ok(Named {
        issue: LinkedIssue {
            url: row.url,
            tracker: Tracker::Kaneo(Box::new(KaneoIssueRef {
                organization,
                issue: KaneoIssueId::new(&task.id),
                key: key.clone(),
                project: KaneoProjectId::new(&task.project_id),
            })),
        },
        identifier: key,
        done,
        in_scope,
    })
}

/// Returns whether `task`, of `organization`, is a sub-task of `scope`'s
/// linked issue.
///
/// # Errors
///
/// Its relations couldn't be read.
async fn sub_task(
    shared: &Arc<Shared>,
    account: &KaneoAccountInfo,
    task: &Task,
    organization: &KaneoOrganizationId,
    scope: &Scope,
) -> Result<bool, Failure> {
    let parent = scope
        .linked
        .as_ref()
        .and_then(|linked| match &linked.tracker {
            Tracker::Kaneo(issue) if issue.organization == *organization => Some(&issue.issue),
            _ => None,
        });
    match parent {
        Some(parent) => relations::is_child(shared, account.id, &task.id, parent.as_str()).await,
        None => Ok(false),
    }
}
