//! Fixture-backed REST route semantics.
use super::Data;
use axum::http::StatusCode;
use serde_json::{Value, json};
/// Answers `method` at `path` with optional JSON `body` against fixtures in `d`, returning status and JSON.
pub(super) fn serve(
    d: &mut Data,
    method: &str,
    path: &str,
    body: Option<Value>,
) -> (StatusCode, Value) {
    if path.starts_with("/task/tasks/") {
        return board(d, path);
    }
    let clean = path.split('?').next().unwrap_or(path);
    if method == "POST" && clean.starts_with("/task/") {
        let id = format!("task-{}", d.resources.len());
        let mut task = json!({"title":"Issue","priority":"no-priority","status":"planned","position":0,"number":null,"userId":null,"description":null,"startDate":null,"dueDate":null,"createdAt":"2026-01-01T00:00:00Z"});
        if let (Some(target), Some(fields)) = (
            task.as_object_mut(),
            body.and_then(|v| v.as_object().cloned()),
        ) {
            target.extend(fields);
        }
        task["id"] = json!(id);
        task["projectId"] = json!(clean.trim_start_matches("/task/"));
        d.resources.insert(format!("/task/{id}"), task.clone());
        return (StatusCode::OK, task);
    }
    if method == "POST" && clean.starts_with("/comment/") {
        let mut comment = body.unwrap_or_else(|| json!({}));
        comment["taskId"] = json!(clean.trim_start_matches("/comment/"));
        comment["id"] = json!(format!("comment-{}", d.requests.len()));
        comment["type"] = json!("comment");
        comment["createdAt"] = json!("2026-01-01T00:00:00Z");
        comment["updatedAt"] = comment["createdAt"].clone();
        comment["userId"] = json!("user");
        for field in [
            "externalUserName",
            "externalUserAvatar",
            "externalSource",
            "externalUrl",
            "eventData",
        ] {
            comment[field] = Value::Null;
        }
        let list = d.resources.entry(clean.into()).or_insert_with(|| json!([]));
        if let Some(list) = list.as_array_mut() {
            let mut listed = comment.clone();
            listed["user"] = json!({"name":"User","image":null});
            list.push(listed);
        }
        return (StatusCode::OK, comment);
    }
    if clean.starts_with("/label/")
        && clean.ends_with("/task")
        && matches!(method, "PUT" | "DELETE")
    {
        return write_label(d, method, clean, body.as_ref());
    }
    if clean == "/project" {
        let owner = url::Url::parse(&format!("http://fake{path}"))
            .ok()
            .and_then(|url| {
                url.query_pairs()
                    .find(|(k, _)| k == "workspaceId")
                    .map(|(_, v)| v.into_owned())
            })
            .unwrap_or_default();
        let value = d.resources.get(clean).cloned().unwrap_or_else(|| json!([]));
        return (
            StatusCode::OK,
            value.as_array().map_or(value.clone(), |rows| {
                json!(
                    rows.iter()
                        .filter(|v| v["workspaceId"] == owner)
                        .collect::<Vec<_>>()
                )
            }),
        );
    }
    if let Some(value) = d.resources.get(clean) {
        return (StatusCode::OK, value.clone());
    }
    if clean == "/search" {
        let query = url::Url::parse(&format!("http://fake{path}"))
            .ok()
            .and_then(|u| {
                u.query_pairs()
                    .find(|(k, _)| k == "q")
                    .map(|(_, v)| v.into_owned())
            })
            .unwrap_or_default();
        return (
            StatusCode::OK,
            json!({"results":[],"totalCount":0,"searchQuery":query}),
        );
    }
    if clean == "/project"
        || clean.ends_with("/members")
        || clean.starts_with("/column/")
        || clean.starts_with("/label/")
        || clean.starts_with("/comment/")
    {
        return (StatusCode::OK, json!([]));
    }
    (
        StatusCode::NOT_FOUND,
        json!({"message":"not found","code":"NOT_FOUND"}),
    )
}
/// Builds a board summary while deferring descriptions above the REST limit.
fn summary(task: &Value) -> Value {
    let mut result = task.clone();
    if task["description"]
        .as_str()
        .is_some_and(|s| s.len() > 64 * 1024)
    {
        result["description"] = Value::Null;
        result["descriptionDeferred"] = json!(true);
    }
    result["subtaskCounts"] = json!({"completed":0,"total":0});
    result["labels"] = json!([]);
    result["externalLinks"] = json!([]);
    result["recurrence"] = Value::Null;
    result
}

/// Returns a board response from `d` for the independent primary and related pages in request `path`.
fn board(d: &Data, path: &str) -> (StatusCode, Value) {
    let url = url::Url::parse(&format!("http://fake{path}")).ok();
    let clean = path.split('?').next().unwrap_or(path);
    let query = |name: &str| {
        url.as_ref().and_then(|u| {
            u.query_pairs()
                .find(|(k, _)| k == name)
                .map(|(_, v)| v.into_owned())
        })
    };

    let project = clean.trim_start_matches("/task/tasks/");
    let page = query("page")
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or(1)
        .max(1);
    let limit = query("limit")
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or(50)
        .clamp(1, 100);
    let tasks: Vec<_> = d
        .resources
        .iter()
        .filter(|(k, v)| {
            k.starts_with("/task/") && v["projectId"] == project && v.get("title").is_some()
        })
        .map(|(_, v)| {
            let mut row = summary(v);
            row["labels"] = d
                .resources
                .get(&format!(
                    "/label/task/{}",
                    v["id"].as_str().unwrap_or_default()
                ))
                .cloned()
                .unwrap_or_else(|| json!([]));
            row
        })
        .collect();
    let mut tasks = tasks;
    tasks.sort_by(|a, b| a["id"].as_str().cmp(&b["id"].as_str()));
    let related_page = query("relatedPage")
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or(1)
        .max(1);
    let planned: Vec<_> = tasks
        .iter()
        .filter(|t| t["status"] == "planned")
        .cloned()
        .collect();
    let archived: Vec<_> = tasks
        .iter()
        .filter(|t| t["status"] == "archived")
        .cloned()
        .collect();
    let related_total = planned.len().max(archived.len()).div_ceil(100).max(1);
    let related_offset = related_page.saturating_sub(1).saturating_mul(100);
    let planned: Vec<_> = planned.into_iter().skip(related_offset).take(100).collect();
    let archived: Vec<_> = archived
        .into_iter()
        .skip(related_offset)
        .take(100)
        .collect();
    let primary: Vec<_> = tasks
        .into_iter()
        .filter(|t| t["status"] != "planned" && t["status"] != "archived")
        .collect();
    let total = primary.len();
    let tasks: Vec<_> = primary
        .into_iter()
        .skip(page.saturating_sub(1).saturating_mul(limit))
        .take(limit)
        .collect();
    let columns = d
        .resources
        .get(&format!("/column/{project}"))
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let columns: Vec<_> = columns
        .into_iter()
        .map(|mut c| {
            c["tasks"] = json!(
                tasks
                    .iter()
                    .filter(|t| t["status"] == c["slug"])
                    .cloned()
                    .collect::<Vec<_>>()
            );
            c
        })
        .collect();
    (
        StatusCode::OK,
        json!({"data":{"id":project,"name":"Project","slug":"KAN","workspaceId":"org","columns":columns,"plannedTasks":planned,"archivedTasks":archived},"pagination":{"total":total,"page":page,"pageSize":limit,"totalPages":total.div_ceil(limit).max(1),"relatedPage":related_page,"relatedPageSize":100,"relatedTotalPages":related_total}}),
    )
}

/// Attaches or detaches a label using the request body and stored label, returning its wire record.
fn write_label(
    d: &mut Data,
    method: &str,
    clean: &str,
    body: Option<&Value>,
) -> (StatusCode, Value) {
    let label = clean
        .trim_start_matches("/label/")
        .trim_end_matches("/task");
    let mut record=d.resources.get(&format!("/label/{label}")).cloned().unwrap_or_else(||json!({"id":label,"name":label,"color":"#ffffff","createdAt":"2026-01-01T00:00:00Z","updatedAt":"2026-01-01T00:00:00Z","taskId":null,"workspaceId":null}));
    let task = if method == "PUT" {
        body.as_ref().and_then(|v| v["taskId"].as_str())
    } else {
        record["taskId"].as_str()
    }
    .unwrap_or_default()
    .to_owned();
    let key = format!("/label/task/{task}");
    let mut labels = d
        .resources
        .get(&key)
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    labels.retain(|v| v["id"] != label);
    record["taskId"] = if method == "PUT" {
        json!(task)
    } else {
        Value::Null
    };
    if method == "PUT" {
        labels.push(record.clone());
    }
    d.resources.insert(key, json!(labels));
    d.resources
        .insert(format!("/label/{label}"), record.clone());
    (StatusCode::OK, record)
}
