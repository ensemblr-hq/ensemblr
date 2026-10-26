//! What an agent records about its conversation and its Workspace: its
//! tab's name (a title the user gave outranks it), the Workspace's name
//! and branch (phase 4's rules, `git.renameWorkspaceOnBranch` over all),
//! a summary, and closing a tab (phase 12 Q18: the tab goes now, a turn
//! that runs finishes, and the Harness stops once it is idle).

use std::sync::Arc;

use ensemblr_control::args::conversation::{
    CloseTab, SUMMARY_MAX, SUMMARY_TITLE_MAX, SetBranchName, SetName, SetSummary,
};
use ensemblr_control::fit;
use ensemblr_control::{Origin, Reply};
use ensemblr_core::{SessionId, WorkspaceId};
use ensemblr_protocol::{Failure, Request};
use serde_json::{Value, json};

use super::Summary;
use super::scope::{self, failed, invalid};
use crate::sessions;
use crate::shared::Shared;
use crate::state::lock;
use crate::workspaces;

/// The longest tab title `set_name` keeps.
const TAB_TITLE_MAX: usize = 80;

/// `close_tab`.
pub(super) async fn close_tab(shared: &Arc<Shared>, origin: &Origin, args: &CloseTab) -> Reply {
    let target = scope::session_id(&args.chat_tab_id)?;
    let (workspace, record) = scope::recorded(shared, origin, target)?;
    scope::writes_in(origin, workspace)?;
    scope::manager_reaches(origin, &record, target)?;
    if record.closed {
        return Ok(json!({ "closed": true }));
    }
    let open = shared
        .state
        .records()
        .workspaces
        .get(&workspace)
        .map_or(0, |entry| {
            entry
                .workspace
                .sessions
                .values()
                .filter(|record| !record.closed)
                .count()
        });
    if open <= 1 {
        return Ok(json!({
            "closed": false,
            "note": "It is the Workspace's last open chat, which stays open.",
        }));
    }
    sessions::close_when_idle(shared, target)
        .await
        .map_err(|failure| failed(origin, &failure))?;
    Ok(json!({ "closed": true }))
}

/// `set_name`: the caller's tab's title, unless the user named it.
pub(super) async fn set_name(shared: &Arc<Shared>, origin: &Origin, args: &SetName) -> Reply {
    let session = scope::own(origin)?;
    let (_, record) = scope::recorded(shared, origin, session)?;
    let title = fit::head(args.title.trim(), TAB_TITLE_MAX).text;
    let given = lock(&shared.control.conversations.inner)
        .names
        .get(&session)
        .cloned();
    if let Some(current) = record
        .name
        .filter(|current| given.as_ref() != Some(current))
    {
        return Ok(json!({
            "applied": false,
            "title": current,
            "message": "The user named this tab, and their title stays. Carry on.",
        }));
    }
    let rename = Request::RenameSession {
        session,
        name: title.clone(),
    };
    sessions::handle(shared, rename)
        .await
        .map_err(|failure| failed(origin, &failure))?;
    super::named(shared, session, &title);
    Ok(json!({ "applied": true, "title": title, "message": "Your tab is named." }))
}

/// `set_branch_name`: the Workspace's name and its branch, once; again
/// only when the user asked for the name.
pub(super) async fn set_branch_name(
    shared: &Arc<Shared>,
    origin: &Origin,
    args: &SetBranchName,
) -> Reply {
    let workspace = scope::home(origin, None)?;
    let name = args.name.trim().to_owned();
    if !shared.state.user_config().git.rename_workspace_on_branch {
        return Ok(named(
            shared,
            workspace,
            false,
            "The user turned off agents naming Workspaces, so the name stays.",
        ));
    }
    let renamed = if args.user_requested == Some(true) {
        workspaces::rename(shared, workspace, None, Some(name.clone())).await
    } else {
        workspaces::set_branch_name(shared, workspace, name.clone()).await
    };
    match renamed {
        Ok(_) => Ok(named(
            shared,
            workspace,
            true,
            "The Workspace and its branch are named.",
        )),
        Err(Failure::NotNameable | Failure::BranchPinned { .. }) => Ok(named(
            shared,
            workspace,
            false,
            "The Workspace is named already, or works on a branch it adopted, which never moves. \
             Pass `userRequested: true` only when the user asked for this name.",
        )),
        Err(Failure::InvalidBranchName { .. } | Failure::InvalidName { .. }) => Err(invalid(
            format!("`{name}` can't name a branch. Use words, digits and hyphens."),
        )),
        Err(failure) => Err(failed(origin, &failure)),
    }
}

/// `set_branch_name`'s answer: the Workspace's name and branch as they
/// are now.
fn named(shared: &Shared, workspace: WorkspaceId, applied: bool, message: &str) -> Value {
    let records = shared.state.records();
    let entry = records.workspaces.get(&workspace);
    json!({
        "applied": applied,
        "name": entry.map(|entry| entry.workspace.name.to_string()),
        "branchName": entry.map(|entry| entry.workspace.branch.to_string()),
        "message": message,
    })
}

/// `set_summary`: what the caller did, kept for its conversation, each
/// field cut to its limit rather than refused.
pub(super) async fn set_summary(shared: &Arc<Shared>, origin: &Origin, args: SetSummary) -> Reply {
    let session = scope::own(origin)?;
    scope::recorded(shared, origin, session)?;
    let title = fit::head(args.title.trim(), SUMMARY_TITLE_MAX);
    let summary = fit::head(args.summary.trim(), SUMMARY_MAX);
    let mut truncated = Vec::new();
    for (field, fitted, limit) in [
        ("title", &title, SUMMARY_TITLE_MAX),
        ("summary", &summary, SUMMARY_MAX),
    ] {
        if fitted.omitted > 0 {
            truncated.push(json!({
                "field": field,
                "limit": limit,
                "length": fitted.text.chars().count() + fitted.omitted,
            }));
        }
    }
    let at = end_of(shared, session).await;
    lock(&shared.control.conversations.inner).summaries.insert(
        session,
        Summary {
            title: title.text,
            text: summary.text,
            at,
        },
    );
    let mut answer = json!({ "capturedAtOrdinal": at, "message": "Your summary is kept." });
    if !truncated.is_empty() {
        scope::put(&mut answer, "truncated", json!(truncated));
    }
    Ok(answer)
}

/// Where `session`'s timeline ends now, its waiting entries written first.
async fn end_of(shared: &Arc<Shared>, session: SessionId) -> u64 {
    let reading = Arc::clone(shared);
    tokio::task::spawn_blocking(move || {
        sessions::flush_timeline(&reading);
        sessions::timeline_end(&reading, session).seq
    })
    .await
    .unwrap_or_else(|error| {
        tracing::warn!(%session, %error, "reading where a timeline ends panicked");
        0
    })
}
