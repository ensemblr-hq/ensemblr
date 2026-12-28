//! Finding the Kaneo issues a closing line names (ADR 0300): by key in the
//! projects whose slug the key starts with, or by page on the instance the
//! page is of.

use std::sync::Arc;

use ensemblr_core::Tracker;
use ensemblr_core::integrations::{
    IssueLink, KaneoAccountId, KaneoIssueId, KaneoIssueRef, KaneoOrganizationId, KaneoProjectId,
    LinkTracker, TrackerKey,
};
use ensemblr_core::kaneo_links;
use ensemblr_core::review::closing::Reference;
use ensemblr_core::review::merge::LinkedIssue;
use ensemblr_kaneo::model::{Column, KaneoProject, Task};
use ensemblr_protocol::{Failure, KaneoAccountInfo, TrackerProblem};

use super::implementation::usable;
use super::{accounts, cache, call, claimed, close_out, control, problem, reads, relations, sync};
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
            Reference::Key(key) => by_key(shared, &account, key, scope).await?,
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
/// whose slug it starts with, which spares Kaneo's request window. When no
/// cached project has that slug, `scope`'s plan looks for new ones first.
///
/// # Errors
///
/// The sync or a lookup failed.
async fn by_key(
    shared: &Arc<Shared>,
    account: &KaneoAccountInfo,
    key: &str,
    scope: &Scope,
) -> Result<Vec<Task>, Failure> {
    let Some((prefix, _)) = key.rsplit_once('-') else {
        return Ok(Vec::new());
    };
    let mut tables = cache::tables(shared, account.id)?;
    if tables.projects.is_empty() {
        sync::refresh(shared, account.id, true).await?;
        tables = cache::tables(shared, account.id)?;
    }
    let cached = |project: &KaneoProject| project.slug.eq_ignore_ascii_case(prefix);
    if !tables.projects.iter().any(cached) {
        sync_new_projects(shared, account, scope).await?;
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

/// Syncs `account` when Kaneo lists a project, or a project's slug, that the
/// cache doesn't have, so that neither a new project nor a renamed one can
/// hide its issues. It lists them once for `scope`'s plan.
///
/// # Errors
///
/// The list or the sync failed, so a second match can't be ruled out.
async fn sync_new_projects(
    shared: &Arc<Shared>,
    account: &KaneoAccountInfo,
    scope: &Scope,
) -> Result<(), Failure> {
    let mut reads = scope.reads.lock().await;
    if reads.listed.contains(&account.id) {
        return Ok(());
    }
    let tables = cache::tables(shared, account.id)?;
    for organization in &account.organizations {
        let path = format!("/project?workspaceId={}", call::segment(&organization.id));
        let listed: Vec<KaneoProject> =
            call::request(shared, account.id, "GET", &path, None).await?;
        if listed.iter().any(|new| {
            !tables
                .projects
                .iter()
                .any(|old| old.id == new.id && old.slug == new.slug)
        }) {
            sync::refresh(shared, account.id, true).await?;
            break;
        }
    }
    reads.listed.insert(account.id);
    Ok(())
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
    let columns = columns(shared, account.id, &task.project_id, scope).await?;
    let done = close_out::finished(task, &columns);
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

/// Returns the columns of `project` in `account`, read once for `scope`'s
/// plan: the cached ones miss a column added or marked final since the last
/// sync.
///
/// # Errors
///
/// They couldn't be read.
async fn columns(
    shared: &Arc<Shared>,
    account: KaneoAccountId,
    project: &str,
    scope: &Scope,
) -> Result<Vec<Column>, Failure> {
    let mut reads = scope.reads.lock().await;
    let key = (account, project.to_owned());
    if let Some(columns) = reads.columns.get(&key) {
        return Ok(columns.clone());
    }
    let columns = close_out::columns_of(shared, account, project).await?;
    reads.columns.insert(key, columns.clone());
    Ok(columns)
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
    let Some(parent) = parent else {
        return Ok(false);
    };
    let mut reads = scope.reads.lock().await;
    if let Some(children) = reads.children.get(&account.id) {
        return Ok(children.contains(&task.id));
    }
    let children = relations::children(shared, account.id, parent.as_str()).await?;
    let found = children.contains(&task.id);
    reads.children.insert(account.id, children);
    Ok(found)
}
