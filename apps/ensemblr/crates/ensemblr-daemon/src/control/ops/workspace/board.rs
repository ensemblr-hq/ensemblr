//! The board and pull requests (rows 23–28): a Workspace's column, the
//! Projects and Workspaces, a new Workspace for the Concierge (phase 4's
//! create), and merging the Workspace's pull request (phase 10's merge,
//! as an agent: it never archives, and a failed merge is a result).

use std::sync::Arc;

use ensemblr_control::args::workspace::{
    Args, CreateWorkspace, GetWorkspaceStatus, MergeMethod, MergePullRequest, SetWorkspaceStatus,
    Status,
};
use ensemblr_control::envelope::Code;
use ensemblr_control::fit::MAX_AGENT_PAYLOAD_CHARS;
use ensemblr_control::{Envelope, Origin, Reply};
use ensemblr_core::review::merge::{MergeOrigin, MergeOutcome};
use ensemblr_core::{BoardColumn, Lifecycle, ProjectId, WorkspaceId};
use ensemblr_protocol::{
    Failure, FocusTarget, NewWorkspace, Response, ReviewFailure, SourceRequest,
};
use serde_json::{Value, json};

use super::failed;
use crate::control::dispatch::linked::reaches;
use crate::control::dispatch::scope::target;
use crate::control::feed;
use crate::shared::Shared;

/// Routes the board's ops; `None` for any other.
pub(super) async fn route(shared: &Arc<Shared>, origin: &Origin, args: &Args) -> Option<Reply> {
    Some(match args {
        Args::CreateWorkspace(args) => create_workspace(shared, origin, args).await,
        Args::SetWorkspaceStatus(args) => set_status(shared, origin, args),
        Args::MergePullRequest(args) => merge(shared, origin, args).await,
        Args::GetWorkspaceStatus(args) => status(shared, origin, args),
        Args::ListProjects(_) => Ok(projects(shared, origin)),
        Args::ListWorkspaces(_) => Ok(workspaces(shared, origin)),
        Args::ListWorktrees(_) | Args::MergeWorktree(_) | Args::DiscardWorktree(_) => {
            Err(not_built_yet())
        }
        _ => return None,
    })
}

/// What the three Child worktree ops answer until phase 21 builds them.
fn not_built_yet() -> Envelope {
    Envelope::new(
        Code::NotFound,
        "Child worktrees aren't built into this Ensemblr yet.",
    )
}

/// A column as the tools write it.
const fn status_name(column: BoardColumn) -> &'static str {
    match column {
        BoardColumn::Backlog => "backlog",
        BoardColumn::InProgress => "in-progress",
        BoardColumn::InReview => "in-review",
        BoardColumn::Done => "done",
        BoardColumn::Canceled => "canceled",
    }
}

const fn column(status: Status) -> BoardColumn {
    match status {
        Status::Backlog => BoardColumn::Backlog,
        Status::InProgress => BoardColumn::InProgress,
        Status::InReview => BoardColumn::InReview,
        Status::Done => BoardColumn::Done,
        Status::Canceled => BoardColumn::Canceled,
    }
}

/// `create_workspace` (the Concierge's): a new Workspace in a Project, cut
/// from its base, and brought forward.
pub(super) async fn create_workspace(
    shared: &Arc<Shared>,
    origin: &Origin,
    args: &CreateWorkspace,
) -> Reply {
    let Ok(project) = args.project_id.parse::<ProjectId>() else {
        return Err(no_project(origin, &args.project_id));
    };
    if !shared.state.records().projects.contains_key(&project) {
        return Err(no_project(origin, &args.project_id));
    }
    // Boxed: creating a Workspace is a future past clippy's 16 KiB.
    let created = Box::pin(crate::workspaces::create(
        shared,
        NewWorkspace {
            id: None,
            project,
            source: SourceRequest::DefaultBranch,
            base: args.base_branch.clone(),
            name: Some(args.name.trim().to_owned()),
            prompt: None,
        },
    ))
    .await;
    match created {
        Ok(Response::Workspace { summary, .. }) => {
            feed::focus(shared, summary.id, FocusTarget::Workspace);
            Ok(json!({
                "workspaceId": summary.id.to_string(),
                "name": summary.name.to_string(),
                "branch": summary.branch.as_str(),
            }))
        }
        Ok(_) => Err(failed("Creating the workspace", &Failure::Internal)),
        Err(Failure::InvalidName { .. } | Failure::InvalidBranchName { .. }) => Err(Envelope::new(
            Code::InvalidArgs,
            "That name can't be a workspace's or a branch's. Name it after the change, in \
                 letters, digits and dashes.",
        )),
        Err(Failure::BranchNotFound { .. } | Failure::BaseBranchMissing) => Err(Envelope::new(
            Code::NotFound,
            "The base branch isn't there. Leave `baseBranch` out to start from the Project's.",
        )),
        Err(failure) => Err(failed("Creating the workspace", &failure)),
    }
}

fn no_project(origin: &Origin, named: &str) -> Envelope {
    Envelope::new(
        Code::NotFound,
        format!(
            "No Project has the id `{named}`. List them with `{}`.",
            origin.spelling.tool("list_projects")
        ),
    )
}

/// `set_workspace_status`: moves the Workspace's card to a column's end.
pub(super) fn set_status(
    shared: &Arc<Shared>,
    origin: &Origin,
    args: &SetWorkspaceStatus,
) -> Reply {
    let workspace = target(shared, origin, args.workspace_id.as_deref())?;
    crate::workspaces::set_column(shared, workspace, column(args.status), None)
        .map_err(|failure| failed("Moving the workspace's card", &failure))?;
    Ok(json!({
        "workspaceId": workspace.to_string(),
        "status": status_name(column(args.status)),
    }))
}

/// `get_workspace_status`: the Workspace's column.
pub(super) fn status(shared: &Arc<Shared>, origin: &Origin, args: &GetWorkspaceStatus) -> Reply {
    let workspace = target(shared, origin, args.workspace_id.as_deref())?;
    let column = shared
        .state
        .records()
        .workspaces
        .get(&workspace)
        .map(|entry| entry.workspace.column)
        .unwrap_or_default();
    Ok(json!({
        "workspaceId": workspace.to_string(),
        "status": status_name(column),
    }))
}

/// `list_projects` (the Concierge's): every Project its Task links and
/// their open Workspaces.
pub(super) fn projects(shared: &Shared, origin: &Origin) -> Value {
    let records = shared.state.records();
    let projects: Vec<Value> = records
        .projects
        .values()
        .filter(|entry| reaches(origin, entry.project.id))
        .map(|entry| {
            let count = records
                .workspaces
                .values()
                .filter(|workspace| {
                    workspace.workspace.project == entry.project.id
                        && workspace.workspace.lifecycle == Lifecycle::Live
                })
                .count();
            json!({
                "projectId": entry.project.id.to_string(),
                "name": entry.project.name.as_str(),
                "workspaceCount": count,
            })
        })
        .collect();
    json!({ "projects": fit_list(projects).0 })
}

/// `list_workspaces`: every open Workspace the caller reaches.
pub(super) fn workspaces(shared: &Shared, origin: &Origin) -> Value {
    let records = shared.state.records();
    let mut workspaces: Vec<(WorkspaceId, Value)> = records
        .workspaces
        .values()
        .filter(|entry| entry.workspace.lifecycle == Lifecycle::Live)
        .filter(|entry| reaches(origin, entry.workspace.project))
        .map(|entry| {
            let workspace = &entry.workspace;
            (
                workspace.id,
                json!({
                    "workspaceId": workspace.id.to_string(),
                    "projectId": workspace.project.to_string(),
                    "name": workspace.name.to_string(),
                    "branch": workspace.branch.as_str(),
                    "status": status_name(workspace.column),
                }),
            )
        })
        .collect();
    drop(records);
    workspaces.sort_by_key(|(id, _)| *id);
    let (workspaces, omitted) = fit_list(workspaces.into_iter().map(|(_, row)| row).collect());
    json!({ "workspaces": workspaces, "omittedWorkspaces": omitted })
}

/// `rows` cut to fit an agent's payload, whole rows only: those kept, and
/// how many were left out.
pub(super) fn fit_list(rows: Vec<Value>) -> (Vec<Value>, usize) {
    let mut used = 0;
    let total = rows.len();
    let kept: Vec<Value> = rows
        .into_iter()
        .take_while(|row| {
            used += row.to_string().len() + 1;
            used <= MAX_AGENT_PAYLOAD_CHARS
        })
        .collect();
    let omitted = total - kept.len();
    (kept, omitted)
}

/// `merge_pull_request`: merges the Workspace's pull request as an agent.
pub(super) async fn merge(shared: &Arc<Shared>, origin: &Origin, args: &MergePullRequest) -> Reply {
    let workspace = target(shared, origin, args.workspace_id.as_deref())?;
    let method = match args.method.unwrap_or(MergeMethod::Squash) {
        MergeMethod::Squash => ensemblr_core::review::merge::MergeMethod::Squash,
        MergeMethod::Merge => ensemblr_core::review::merge::MergeMethod::Merge,
        MergeMethod::Rebase => ensemblr_core::review::merge::MergeMethod::Rebase,
    };
    let no_pull_request = || {
        Envelope::new(
            Code::NotFound,
            "The workspace has no pull request to merge. Open one first, or leave the merge to \
             the user.",
        )
    };
    let preview = match crate::review::merge::preview(shared, workspace).await {
        Ok(preview) => preview,
        Err(Failure::Review(ReviewFailure::NoPullRequest)) => return Err(no_pull_request()),
        Err(failure) => return Ok(merge_failed(&failure)),
    };
    let outcome = crate::review::merge::merge(
        shared,
        workspace,
        method,
        false,
        preview.head,
        MergeOrigin::Agent,
    )
    .await;
    match outcome {
        Ok(MergeOutcome::Merged {
            number,
            issue,
            base,
            ..
        }) => Ok(json!({
            "outcome": "merged",
            "prNumber": number,
            "closeOut": issue,
            "base": base,
        })),
        Ok(MergeOutcome::Queued { number }) => Ok(json!({
            "outcome": "queued",
            "prNumber": number,
        })),
        Err(Failure::Review(ReviewFailure::NoPullRequest)) => Err(no_pull_request()),
        Err(failure) => Ok(merge_failed(&failure)),
    }
}

/// A merge that didn't happen, as the result the agent reads.
fn merge_failed(failure: &Failure) -> Value {
    json!({
        "outcome": "failed",
        "failure": failure,
        "message": format!(
            "The merge didn't happen: {failure}. Nothing was archived. Fix what stands in the \
             way, or leave the merge to the user and say why."
        ),
    })
}
