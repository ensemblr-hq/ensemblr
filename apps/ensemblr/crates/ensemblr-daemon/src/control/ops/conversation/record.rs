//! What an agent records about its conversation and its Workspace: its
//! tab's name (a title the user gave outranks it), the Workspace's name
//! and branch (phase 4's rules, `git.renameWorkspaceOnBranch` over all),
//! a summary, and closing a tab (phase 12 Q18: the tab goes now, a turn
//! that runs finishes, and the Harness stops once it is idle).

use std::path::PathBuf;
use std::sync::Arc;

use chrono::Utc;
use ensemblr_control::args::conversation::{
    CloseTab, SUMMARY_MAX, SUMMARY_TITLE_MAX, SetBranchName, SetName, SetSummary,
};
use ensemblr_control::fit;
use ensemblr_control::{Code, Envelope, Origin, Reply};
use ensemblr_core::{SessionId, WorkspaceId};
use ensemblr_protocol::Failure;
use serde_json::{Value, json};

use super::Summary;
use super::scope::{self, failed, invalid};
use crate::sessions;
use crate::shared::Shared;
use crate::state::lock;
use crate::{summaries, workspaces};

/// The longest tab title `set_name` keeps.
const TAB_TITLE_MAX: usize = 80;

/// `close_tab`. The target's own sub-agents close with it, every level
/// down, even when its tab was closed already: a Leaf whose Manager closed
/// has nobody left to report to, and its tab would stay open for good.
pub(super) async fn close_tab(shared: &Arc<Shared>, origin: &Origin, args: &CloseTab) -> Reply {
    let target = scope::session_id(&args.chat_tab_id)?;
    let (workspace, record) = scope::recorded(shared, origin, target)?;
    let below = open_sub_agents(shared, workspace, target);
    if record.closed && below.is_empty() {
        return Ok(json!({ "closed": true }));
    }
    if open_besides(shared, workspace, target, &below) == 0 {
        return Ok(json!({
            "closed": record.closed,
            "note": if below.is_empty() {
                "It is the Workspace's last open chat, which stays open."
            } else {
                "It and its sub-agents hold the Workspace's last open chats, which stay open."
            },
        }));
    }
    if !record.closed {
        sessions::close_when_idle(shared, target)
            .await
            .map_err(|failure| failed(origin, &failure))?;
    }
    let mut also = Vec::new();
    for session in below {
        match sessions::close_when_idle(shared, session).await {
            Ok(_) => also.push(session.to_string()),
            Err(failure) => {
                tracing::warn!(%session, %failure, "a sub-agent's tab stayed open");
            }
        }
    }
    if also.is_empty() {
        Ok(json!({ "closed": true }))
    } else {
        Ok(json!({ "closed": true, "alsoClosed": also }))
    }
}

/// How many of `workspace`'s chats stay open once `target` and `below`
/// close.
fn open_besides(
    shared: &Shared,
    workspace: WorkspaceId,
    target: SessionId,
    below: &[SessionId],
) -> usize {
    shared
        .state
        .records()
        .workspaces
        .get(&workspace)
        .map_or(0, |entry| {
            entry
                .workspace
                .sessions
                .iter()
                .filter(|(id, record)| !record.closed && **id != target && !below.contains(id))
                .count()
        })
}

/// The open sub-agents under `parent` in `workspace`, every level down,
/// through closed ones too.
fn open_sub_agents(shared: &Shared, workspace: WorkspaceId, parent: SessionId) -> Vec<SessionId> {
    let records = shared.state.records();
    let Some(entry) = records.workspaces.get(&workspace) else {
        return Vec::new();
    };
    let sessions = &entry.workspace.sessions;
    let mut found: Vec<SessionId> = Vec::new();
    let mut parents = vec![parent];
    while let Some(above) = parents.pop() {
        for (id, record) in sessions {
            if record.lineage.is_child_of(above) && !found.contains(id) {
                found.push(*id);
                parents.push(*id);
            }
        }
    }
    found.retain(|id| sessions.get(id).is_some_and(|record| !record.closed));
    found
}

/// `set_name`: titles the tab of `origin`'s Session with `args`' title, held
/// in `shared`, unless the user named it. Answers whether it applied, and the
/// title the tab has; `internal` when who named the tab can't be read or kept,
/// and the tab's title stays.
pub(super) fn set_name(shared: &Shared, origin: &Origin, args: &SetName) -> Reply {
    let session = scope::own(origin)?;
    let (workspace, record) = scope::recorded(shared, origin, session)?;
    let title = fit::head(args.title.trim(), TAB_TITLE_MAX)
        .text
        .trim_end()
        .to_owned();
    if let Some(current) = record.name {
        let given = super::given_name(shared, session).map_err(|error| {
            tracing::warn!(%session, %error, "couldn't read a tab's given name");
            Envelope::new(
                Code::Internal,
                "Ensemblr couldn't check who named this tab, so its title stays. Retry once.",
            )
        })?;
        if given.as_ref() != Some(&current) {
            return Ok(json!({
                "applied": false,
                "title": current,
                "message": "The user named this tab, and their title stays. Carry on.",
            }));
        }
    }
    if title.is_empty() {
        let field = "name".to_owned();
        return Err(failed(origin, &Failure::InvalidRequest { field }));
    }
    if record.closed {
        return Err(failed(origin, &Failure::SessionClosed { session }));
    }
    super::rename_tab(shared, workspace, session, &title)
        .map_err(|failure| failed(origin, &failure))?;
    Ok(json!({ "applied": true, "title": title, "message": "Your tab is named." }))
}

/// `set_branch_name`: the Workspace's name and its branch, once; again
/// only when the user asked for the name.
pub(super) async fn set_branch_name(
    shared: &Arc<Shared>,
    origin: &Origin,
    args: &SetBranchName,
) -> Reply {
    let workspace = scope::home(origin, args.workspace_id.as_deref())?;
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
        Err(Failure::BranchExists { branch }) => Err(Envelope::new(
            Code::Conflict,
            format!("A branch `{branch}` exists already. Pick another name."),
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

/// `set_summary`: what the caller did, kept for its conversation and
/// saved in its Workspace's `.context/summaries/` (best effort: a failed
/// write is logged and named in the answer), each field cut to its limit
/// rather than refused.
pub(super) async fn set_summary(shared: &Arc<Shared>, origin: &Origin, args: SetSummary) -> Reply {
    let session = scope::own(origin)?;
    let (workspace, record) = scope::recorded(shared, origin, session)?;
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
    let saved = save(
        shared,
        workspace,
        Owned {
            session,
            tab: record.name,
            title: title.text.clone(),
            text: summary.text.clone(),
        },
    )
    .await;
    lock(&shared.control.conversations.inner).summaries.insert(
        session,
        Summary {
            title: title.text,
            text: summary.text,
            at,
        },
    );
    let mut answer = match saved {
        Ok(path) => json!({
            "capturedAtOrdinal": at,
            "path": path.display().to_string(),
            "message": format!("Your summary is kept, and saved to `{}`.", path.display()),
        }),
        Err(problem) => json!({
            "capturedAtOrdinal": at,
            "message": format!(
                "Your summary is kept, but it couldn't be saved in the Workspace: {problem}."
            ),
        }),
    };
    if !truncated.is_empty() {
        scope::put(&mut answer, "truncated", json!(truncated));
    }
    Ok(answer)
}

/// A summary to save, owned so it can move to a blocking thread.
struct Owned {
    session: SessionId,
    tab: Option<String>,
    title: String,
    text: String,
}

/// Saves `summary` in `workspace`'s worktree, off the async runtime's
/// threads: the path written, relative to the worktree, or why it wasn't.
async fn save(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    summary: Owned,
) -> Result<PathBuf, String> {
    let worktree = workspaces::live_worktree(shared, workspace).map_err(|failure| {
        tracing::warn!(session = %summary.session, ?failure, "no worktree to save a summary in");
        "the Workspace has no live worktree".to_owned()
    })?;
    let session = summary.session;
    // The path is relative to the root worktree; a Session in a Child
    // worktree works elsewhere, so it gets the absolute one (ADR 0205).
    let in_child =
        sessions::recorded(shared, session).is_ok_and(|(_, record)| record.worktree.is_some());
    let root = worktree.clone();
    let written = tokio::task::spawn_blocking(move || {
        summaries::save(
            &worktree,
            &summaries::Capture {
                session: summary.session,
                tab: summary.tab.as_deref(),
                title: &summary.title,
                text: &summary.text,
                at: Utc::now(),
            },
        )
    })
    .await;
    match written {
        Ok(Ok(path)) if in_child => Ok(root.join(path)),
        Ok(Ok(path)) => Ok(path),
        Ok(Err(error)) => {
            tracing::warn!(%session, %error, "couldn't save a summary in its Workspace");
            Err(error.to_string())
        }
        Err(error) => {
            tracing::warn!(%session, %error, "saving a summary panicked");
            Err("saving it failed".to_owned())
        }
    }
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
