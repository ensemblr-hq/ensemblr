//! Child worktrees for an agent (ADR 0205, 0206): `list_worktrees`,
//! `merge_worktree` and `discard_worktree`, the answer to a cut that
//! `start_conversation` makes, and what each refusal tells the agent to do
//! next. The git work is `workspaces::children`'s; this is the control
//! layer's scope and words.

use ensemblr_control::args::workspace::Args;
use ensemblr_control::{Code, Envelope, Origin, Reply};
use ensemblr_core::worktree::{MergeRefusal, WorktreeState};
use ensemblr_core::{WorkspaceId, WorktreeId};
use ensemblr_protocol::{Failure, WorktreeSummary};
use serde_json::{Value, json};

use crate::shared::Shared;
use crate::workspaces::children;

/// `listWorktrees`, `mergeWorktree` and `discardWorktree`; `None` for any
/// other op.
pub(super) async fn route(shared: &Shared, origin: &Origin, args: &Args) -> Option<Reply> {
    Some(match args {
        Args::ListWorktrees(_) => list(shared, origin),
        Args::MergeWorktree(args) => merge(shared, origin, &args.worktree_id).await,
        Args::DiscardWorktree(args) => discard(shared, origin, &args.worktree_id).await,
        _ => return None,
    })
}

/// The caller's own Session's worktree: `None` for the root worktree, and
/// for a caller that is no Session.
pub(crate) fn callers_worktree(shared: &Shared, origin: &Origin) -> Option<WorktreeId> {
    let session = origin.session()?;
    crate::sessions::recorded(shared, session)
        .ok()
        .and_then(|(_, record)| record.worktree)
}

/// The Workspace and Child worktree a call names. A sub-agent names no
/// worktree but its own (ADR 0206).
///
/// # Errors
///
/// `invalid-args` for an id that isn't one, `not-found` for a worktree the
/// Workspace never cut, `denied-scope` for a sub-agent naming another's.
pub(crate) fn named(
    shared: &Shared,
    origin: &Origin,
    text: &str,
) -> Result<(WorkspaceId, WorktreeId), Envelope> {
    let workspace = crate::control::dispatch::scope::target(shared, origin, None)?;
    let id = text.trim().parse::<WorktreeId>().map_err(|_| {
        Envelope::new(
            Code::InvalidArgs,
            format!(
                "`{text}` isn't a worktree id. {} lists them.",
                tool(origin, "list_worktrees")
            ),
        )
    })?;
    let known = shared
        .state
        .records()
        .workspaces
        .get(&workspace)
        .is_some_and(|entry| entry.workspace.children.contains_key(&id));
    if !known {
        return Err(Envelope::new(
            Code::NotFound,
            format!(
                "This workspace has no worktree `{id}`. {} lists its worktrees.",
                tool(origin, "list_worktrees")
            ),
        ));
    }
    if origin.lineage.depth > 0 && callers_worktree(shared, origin) != Some(id) {
        return Err(Envelope::new(
            Code::DeniedScope,
            "You work in one worktree and name no other. Leave out `worktreeId`, or say in \
             your report what the other worktree needs.",
        ));
    }
    Ok((workspace, id))
}

/// `list_worktrees`: every Child worktree of the caller's Workspace, in
/// every state.
fn list(shared: &Shared, origin: &Origin) -> Reply {
    let workspace = crate::control::dispatch::scope::target(shared, origin, None)?;
    let record = shared
        .state
        .records()
        .workspaces
        .get(&workspace)
        .map(|entry| entry.workspace.clone())
        .ok_or_else(|| Envelope::new(Code::NotFound, "That workspace isn't here."))?;
    let worktrees: Vec<Value> = children::summaries(shared, &record)
        .iter()
        .map(|summary| summary_json(shared, workspace, summary))
        .collect();
    Ok(json!({ "worktrees": worktrees }))
}

/// A child as `list_worktrees` shows it.
fn summary_json(shared: &Shared, workspace: WorkspaceId, summary: &WorktreeSummary) -> Value {
    let live = summary.state == WorktreeState::Live;
    json!({
        "worktreeId": summary.id.to_string(),
        "name": summary.name.as_str(),
        "branch": summary.branch.as_str(),
        "state": state_word(&summary.state),
        "path": live.then(|| children::path(shared, workspace, summary.id)).flatten(),
        "ahead": summary.ahead,
        "behind": summary.behind,
        "dirty": summary.dirty,
        "sessions": summary.sessions,
        "working": summary.working,
    })
}

/// A child's state as the tools word it.
const fn state_word(state: &WorktreeState) -> &'static str {
    match state {
        WorktreeState::Live => "live",
        WorktreeState::Merged { .. } => "merged",
        WorktreeState::Discarded => "discarded",
    }
}

/// `merge_worktree`: the child's commits into the root's branch.
async fn merge(shared: &Shared, origin: &Origin, text: &str) -> Reply {
    let (workspace, worktree) = named(shared, origin, text)?;
    let merged = children::merge_back(shared, workspace, worktree)
        .await
        .map_err(|failure| envelope(origin, &failure))?;
    let files = merged_paths(shared, workspace, merged.commit.as_str()).await;
    crate::sessions::child_notes::merged_files(shared, worktree, files);
    Ok(json!({
        "merged": true,
        "worktreeId": worktree.to_string(),
        "commit": merged.commit.as_str(),
        "filesChanged": merged.files_changed,
        "message": "Merged into the root branch. The child's conversations are closed and its \
                    folder and branch are gone. Re-run the checks on the root before you merge \
                    the next one.",
    }))
}

/// The most files a merge's note remembers.
const MERGED_PATHS_KEPT: usize = 200;

/// The files the merge `commit` changed in the root, against the root's tip
/// before it (the commit's first parent): the note the other roots get.
/// Empty when git can't say; the note then names the child alone.
async fn merged_paths(shared: &Shared, workspace: WorkspaceId, commit: &str) -> Vec<String> {
    let Ok(root) = crate::workspaces::live_worktree(shared, workspace) else {
        return Vec::new();
    };
    let mut command = crate::git::cli::git(&shared.config, &root, &[]);
    command.args(["diff", "--name-only", &format!("{commit}^1"), commit]);
    match command.output().await {
        Ok(ran) if ran.status.success() => String::from_utf8_lossy(&ran.stdout)
            .lines()
            .take(MERGED_PATHS_KEPT)
            .map(str::to_owned)
            .collect(),
        _ => Vec::new(),
    }
}

/// `discard_worktree`: the child's folder, branch and conversations, kept
/// as a snapshot ref.
async fn discard(shared: &Shared, origin: &Origin, text: &str) -> Reply {
    let (workspace, worktree) = named(shared, origin, text)?;
    let snapshot = children::discard(shared, workspace, worktree)
        .await
        .map_err(|failure| envelope(origin, &failure))?;
    Ok(json!({
        "discarded": true,
        "worktreeId": worktree.to_string(),
        "snapshotRef": snapshot,
        "message": "Discarded. Its work is kept under `snapshotRef` in git if you need it back.",
    }))
}

/// What a child's cut adds to `start_conversation`'s answer, or what a
/// Session opened in a live child adds: `worktreeId`, `branch`, `path`.
pub(crate) fn placement(
    shared: &Shared,
    workspace: WorkspaceId,
    worktree: WorktreeId,
) -> Vec<(&'static str, Value)> {
    let branch = shared
        .state
        .records()
        .workspaces
        .get(&workspace)
        .and_then(|entry| entry.workspace.children.get(&worktree))
        .map(|child| child.branch.as_str().to_owned());
    vec![
        ("worktreeId", json!(worktree.to_string())),
        ("branch", json!(branch)),
        ("path", json!(children::path(shared, workspace, worktree))),
    ]
}

/// What a worktree failure tells the agent, and what to do next; `None` for
/// a failure that isn't one of them.
pub(crate) fn failure_envelope(origin: &Origin, failure: &Failure) -> Option<Envelope> {
    Some(match failure {
        Failure::MergeRefused { refusal } => refused(origin, refusal),
        Failure::WorktreeCutRefused { message } => Envelope::new(Code::Conflict, message.clone()),
        Failure::WorktreeNotFound => Envelope::new(
            Code::NotFound,
            format!(
                "That worktree is gone (merged or discarded). {} lists the live ones.",
                tool(origin, "list_worktrees")
            ),
        ),
        Failure::InvalidName { problem } => Envelope::new(
            Code::InvalidArgs,
            format!("`worktreeName` is refused: {problem}. Pick a plain name, such as `parser`."),
        ),
        _ => return None,
    })
}

/// [`failure_envelope`], and for any other failure a generic internal one.
fn envelope(origin: &Origin, failure: &Failure) -> Envelope {
    failure_envelope(origin, failure).unwrap_or_else(|| match failure {
        Failure::UnknownWorkspace { .. } | Failure::NoLiveWorkspace => Envelope::new(
            Code::NotFound,
            "That workspace has no live worktree (it's archived or gone).",
        ),
        Failure::WorkspaceBusy { .. } => Envelope::new(
            Code::Conflict,
            "The workspace is busy with another change. Try again in a moment.",
        ),
        failure => {
            tracing::warn!(?failure, "a worktree op failed");
            Envelope::new(
                Code::Internal,
                "Ensemblr couldn't do that. Retry once; if it fails again, tell the user.",
            )
        }
    })
}

/// A merge's refusal, worded as the next step.
fn refused(origin: &Origin, refusal: &MergeRefusal) -> Envelope {
    let files = |files: &[String]| files.join(", ");
    let conflict = |message: String| Envelope::new(Code::Conflict, message);
    match refusal {
        MergeRefusal::GitTooOld => conflict(
            "Merging a worktree needs git 2.38 or newer on this machine, and the installed git \
             is older. Tell the user; nothing changed."
                .to_owned(),
        ),
        MergeRefusal::ChildBusy { sessions } => conflict(format!(
            "{} conversation(s) still work in that worktree. Wait for them with {}, or close \
             them, then merge again. Nothing changed.",
            sessions.len(),
            tool(origin, "wait_for_agents")
        )),
        MergeRefusal::ChildDirty { files: dirty } => conflict(format!(
            "The worktree has uncommitted files: {}. Ask the child's agent to commit them \
             with {}, then merge again. Nothing changed.",
            files(dirty),
            tool(origin, "send_follow_up")
        )),
        MergeRefusal::NothingToMerge => conflict(
            "The child has no commits the root branch lacks, so there is nothing to merge. \
             Discard it if you are done with it."
                .to_owned(),
        ),
        MergeRefusal::Conflicts { files: clashing } => conflict(format!(
            "Merging would conflict in: {}. Nothing changed. Ask the child's agent to merge the \
             root branch into its own branch and resolve these files (send it a follow-up with \
             {}), then merge again.",
            files(clashing),
            tool(origin, "send_follow_up")
        )),
        MergeRefusal::RootDirty { files: dirty } => conflict(format!(
            "The root worktree has uncommitted files that the merge would touch: {}. Commit \
             them on the root branch first, then merge again. Nothing changed.",
            files(dirty)
        )),
        MergeRefusal::NotLive => Envelope::new(
            Code::NotFound,
            format!(
                "That worktree is already merged or discarded. {} lists the live ones.",
                tool(origin, "list_worktrees")
            ),
        ),
    }
}

/// `name` as `origin` holds the tool, in backticks.
fn tool(origin: &Origin, name: &str) -> String {
    format!("`{}`", origin.spelling.tool(name))
}

#[cfg(test)]
mod tests;
