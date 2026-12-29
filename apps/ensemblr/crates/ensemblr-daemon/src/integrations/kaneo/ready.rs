//! Kaneo's part of issue pickup (ADR 0275): the tasks in the ready status of
//! the projects a repository's Issue links name. It reads those boards itself, so it
//! neither waits for a full sync nor misses a status the cache leaves out.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use ensemblr_core::automation::pickup::marks;
use ensemblr_core::fleet::automations::TakesFrom;
use ensemblr_core::integrations::{
    IssueLink, IssueSource, KaneoAccountId, KaneoIssueId, KaneoIssueRef, KaneoNamed,
    KaneoProjectId, LinkTracker, TrackerKey,
};
use ensemblr_core::{Source, Tracker};
use ensemblr_kaneo::model::{BoardPage, BoardTask, Column, KaneoProject, Task};
use ensemblr_protocol::{Failure, KaneoAccountInfo, PickupNotice, SourceProblem, TrackerProblem};
use serde::de::DeserializeOwned;

use super::{accounts, cache, call, problem, reads, sync};
use crate::integrations::trackers::ready::{Ask, MOST, Ready, ReadyIssue, Searched, notice};
use crate::shared::Shared;

/// How long the finder waits out a paced instance before it asks again.
const PAUSE: Duration = Duration::from_secs(5);

/// How many pauses one request waits out, a minute of them: Kaneo's budget is
/// counted by the minute.
const PAUSES: u32 = 12;

/// The status of a task that is on no column yet, which a marker can name.
const PLANNED: &str = "planned";

/// A linked project and an account that reaches it.
type Claimed<'a> = (&'a KaneoAccountInfo, &'a KaneoProject);

/// The ready issues of the projects `ask` links. An account that can't be
/// read starts none of them, since a key could name a project it didn't answer
/// for.
pub(super) async fn ready(shared: &Arc<Shared>, ask: &Ask<'_>) -> Ready {
    read(shared, ask, true).await
}

/// Resolves `ask`'s domains in `shared` without searching issues.
pub(in crate::integrations) async fn domains(shared: &Arc<Shared>, ask: &Ask<'_>) -> Ready {
    read(shared, ask, false).await
}

/// Reads linked containers in `shared` and searches `ask` only when `search` is true.
async fn read(shared: &Arc<Shared>, ask: &Ask<'_>, search: bool) -> Ready {
    let rows = match accounts::try_all(shared) {
        Ok(rows) => rows,
        Err(error) => {
            tracing::warn!(%error, "couldn't read the Kaneo accounts");
            return unread(&Failure::Internal);
        }
    };
    let links = ask.links.kaneo.as_deref();
    let (false, Some(named @ [_, ..])) = (rows.is_empty(), links) else {
        return Ready::unasked(notice(LinkTracker::Kaneo, !rows.is_empty(), ask.links));
    };
    match found(shared, &rows, named, search.then_some(ask.marker)).await {
        Ok(found) => found,
        Err(failure) => unread(&failure),
    }
}

/// Whether `issue` is open in a status whose name or slug `carries` accepts, in
/// whatever project it is by now; `None` when an account of its organization
/// can't tell, or there is none here.
pub(in crate::integrations) async fn carries_marker(
    shared: &Arc<Shared>,
    issue: &KaneoIssueRef,
    carries: impl Fn(&str) -> bool,
) -> Option<bool> {
    let mut told = None;
    for row in accounts::all(shared) {
        let mut organizations = row.organizations.iter();
        if !organizations.any(|found| found.id == issue.organization.as_str()) {
            continue;
        }
        let ready = in_status(shared, row.id, issue.issue.as_str(), &carries).await;
        told = Some(told == Some(true) || ready?);
    }
    told
}

/// Whether the task `id`, as `account` sees it, is in a status `carries` accepts:
/// a column of its project that isn't final, or the planned ones. One that is
/// gone or archived isn't; `None` when that can't be told.
async fn in_status(
    shared: &Arc<Shared>,
    account: KaneoAccountId,
    id: &str,
    carries: impl Fn(&str) -> bool,
) -> Option<bool> {
    let task: Task = match get(shared, account, &format!("/task/{}", call::segment(id))).await {
        Err(failure) if problem::code(&failure) == TrackerProblem::NotFound => return Some(false),
        answered => answered.ok()?,
    };
    let path = format!("/column/{}", call::segment(&task.project_id));
    let columns: Vec<Column> = get(shared, account, &path).await.ok()?;
    let column = columns
        .iter()
        .find(|column| column.id == task.status || column.slug == task.status);
    match (column, task.status.as_str()) {
        (Some(column), _) => {
            Some(!column.is_final && (carries(&column.name) || carries(&column.slug)))
        }
        (None, PLANNED) => Some(carries(PLANNED)),
        (None, "archived") => Some(false),
        (None, _) => None,
    }
}

/// The answer of a Kaneo that couldn't be read.
fn unread(failure: &Failure) -> Ready {
    Ready::unasked(Some(PickupNotice::Unread {
        tracker: IssueSource::Kaneo,
        problem: SourceProblem::Kaneo {
            kaneo: problem::code(failure),
        },
    }))
}

/// The ready issues of the projects `links` name on the accounts `rows`, at most
/// [`MOST`] of them.
///
/// # Errors
///
/// The [`Failure`] of the request that failed.
async fn found(
    shared: &Arc<Shared>,
    rows: &[KaneoAccountInfo],
    links: &[IssueLink],
    marker: Option<&str>,
) -> Result<Ready, Failure> {
    let listed = projects(shared, rows).await?;
    let (claimed, doubled, unknown) = claimed(&listed, links);
    let tracker = IssueSource::Kaneo;
    let unknown = unknown
        .into_iter()
        .map(|name| PickupNotice::UnknownLink { tracker, name });
    let mut ready = Ready {
        notices: doubled
            .into_iter()
            .map(|key| PickupNotice::Ambiguous { tracker, key })
            .chain(unknown)
            .collect(),
        ..Ready::default()
    };
    ready
        .sources
        .extend(claimed.iter().map(|(_, project)| TakesFrom::KaneoProject {
            organization: project.workspace_id.clone(),
            id: project.id.clone(),
            name: project.name.clone(),
        }));
    let Some(marker) = marker else {
        return Ok(ready);
    };
    let any_project = !claimed.is_empty();
    let (mut cut, mut any_status) = (false, false);
    for (account, project) in claimed {
        let left = MOST - ready.issues.len();
        let (tasks, more, has) = match tasks(shared, account.id, project, marker, left).await {
            Ok(found) => found,
            Err(failure) => {
                let mut failed = unread(&failure);
                failed.sources = ready.sources;
                return Ok(failed);
            }
        };
        cut |= more;
        any_status |= has;
        let tables = cache::Tables {
            projects: vec![project.clone()],
            ..cache::Tables::default()
        };
        for task in tasks {
            ready.issues.push(ready_issue(account, &tables, task)?);
        }
    }
    if cut {
        ready.notices.push(PickupNotice::Truncated { tracker });
    }
    ready.searched.push(if any_project {
        Searched::Told(tracker, any_status)
    } else {
        Searched::Unsearched
    });
    Ok(ready)
}

/// Every project of every organization of `rows`, each with its account.
///
/// # Errors
///
/// The [`Failure`] of the request that failed.
async fn projects<'a>(
    shared: &Arc<Shared>,
    rows: &'a [KaneoAccountInfo],
) -> Result<Vec<(&'a KaneoAccountInfo, KaneoProject)>, Failure> {
    let mut listed = Vec::new();
    for account in rows {
        for organization in &account.organizations {
            let path = format!("/project?workspaceId={}", call::segment(&organization.id));
            let projects: Vec<KaneoProject> = get(shared, account.id, &path).await?;
            listed.extend(projects.into_iter().map(|project| (account, project)));
        }
    }
    Ok(listed)
}

/// The projects `links` name of those `listed`, each once
/// ([`IssueLink::kaneo_project`]); the keys that name several; and the names of
/// the links that name none.
fn claimed<'a>(
    listed: &'a [(&'a KaneoAccountInfo, KaneoProject)],
    links: &[IssueLink],
) -> (Vec<Claimed<'a>>, Vec<String>, Vec<String>) {
    let mut taken: BTreeMap<&str, Claimed<'a>> = BTreeMap::new();
    let (mut doubled, mut unknown) = (Vec::new(), Vec::new());
    for link in links {
        let all = listed
            .iter()
            .map(|(_, project)| (project.id.as_str(), project.slug.as_str()));
        match link.kaneo_project(all) {
            KaneoNamed::One(id) => {
                let named = listed.iter().find(|(_, project)| project.id == id);
                if let Some((account, project)) = named {
                    taken.entry(id).or_insert((account, project));
                }
            }
            KaneoNamed::Several => doubled.push(link.id.clone()),
            KaneoNamed::Nothing => unknown.push(if link.name.is_empty() {
                link.id.clone()
            } else {
                link.name.clone()
            }),
        }
    }
    (taken.into_values().collect(), doubled, unknown)
}

/// The tasks of `project` in the status `marker` names, the planned ones when
/// it names `planned` and never the archived ones, at most `most`; whether
/// there may be more; and whether the project has such a status.
///
/// # Errors
///
/// The [`Failure`] of the request that failed.
async fn tasks(
    shared: &Arc<Shared>,
    account: KaneoAccountId,
    project: &KaneoProject,
    marker: &str,
    most: usize,
) -> Result<(Vec<BoardTask>, bool, bool), Failure> {
    let mut tasks: BTreeMap<String, BoardTask> = BTreeMap::new();
    let mut has = marks(marker, PLANNED);
    let (mut page, mut related) = (1_u32, 1_u32);
    loop {
        let path = format!(
            "/task/tasks/{}?page={page}&limit=100&relatedPage={related}",
            call::segment(&project.id)
        );
        let board: BoardPage = get(shared, account, &path).await?;
        let columns = board.data.columns;
        let empty = columns.iter().all(|column| column.tasks.is_empty())
            && board.data.planned_tasks.is_empty()
            && board.data.archived_tasks.is_empty();
        let planned = if marks(marker, PLANNED) {
            board.data.planned_tasks
        } else {
            Vec::new()
        };
        let ready: Vec<_> = columns
            .into_iter()
            .filter(|column| {
                !column.is_final && (marks(marker, &column.name) || marks(marker, &column.slug))
            })
            .collect();
        has |= !ready.is_empty();
        let ready = ready
            .into_iter()
            .flat_map(|column| column.tasks)
            .chain(planned);
        for task in ready {
            tasks.insert(task.id.clone(), task);
        }
        let next = if empty {
            None
        } else if f64::from(related) < board.pagination.related_total_pages {
            Some((page, related + 1))
        } else if f64::from(page) < board.pagination.total_pages {
            Some((page + 1, 1))
        } else {
            None
        };
        if tasks.len() > most || (tasks.len() == most && next.is_some()) {
            return Ok((tasks.into_values().take(most).collect(), true, has));
        }
        let Some(next) = next else {
            return Ok((tasks.into_values().collect(), false, has));
        };
        (page, related) = next;
    }
}

/// `task` of `account` as a ready issue, its key and page built from `tables`.
/// Kaneo's board gives no update time, so the creation time stands for it.
///
/// # Errors
///
/// [`Failure::Internal`] for a task of a project `tables` doesn't hold.
fn ready_issue(
    account: &KaneoAccountInfo,
    tables: &cache::Tables,
    task: BoardTask,
) -> Result<ReadyIssue, Failure> {
    let task = sync::from_board(task);
    let row = reads::row(account, tables, &task)?;
    let TrackerKey::Kaneo { organization, key } = row.key else {
        return Err(Failure::Internal);
    };
    Ok(ReadyIssue {
        identifier: row.identifier,
        priority: row.priority,
        updated_at: row.updated_at,
        source: Source::Issue {
            title: row.title,
            url: row.url,
            tracker: Tracker::Kaneo(Box::new(KaneoIssueRef {
                organization,
                issue: KaneoIssueId::new(task.id),
                key,
                project: KaneoProjectId::new(task.project_id),
            })),
        },
    })
}

/// Reads `path` as `account` out of the sync's share of the instance's budget,
/// waiting out a pause of up to a minute: a board a few seconds late is better
/// than an interval without it.
///
/// # Errors
///
/// The [`Failure`] the instance answered with.
async fn get<T: DeserializeOwned + Send + 'static>(
    shared: &Arc<Shared>,
    account: KaneoAccountId,
    path: &str,
) -> Result<T, Failure> {
    for _ in 0..PAUSES {
        match call::for_sync(shared, account, path).await {
            Err(failure) if problem::code(&failure) == TrackerProblem::SyncPaused => {
                tokio::time::sleep(PAUSE).await;
            }
            answered => return answered,
        }
    }
    call::for_sync(shared, account, path).await
}
