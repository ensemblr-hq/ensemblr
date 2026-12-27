//! REST identity resolution and neutral row conversion.
use super::{Arc, Failure, Shared, accounts, cache, call, comments, relations, sync};
use crate::control::ops::workspace::trackers::Issue;
use ensemblr_core::integrations::{
    IssueContainer, IssueOwner, KaneoAccountId, KaneoOrganizationId, KaneoStates, Person,
    TrackerAccountRef, TrackerIssue, TrackerKey,
};
use ensemblr_kaneo::model::{KaneoProject, Task};
use ensemblr_protocol::{KaneoAccountInfo, KaneoOrganization};

/// Maps Kaneo `priority` onto the common zero-to-four scale.
pub(super) fn priority(priority: &str) -> u8 {
    match priority {
        "urgent" => 1,
        "high" => 2,
        "medium" => 3,
        "low" => 4,
        _ => 0,
    }
}
/// Maps a neutral `priority` to Kaneo's REST spelling.
pub(super) fn priority_name(priority: u8) -> &'static str {
    match priority {
        1 => "urgent",
        2 => "high",
        3 => "medium",
        4 => "low",
        _ => "no-priority",
    }
}
/// Returns the project of `task` in `tables` and that project's organization,
/// or `None` when `account` no longer reaches either.
fn home<'a>(
    account: &'a KaneoAccountInfo,
    tables: &'a cache::Tables,
    task: &Task,
) -> Option<(&'a KaneoProject, &'a KaneoOrganization)> {
    let project = tables.projects.iter().find(|p| p.id == task.project_id)?;
    let owner = account
        .organizations
        .iter()
        .find(|o| o.id == project.workspace_id)?;
    Some((project, owner))
}
/// Returns `account`'s cached tables in `shared`, and the cached tasks of the
/// projects it still reaches, for a list to show. A sync that paused after
/// reading a smaller membership leaves the others cached until it ends.
/// # Errors
/// Returns Internal for corrupt storage.
pub(super) fn reachable(
    shared: &Shared,
    account: &KaneoAccountInfo,
) -> Result<(cache::Tables, Vec<Task>), Failure> {
    let tables = cache::tables(shared, account.id)?;
    let mut tasks = cache::tasks(shared, account.id)?;
    tasks.retain(|task| home(account, &tables, task).is_some());
    Ok((tables, tasks))
}
/// Builds a neutral row for `task`, using account `account` and cached `tables`.
/// # Errors
/// Returns Internal if the project or organization cannot be resolved.
pub(super) fn row(
    account: &KaneoAccountInfo,
    tables: &cache::Tables,
    task: &Task,
) -> Result<TrackerIssue, Failure> {
    let (project, owner) = home(account, tables, task).ok_or(Failure::Internal)?;
    let column = tables.columns.iter().find(|c| {
        c.project_id == task.project_id && (c.slug == task.status || c.id == task.status)
    });
    let key = format!(
        "{}-{}",
        project.slug.to_uppercase(),
        task.number.unwrap_or_default()
    );
    let user = task.user_id.as_ref().map(|id| Person {
        id: id.clone(),
        name: tables
            .users
            .iter()
            .find(|u| u.id == *id)
            .map_or_else(|| id.clone(), |u| u.name.clone()),
    });
    Ok(TrackerIssue {
        key: TrackerKey::Kaneo {
            organization: KaneoOrganizationId::new(&owner.id),
            key: key.clone(),
        },
        identifier: key.clone(),
        title: task.title.clone(),
        url: format!(
            "{}/{}/task/{}",
            account.address,
            call::segment(&owner.slug),
            call::segment(&key)
        ),
        container: Some(IssueContainer {
            id: project.id.clone(),
            key: project.slug.clone(),
            name: project.name.clone(),
        }),
        project_name: Some(project.name.clone()),
        priority: priority(&task.priority),
        state: KaneoStates::state(
            column.map_or(task.status.as_str(), |c| c.slug.as_str()),
            column.is_some_and(|c| c.is_final),
        ),
        state_name: column.map_or_else(|| task.status.clone(), |c| c.name.clone()),
        assignee: user,
        viewer: (!account.user.id.is_empty()).then(|| account.user.id.clone()),
        owner: Some(IssueOwner {
            id: owner.id.clone(),
            name: owner.name.clone(),
        }),
        account: Some(TrackerAccountRef::Kaneo(account.id)),
        takers: Vec::new(),
        updated_at: task.created_at.clone(),
    })
}
/// Whether `id` reads as a ticket key, a project's slug and a number.
pub(super) fn is_ticket(id: &str) -> bool {
    id.rsplit_once('-').is_some_and(|(prefix, number)| {
        !prefix.is_empty() && !number.is_empty() && number.bytes().all(|c| c.is_ascii_digit())
    })
}
/// Reads the task with ticket key `id` in the organization `slug` through
/// `account` in `shared`.
/// # Errors
/// Returns the lookup failure.
pub(super) async fn by_ticket(
    shared: &Arc<Shared>,
    account: KaneoAccountId,
    id: &str,
    slug: &str,
) -> Result<Task, Failure> {
    call::request(
        shared,
        account,
        "GET",
        &format!(
            "/task/by-ticket-id/{}?workspaceSlug={}",
            call::segment(id),
            call::segment(slug)
        ),
        None,
    )
    .await
}
/// Reads `id` through `account` in `shared`, resolving keys with an organization slug.
/// # Errors
/// Returns the lookup failure or refuses multiple organization matches.
pub(super) async fn task(
    shared: &Arc<Shared>,
    account: KaneoAccountId,
    id: &str,
) -> Result<Task, Failure> {
    match call::request(
        shared,
        account,
        "GET",
        &format!("/task/{}", call::segment(id)),
        None,
    )
    .await
    {
        Ok(task) => return Ok(task),
        Err(error)
            if super::problem::code(&error) == ensemblr_protocol::TrackerProblem::NotFound
                && is_ticket(id) => {}
        Err(error) => return Err(error),
    }
    let row = accounts::get(shared, account)?;
    let mut found = Vec::new();
    for org in row.organizations {
        let result = by_ticket(shared, account, id, &org.slug).await;
        match result {
            Ok(task) => found.push(task),
            Err(error)
                if super::problem::code(&error) == ensemblr_protocol::TrackerProblem::NotFound => {}
            Err(error) => return Err(error),
        }
    }
    match found.as_slice() {
        [task] => Ok(task.clone()),
        [] => Err(super::problem::shared_failure(
            ensemblr_protocol::TrackerProblem::NotFound,
        )),
        _ => Err(Failure::InvalidRequest {
            field: "account".into(),
        }),
    }
}
/// Converts `task` and its neutral `row` to the frozen control DTO.
pub(super) fn control(
    task: &Task,
    row: &TrackerIssue,
    account: KaneoAccountId,
    tables: &cache::Tables,
) -> Issue {
    let column = tables.columns.iter().find(|c| {
        c.project_id == task.project_id && (c.id == task.status || c.slug == task.status)
    });
    Issue {
        id: task.id.clone(),
        identifier: row.identifier.clone(),
        title: task.title.clone(),
        team_id: task.project_id.clone(),
        team_key: row
            .container
            .as_ref()
            .map_or_else(String::new, |p| p.key.clone()),
        state_id: column.map_or_else(|| task.status.clone(), |c| c.id.clone()),
        state: Some(
            serde_json::to_value(row.state)
                .ok()
                .and_then(|v| v.as_str().map(str::to_owned))
                .unwrap_or_default(),
        ),
        assignee_id: task.user_id.clone(),
        priority: row.priority,
        url: Some(row.url.clone()),
        account_id: TrackerAccountRef::Kaneo(account).to_string(),
        description: task.description.clone(),
        ..Issue::default()
    }
}
/// Reads `id`'s full detail through `account` in `shared` at `depth`.
/// `WithParent` also reads its parent, unless the instance has no task relations.
/// # Errors
/// Returns service or metadata interpretation failures.
pub(super) async fn detail(
    shared: &Arc<Shared>,
    account: KaneoAccountId,
    id: &str,
    depth: super::super::tracker::ReadDepth,
) -> Result<super::super::tracker::IssueDetail, Failure> {
    let mut task = task(shared, account, id).await?;
    let mut tables = cache::tables(shared, account)?;
    if tables.projects.is_empty() {
        sync::refresh(shared, account, true).await?;
        tables = cache::tables(shared, account)?;
    }
    let detailed = depth != super::super::tracker::ReadDepth::Lookup;
    let comments = if detailed {
        if task.description_deferred == Some(true) {
            let description: serde_json::Value = call::request(
                shared,
                account,
                "GET",
                &format!("/task/{}/description", call::segment(&task.id)),
                None,
            )
            .await?;
            task.description = description
                .get("content")
                .and_then(serde_json::Value::as_str)
                .map(str::to_owned);
        }
        comments::read(shared, account, &task.id).await?
    } else {
        Vec::new()
    };
    let (parent, parent_unavailable) = if depth == super::super::tracker::ReadDepth::WithParent {
        match relations::parent(shared, account, &task.id, &tables).await {
            Ok(parent) => (parent, false),
            Err(error)
                if super::problem::code(&error) == ensemblr_protocol::TrackerProblem::NotFound =>
            {
                (None, true)
            }
            Err(error) => return Err(error),
        }
    } else {
        (None, false)
    };
    let row = row(&accounts::get(shared, account)?, &tables, &task)?;
    let control = Issue {
        parent,
        parent_unavailable,
        comments: comments
            .iter()
            .map(
                |comment| crate::control::ops::workspace::trackers::IssueComment {
                    id: comment.id.clone(),
                    body: comment.body.clone(),
                    author: comment.author.clone(),
                    created_at: comment.created_at.clone(),
                },
            )
            .collect(),
        ..control(&task, &row, account, &tables)
    };
    Ok(super::super::tracker::IssueDetail {
        wire: Some(ensemblr_protocol::IssueDetail {
            due_date: task.due_date.clone(),
            state_name: row.state_name.clone(),
            issue: row,
            state_id: control.state_id.clone(),
            description: task.description.clone(),
            comments,
            labels: if detailed {
                call::request::<Vec<ensemblr_kaneo::model::Label>>(
                    shared,
                    account,
                    "GET",
                    &format!("/label/task/{}", call::segment(&task.id)),
                    None,
                )
                .await?
                .into_iter()
                .map(|l| ensemblr_protocol::NamedChoice {
                    id: l.id,
                    name: l.name,
                })
                .collect()
            } else {
                tables
                    .issue_labels
                    .get(&task.id)
                    .into_iter()
                    .flatten()
                    .map(|l| ensemblr_protocol::NamedChoice {
                        id: l.id.clone(),
                        name: l.name.clone(),
                    })
                    .collect()
            },
            comments_incomplete: false,
            cycle: None,
            branch_name: None,
        }),
        control,
    })
}
