//! Bounded listings of the MCP servers loaded by a Codex process.

use super::{
    CodexSession, Future, McpServerStatus, SessionError, THREAD_TIMEOUT, Value, json, options,
};

/// How many pages of `mcpServerStatus/list` one listing reads at most.
pub(super) const MAX_STATUS_PAGES: usize = 20;

/// Returns every page of the MCP servers loaded by `session`, without a thread filter.
///
/// # Errors
///
/// Returns why a page could not be requested or answered.
pub(super) async fn list_mcp_servers(
    session: &mut CodexSession,
) -> Result<Vec<McpServerStatus>, SessionError> {
    let mut left = 1..MAX_STATUS_PAGES;
    let mut ask = |cursor: Option<String>| {
        let params = json!({"detail": "toolsAndAuthOnly", "cursor": cursor});
        session.request("mcpServerStatus/list", params, THREAD_TIMEOUT)
    };
    let first = ask(None)?;
    status_pages(first, |cursor| left.next().map(|_| ask(Some(cursor)))).await
}

/// The servers on the `first` page of `mcpServerStatus/list` and on each one
/// after it, which `ask` requests by the cursor the page before gave; `None`
/// from `ask` ends the listing at its page limit.
///
/// # Errors
///
/// Returns why a page couldn't be requested or answered.
pub(super) async fn status_pages<F>(
    first: F,
    mut ask: impl FnMut(String) -> Option<Result<F, SessionError>>,
) -> Result<Vec<McpServerStatus>, SessionError>
where
    F: Future<Output = Result<Value, SessionError>>,
{
    let mut servers = Vec::new();
    let mut page = first;
    loop {
        let answer = page.await?;
        servers.extend(options::mcp_status(&answer));
        let cursor = answer.get("nextCursor").and_then(Value::as_str);
        match cursor.and_then(|cursor| ask(cursor.to_owned())) {
            Some(next) => page = next?,
            None => return Ok(servers),
        }
    }
}
