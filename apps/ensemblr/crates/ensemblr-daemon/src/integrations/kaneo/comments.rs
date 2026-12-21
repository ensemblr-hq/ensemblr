//! Kaneo comments through the account call lane.
use super::{Arc, Failure, KaneoAccountId, Shared, call, changed};
/// Reads comments for `id` through `account` in `shared`.
/// # Errors
/// Returns authenticated REST or decoding failures.
pub(super) async fn read(
    shared: &Arc<Shared>,
    account: KaneoAccountId,
    id: &str,
) -> Result<Vec<ensemblr_protocol::IssueComment>, Failure> {
    let task = super::reads::task(shared, account, id).await?;
    let id = task.id.as_str();
    let mut comments: Vec<ensemblr_kaneo::model::Comment> = call::request(
        shared,
        account,
        "GET",
        &format!("/comment/{}", call::segment(id)),
        None,
    )
    .await?;
    comments.sort_by(|a, b| a.created_at.cmp(&b.created_at));
    Ok(comments
        .into_iter()
        .map(|c| ensemblr_protocol::IssueComment {
            id: c.id,
            author: Some(c.user.name),
            body: c.content,
            created_at: c.created_at,
        })
        .collect())
}
/// Posts `body` to `id` as `account` in `shared`, returning its remote id.
/// # Errors
/// Returns REST failures; the common guardrails validate user input before this boundary.
pub(super) async fn write(
    shared: &Arc<Shared>,
    account: KaneoAccountId,
    id: &str,
    body: &str,
) -> Result<String, Failure> {
    let task = super::reads::task(shared, account, id).await?;
    let id = task.id.as_str();
    let value: serde_json::Value = call::request(
        shared,
        account,
        "POST",
        &format!("/comment/{}", call::segment(id)),
        Some(serde_json::json!({"content":body})),
    )
    .await?;
    changed(shared);
    value
        .get("id")
        .and_then(serde_json::Value::as_str)
        .map(str::to_owned)
        .ok_or(Failure::Internal)
}
