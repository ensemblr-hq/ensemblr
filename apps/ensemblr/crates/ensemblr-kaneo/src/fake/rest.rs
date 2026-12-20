//! Fixture-backed REST route semantics.
use super::Data;
use axum::http::StatusCode;
use serde_json::{Value, json};
/// Handles collection reads and task, label and comment writes using seeded resources.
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
        let mut task = body.unwrap_or_else(|| json!({}));
        task["id"] = json!(id);
        task["projectId"] = json!(clean.trim_start_matches("/task/"));
        d.resources.insert(format!("/task/{id}"), task.clone());
        return (StatusCode::OK, task);
    }
    if method == "POST" && clean.starts_with("/comment/") {
        let mut comment = body.unwrap_or_else(|| json!({}));
        comment["taskId"] = json!(clean.trim_start_matches("/comment/"));
        comment["id"] = json!(format!("comment-{}", d.requests.len()));
        let list = d.resources.entry(clean.into()).or_insert_with(|| json!([]));
        if let Some(list) = list.as_array_mut() {
            list.push(comment.clone());
        }
        return (StatusCode::OK, comment);
    }
    if clean.starts_with("/label/")
        && clean.ends_with("/task")
        && matches!(method, "PUT" | "DELETE")
    {
        let label = clean
            .trim_start_matches("/label/")
            .trim_end_matches("/task");
        let task = body
            .as_ref()
            .and_then(|v| v["taskId"].as_str())
            .unwrap_or_default();
        let key = format!("/label/task/{task}");
        let mut labels = d
            .resources
            .get(&key)
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        labels.retain(|v| v["id"] != label);
        if method == "PUT" {
            labels.push(json!({"id":label,"name":label,"color":"#ffffff"}));
        }
        d.resources.insert(key, json!(labels));
        return (StatusCode::OK, json!({"success":true}));
    }
    if let Some(value) = d.resources.get(clean) {
        return (StatusCode::OK, value.clone());
    }
    if clean == "/project"
        || clean == "/search"
        || clean.ends_with("/members")
        || clean.starts_with("/column/")
        || clean.starts_with("/label/")
        || clean.starts_with("/comment/")
    {
        (StatusCode::OK, json!([]));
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

/// Builds one board page from task fixtures and the requested page size.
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
        .map(|(_, v)| summary(v))
        .collect();
    let mut tasks = tasks;
    tasks.sort_by(|a, b| a["id"].as_str().cmp(&b["id"].as_str()));
    let total = tasks.len();
    let tasks: Vec<_> = tasks
        .into_iter()
        .skip((page - 1) * limit)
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
        json!({"data":{"id":project,"name":"Project","slug":"KAN","workspaceId":"org","columns":columns,"plannedTasks":tasks.iter().filter(|t|t["status"]=="planned").collect::<Vec<_>>(),"archivedTasks":tasks.iter().filter(|t|t["status"]=="archived").collect::<Vec<_>>()},"pagination":{"total":total,"page":page,"pageSize":limit,"totalPages":total.div_ceil(limit),"relatedPage":1,"relatedPageSize":100,"relatedTotalPages":1,"revision":d.now.to_string()}}),
    )
}
