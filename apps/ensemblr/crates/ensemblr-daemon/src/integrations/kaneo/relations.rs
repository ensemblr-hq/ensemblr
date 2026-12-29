//! A task's parent, which Kaneo keeps as a `subtask` relation.
use super::{Arc, Failure, KaneoAccountId, Shared, cache, call};
use crate::control::ops::workspace::trackers::Parent;
use ensemblr_kaneo::model::TaskRelation;
use serde_json::{Value, json};
use std::collections::HashSet;

/// Reads the relations naming `task` as the child of a `subtask`, oldest
/// first, through `account` in `shared`.
/// # Errors
/// Returns the REST failure.
async fn above(
    shared: &Arc<Shared>,
    account: KaneoAccountId,
    task: &str,
) -> Result<Vec<TaskRelation>, Failure> {
    let mut relations: Vec<TaskRelation> = call::request(
        shared,
        account,
        "GET",
        &format!("/task-relation/{}", call::segment(task)),
        None,
    )
    .await?;
    relations
        .retain(|relation| relation.relation_type == "subtask" && relation.target_task_id == task);
    relations.sort_by(|a, b| a.created_at.cmp(&b.created_at));
    Ok(relations)
}

/// Returns the sub-tasks of `parent`, read through `account` in `shared`.
/// # Errors
/// Returns the REST failure.
pub(super) async fn children(
    shared: &Arc<Shared>,
    account: KaneoAccountId,
    parent: &str,
) -> Result<HashSet<String>, Failure> {
    let relations: Vec<TaskRelation> = call::request(
        shared,
        account,
        "GET",
        &format!("/task-relation/{}", call::segment(parent)),
        None,
    )
    .await?;
    Ok(relations
        .into_iter()
        .filter(|relation| relation.relation_type == "subtask" && relation.source_task_id == parent)
        .map(|relation| relation.target_task_id)
        .collect())
}

/// Returns the parent of `task` read through `account` in `shared`, naming it
/// by its key when `tables` hold its project, else by its id.
/// # Errors
/// Returns the REST failure.
pub(super) async fn parent(
    shared: &Arc<Shared>,
    account: KaneoAccountId,
    task: &str,
    tables: &cache::Tables,
) -> Result<Option<Parent>, Failure> {
    // shortcut: a task with two parents shows the older one, handle more if Kaneo users make them.
    let first = above(shared, account, task).await?.into_iter().next();
    Ok(first.map(|relation| {
        let key = relation.source_task.and_then(|source| {
            let project = tables
                .projects
                .iter()
                .find(|project| project.id == source.project_id)?;
            Some(format!(
                "{}-{}",
                project.slug.to_uppercase(),
                source.number?
            ))
        });
        Parent {
            identifier: key.unwrap_or_else(|| relation.source_task_id.clone()),
            id: relation.source_task_id,
        }
    }))
}

/// Makes `parent` the parent of `task` through `account` in `shared`, or, when
/// it is empty, removes every parent the task has.
/// # Errors
/// Returns the REST failure.
pub(super) async fn set_parent(
    shared: &Arc<Shared>,
    account: KaneoAccountId,
    task: &str,
    parent: &str,
) -> Result<(), Failure> {
    if parent.is_empty() {
        for relation in above(shared, account, task).await? {
            call::request::<Value>(
                shared,
                account,
                "DELETE",
                &format!("/task-relation/{}", call::segment(&relation.id)),
                None,
            )
            .await?;
        }
        return Ok(());
    }
    call::request::<Value>(
        shared,
        account,
        "POST",
        "/task-relation",
        Some(json!({"sourceTaskId": parent, "targetTaskId": task, "relationType": "subtask"})),
    )
    .await?;
    Ok(())
}

/// Ensures `task` links `original` as related through `account` in `shared`, returning unit.
/// # Errors
/// Returns REST failures; an existing relation succeeds without another POST.
pub(super) async fn duplicate(
    shared: &Arc<Shared>,
    account: KaneoAccountId,
    task: &str,
    original: &str,
) -> Result<(), Failure> {
    let existing: Vec<TaskRelation> = call::request(
        shared,
        account,
        "GET",
        &format!("/task-relation/{}", call::segment(task)),
        None,
    )
    .await?;
    if existing.iter().any(|r| {
        r.relation_type == "related"
            && ((r.source_task_id == task && r.target_task_id == original)
                || (r.source_task_id == original && r.target_task_id == task))
    }) {
        return Ok(());
    }
    call::request::<Value>(
        shared,
        account,
        "POST",
        "/task-relation",
        Some(json!({"sourceTaskId":task,"targetTaskId":original,"relationType":"related"})),
    )
    .await?;
    Ok(())
}
