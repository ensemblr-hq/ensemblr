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
        return create_task(d, clean, body);
    }
    if clean == "/task-relation" || clean.starts_with("/task-relation/") {
        return relations(d, method, clean, body);
    }
    if method == "POST" && clean.starts_with("/comment/") {
        return create_comment(d, clean, body);
    }
    if clean.starts_with("/label/")
        && clean.ends_with("/task")
        && matches!(method, "PUT" | "DELETE")
    {
        return write_label(d, method, clean, body.as_ref());
    }
    if clean == "/project" {
        return projects(d, path, clean);
    }
    if let Some(value) = d.resources.get(clean) {
        return (StatusCode::OK, value.clone());
    }
    if clean == "/search" {
        return search(path);
    }
    if clean.ends_with("/members")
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
/// Creates a task in `d` under `clean`'s project from `body`.
fn create_task(d: &mut Data, clean: &str, body: Option<Value>) -> (StatusCode, Value) {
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
    (StatusCode::OK, task)
}

/// Lists, creates or deletes `d`'s task relations for `method` at `clean`.
/// A pair already related by the same type, in either direction, is a 409, and
/// a dropped read or write of relations is a 404.
fn relations(d: &mut Data, method: &str, clean: &str, body: Option<Value>) -> (StatusCode, Value) {
    let named = clean
        .trim_start_matches("/task-relation")
        .trim_start_matches('/');
    let mut held = d
        .resources
        .get("/task-relation")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let operation = match method {
        "GET" => "GET /task-relation/{taskId}",
        _ => "POST /task-relation",
    };
    if matches!(method, "GET" | "POST") && d.dropped.iter().any(|op| op == operation) {
        return (
            StatusCode::NOT_FOUND,
            json!({"message":"not found","code":"NOT_FOUND"}),
        );
    }
    let answer = match method {
        "GET" => {
            let related = |id: &Value| {
                let task = d
                    .resources
                    .get(&format!("/task/{}", id.as_str().unwrap_or("")));
                task.map_or(Value::Null, |task| {
                    json!({"id":task["id"],"number":task["number"],"projectId":task["projectId"]})
                })
            };
            return (
                StatusCode::OK,
                held.iter()
                    .filter(|r| r["sourceTaskId"] == named || r["targetTaskId"] == named)
                    .map(|r| {
                        let mut row = r.clone();
                        row["sourceTask"] = related(&r["sourceTaskId"]);
                        row["targetTask"] = related(&r["targetTaskId"]);
                        row
                    })
                    .collect(),
            );
        }
        "POST" => {
            let mut relation = body.unwrap_or_else(|| json!({}));
            let (source, target) = (&relation["sourceTaskId"], &relation["targetTaskId"]);
            let exists = held.iter().any(|r| {
                r["relationType"] == relation["relationType"]
                    && ((r["sourceTaskId"] == *source && r["targetTaskId"] == *target)
                        || (r["sourceTaskId"] == *target && r["targetTaskId"] == *source))
            });
            if exists {
                return (
                    StatusCode::CONFLICT,
                    json!({"message":"This relation already exists","code":"CONFLICT"}),
                );
            }
            relation["id"] = json!(format!("relation-{}", d.requests.len()));
            relation["createdAt"] = json!("2026-01-01T00:00:00Z");
            held.push(relation.clone());
            relation
        }
        "DELETE" => {
            let Some(at) = held.iter().position(|r| r["id"] == named) else {
                return (
                    StatusCode::NOT_FOUND,
                    json!({"message":"Task relation not found","code":"NOT_FOUND"}),
                );
            };
            held.remove(at)
        }
        _ => return (StatusCode::NOT_FOUND, Value::Null),
    };
    d.resources.insert("/task-relation".into(), json!(held));
    (StatusCode::OK, answer)
}

/// Adds the comment `body` to `clean`'s task in `d`, listed with its author.
fn create_comment(d: &mut Data, clean: &str, body: Option<Value>) -> (StatusCode, Value) {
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
    (StatusCode::OK, comment)
}

/// Returns the value of `path`'s query parameter `name`, empty without one.
fn query(path: &str, name: &str) -> String {
    url::Url::parse(&format!("http://fake{path}"))
        .ok()
        .and_then(|url| {
            url.query_pairs()
                .find(|(k, _)| k == name)
                .map(|(_, v)| v.into_owned())
        })
        .unwrap_or_default()
}

/// Lists `d`'s projects at `clean` that belong to `path`'s workspace.
fn projects(d: &Data, path: &str, clean: &str) -> (StatusCode, Value) {
    let owner = query(path, "workspaceId");
    let value = d.resources.get(clean).cloned().unwrap_or_else(|| json!([]));
    (
        StatusCode::OK,
        value.as_array().map_or(value.clone(), |rows| {
            json!(
                rows.iter()
                    .filter(|v| v["workspaceId"] == owner)
                    .collect::<Vec<_>>()
            )
        }),
    )
}

/// Answers `path`'s search with no hits, echoing its query.
fn search(path: &str) -> (StatusCode, Value) {
    (
        StatusCode::OK,
        json!({"results":[],"totalCount":0,"searchQuery":query(path, "q")}),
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

/// Returns the task page and its bounded related records from fixtures `d` for
/// request `path`, or the answer set for the project's board, whatever its query.
fn board(d: &Data, path: &str) -> (StatusCode, Value) {
    let clean = path.split('?').next().unwrap_or(path);

    if let Some(value) = d.resources.get(clean) {
        return (StatusCode::OK, value.clone());
    }
    let project = clean.trim_start_matches("/task/tasks/");
    let page = query(path, "page").parse::<usize>().unwrap_or(1).max(1);
    let limit = query(path, "limit")
        .parse::<usize>()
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
    let related_page = query(path, "relatedPage")
        .parse::<usize>()
        .unwrap_or(1)
        .max(1);
    let related_offset = related_page.saturating_sub(1).saturating_mul(100);
    let total = tasks.len();
    let mut tasks: Vec<_> = tasks
        .into_iter()
        .skip(page.saturating_sub(1).saturating_mul(limit))
        .take(limit)
        .collect();
    let label_count = page_labels(&mut tasks, related_offset);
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
    let columns = d
        .resources
        .get(&format!("/column/{project}"))
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let related_total = label_count.max(columns.len()).div_ceil(100).max(1);
    let columns: Vec<_> = columns
        .into_iter()
        .enumerate()
        .filter(|(index, c)| {
            (*index >= related_offset && *index < related_offset.saturating_add(100))
                || tasks.iter().any(|t| t["status"] == c["slug"])
        })
        .map(|(_, c)| c)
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

/// Slices `tasks`' labels at `offset`, returning the total before paging and retaining each label's task association.
fn page_labels(tasks: &mut [Value], offset: usize) -> usize {
    let mut labels: Vec<_> = tasks
        .iter()
        .flat_map(|t| {
            t["labels"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|l| (t["id"].clone(), l.clone()))
        })
        .collect();
    labels.sort_by(|a, b| a.1["id"].as_str().cmp(&b.1["id"].as_str()));
    let total = labels.len();
    let labels: Vec<_> = labels.into_iter().skip(offset).take(100).collect();
    for task in tasks {
        task["labels"] = json!(
            labels
                .iter()
                .filter(|(id, _)| *id == task["id"])
                .map(|(_, l)| l)
                .collect::<Vec<_>>()
        );
    }
    total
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
