//! Kaneo's part of issue pickup (ADR 0275): the tasks in the ready status of
//! the projects a repository claims. It reads those boards itself, so it
//! neither waits for a full sync nor misses a status the cache leaves out.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::Duration;

use ensemblr_core::automation::pickup::marks;
use ensemblr_core::integrations::{
    IssueSource, KaneoAccountId, KaneoIssueId, KaneoIssueRef, KaneoProjectId, TrackerKey,
};
use ensemblr_core::{Source, Tracker};
use ensemblr_kaneo::model::{BoardPage, BoardTask, KaneoProject};
use ensemblr_protocol::{Failure, KaneoAccountInfo, PickupNotice, SourceProblem, TrackerProblem};
use serde::de::DeserializeOwned;

use super::{accounts, cache, call, problem, reads, sync};
use crate::integrations::trackers::ready::{Ask, MOST, Ready, ReadyIssue, notice};
use crate::shared::Shared;

/// How long the finder waits out a paced instance before it asks again.
const PAUSE: Duration = Duration::from_secs(5);

/// How many pauses one request waits out, a minute of them: Kaneo's budget is
/// counted by the minute.
const PAUSES: u32 = 12;

/// A claimed project and an account that reaches it.
type Claimed<'a> = (&'a KaneoAccountInfo, &'a KaneoProject);

/// The ready issues of the projects `ask` claims. An account that can't be
/// read starts none of them, since a key could name a project it didn't answer
/// for.
pub(super) async fn ready(shared: &Arc<Shared>, ask: &Ask<'_>) -> Ready {
    let rows = match accounts::try_all(shared) {
        Ok(rows) => rows,
        Err(error) => {
            tracing::warn!(%error, "couldn't read the Kaneo accounts");
            return unread(&Failure::Internal);
        }
    };
    let claims = &ask.scope.kaneo_projects;
    if rows.is_empty() || claims.is_empty() {
        let connected = !rows.is_empty();
        return Ready::unasked(notice(IssueSource::Kaneo, connected, !claims.is_empty()));
    }
    match found(shared, &rows, claims, ask.marker).await {
        Ok(found) => found,
        Err(failure) => unread(&failure),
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

/// The ready issues of `claims`' projects on the accounts `rows`, at most
/// [`MOST`] of them.
///
/// # Errors
///
/// The [`Failure`] of the request that failed.
async fn found(
    shared: &Arc<Shared>,
    rows: &[KaneoAccountInfo],
    claims: &[String],
    marker: &str,
) -> Result<Ready, Failure> {
    let listed = projects(shared, rows).await?;
    let (claimed, doubled) = claimed(&listed, claims);
    let tracker = IssueSource::Kaneo;
    let mut ready = Ready {
        issues: Vec::new(),
        notices: doubled
            .into_iter()
            .map(|key| PickupNotice::Ambiguous { tracker, key })
            .collect(),
    };
    let mut cut = false;
    for (account, project) in claimed {
        let left = MOST - ready.issues.len();
        let (tasks, more) = tasks(shared, account.id, project, marker, left).await?;
        cut |= more;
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

/// The projects `claims` take of those `listed`, each once, by id or else by a
/// key that names one project; and the keys that name several.
fn claimed<'a>(
    listed: &'a [(&'a KaneoAccountInfo, KaneoProject)],
    claims: &[String],
) -> (Vec<Claimed<'a>>, Vec<String>) {
    let mut taken: BTreeMap<&str, Claimed<'a>> = BTreeMap::new();
    let mut doubled = Vec::new();
    for claim in claims {
        let by_id = listed.iter().any(|(_, project)| project.id == *claim);
        let named: Vec<&(&KaneoAccountInfo, KaneoProject)> = listed
            .iter()
            .filter(|(_, project)| {
                if by_id {
                    project.id == *claim
                } else {
                    project.slug.eq_ignore_ascii_case(claim)
                }
            })
            .collect();
        let ids: BTreeSet<&str> = named
            .iter()
            .map(|(_, project)| project.id.as_str())
            .collect();
        if ids.len() > 1 {
            doubled.push(claim.clone());
            continue;
        }
        for (account, project) in named {
            taken.entry(&project.id).or_insert((account, project));
        }
    }
    (taken.into_values().collect(), doubled)
}

/// The tasks of `project` in the status `marker` names, the planned ones when
/// it names `planned` and never the archived ones, at most `most`; and whether
/// there may be more.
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
) -> Result<(Vec<BoardTask>, bool), Failure> {
    let mut tasks: BTreeMap<String, BoardTask> = BTreeMap::new();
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
        let planned = if marks(marker, "planned") {
            board.data.planned_tasks
        } else {
            Vec::new()
        };
        let ready = columns
            .into_iter()
            .filter(|column| {
                !column.is_final && (marks(marker, &column.name) || marks(marker, &column.slug))
            })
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
            return Ok((tasks.into_values().take(most).collect(), true));
        }
        let Some(next) = next else {
            return Ok((tasks.into_values().collect(), false));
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
