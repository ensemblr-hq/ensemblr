//! The board and pull requests (rows 23–28): a Workspace's column, the
//! Projects and Workspaces, a new Workspace for the Concierge (phase 4's
//! create), and merging the Workspace's pull request (phase 10's merge,
//! as an agent: it never archives, and a failed merge is a result).

use std::sync::Arc;

use ensemblr_control::args::workspace::{
    Args, CreateWorkspace, GetWorkspaceStatus, MergeMethod, MergePullRequest, SetWorkspaceStatus,
    Status, WorkspaceSource,
};
use ensemblr_control::envelope::Code;
use ensemblr_control::fit::MAX_AGENT_PAYLOAD_CHARS;
use ensemblr_control::{Envelope, Origin, OriginKind, Reply};
use ensemblr_core::branch::Holder;
use ensemblr_core::review::merge::{MergeOrigin, MergeOutcome};
use ensemblr_core::{BoardColumn, Lifecycle, ProjectId, WorkspaceId};
use ensemblr_protocol::{
    Failure, FocusTarget, IntegrationsFailure, NewWorkspace, Response, ReviewFailure, SourceRequest,
};
use serde_json::{Value, json};

use super::failed;
use crate::control::dispatch::scope::target;
use crate::control::feed;
use crate::integrations::linear::work_on_issue;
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
        _ => return None,
    })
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

/// Creates a Workspace in `shared` from the Concierge's or an automation
/// run's `origin` and its `args`, and focuses it for the Concierge. Returns
/// the Workspace id, name and branch, or a tool error. The creation future
/// is boxed because it exceeds Clippy's 16 KiB limit.
pub(super) async fn create_workspace(
    shared: &Arc<Shared>,
    origin: &Origin,
    args: &CreateWorkspace,
) -> Reply {
    if args.source.is_some() && origin.automation().is_none() {
        return Err(Envelope::new(
            Code::InvalidArgs,
            "`source` is an automation run's to pass. Leave it out; use `baseBranch` to start \
             from another branch.",
        ));
    }
    let project = project_of(origin, args.project_id.as_deref())?;
    if !shared.state.records().projects.contains_key(&project) {
        return Err(no_project(origin, &project.to_string()));
    }
    let (source, base) = source_of(shared, args).await?;
    let created = Box::pin(crate::workspaces::create(
        shared,
        NewWorkspace {
            id: None,
            project,
            source,
            base,
            name: Some(args.name.trim().to_owned()),
            prompt: None,
        },
    ))
    .await;
    match created {
        Ok(Response::Workspace { summary, .. }) => {
            if origin.automation().is_none() {
                feed::focus(shared, summary.id, FocusTarget::Workspace);
            }
            Ok(json!({
                "workspaceId": summary.id.to_string(),
                "name": summary.name.to_string(),
                "branch": summary.branch.as_str(),
            }))
        }
        Ok(_) => Err(failed("Creating the workspace", &Failure::Internal)),
        Err(failure) => Err(create_failed(shared, &failure)),
    }
}

/// What a `create_workspace` that didn't happen tells the caller, which may
/// post the text on a public tracker: no path in it.
///
/// # Arguments
///
/// * `shared` - the daemon's state, for the holding Workspace's name.
/// * `failure` - why the Workspace wasn't made.
///
/// # Returns
///
/// The tool error, with what to do about it.
fn create_failed(shared: &Shared, failure: &Failure) -> Envelope {
    match failure {
        Failure::InvalidName { .. } | Failure::InvalidBranchName { .. } => Envelope::new(
            Code::InvalidArgs,
            "Use plain words for the Workspace name, such as `Fix login redirect`. \
             The branch is derived from the name.",
        ),
        Failure::BranchNotFound { branch } => Envelope::new(
            Code::NotFound,
            format!(
                "Couldn't find the branch `{branch}`, here or on the remote. Check that it exists and that this machine can reach the remote."
            ),
        ),
        Failure::BaseBranchMissing => Envelope::new(
            Code::NotFound,
            "The base branch isn't there. Leave `baseBranch` out to start from the Project's.",
        ),
        Failure::PullRequestNotFound { .. }
        | Failure::IssueNotFound { .. }
        | Failure::Integrations(_) => Envelope::new(Code::NotFound, failure.to_string()),
        Failure::BranchCheckedOut { branch, holder } => Envelope::new(
            Code::Conflict,
            format!("{branch} is checked out {}", held_by(shared, holder)),
        ),
        Failure::ForkAsks {
            number, repository, ..
        } => Envelope::new(
            Code::Conflict,
            format!(
                "Pull or merge request #{number} comes from {}, which isn't the user's \
                 repository or its parent. Only the user can agree to run its code. Ask them to \
                 make the Workspace from Create Workspace from… in the app. Don't fetch the \
                 branch yourself.",
                repository.as_deref().unwrap_or("a deleted or private fork")
            ),
        ),
        Failure::GhUnavailable | Failure::GhFailed { .. } => forge_failed(failure, "gh"),
        Failure::GlabUnavailable | Failure::GlabFailed { .. } => forge_failed(failure, "glab"),
        failure => failed("Creating the workspace", failure),
    }
}

/// What a failed forge CLI tells the caller. The full failure goes to the log
/// only.
///
/// # Arguments
///
/// * `failure` - why the Workspace wasn't made.
/// * `cli` - the forge's CLI, `gh` or `glab`.
///
/// # Returns
///
/// The tool error, naming the CLI and what to check.
fn forge_failed(failure: &Failure, cli: &str) -> Envelope {
    tracing::warn!(%failure, "Creating the workspace");
    Envelope::new(
        Code::Internal,
        format!(
            "Creating the workspace failed: `{cli}` failed on this machine. Check that it is \
             installed, signed in and can reach this repository."
        ),
    )
}

/// The rest of the sentence saying who has a branch checked out, and what to
/// do about it.
///
/// # Arguments
///
/// * `shared` - the daemon's state, for the holding Workspace's name.
/// * `holder` - who has the branch.
///
/// # Returns
///
/// The text, which never says where another worktree is.
fn held_by(shared: &Shared, holder: &Holder) -> String {
    match holder {
        Holder::Workspace { workspace } => {
            let name = shared
                .state
                .records()
                .workspaces
                .get(workspace)
                .map_or_else(String::new, |entry| format!(" `{}`", entry.workspace.name));
            format!("in the Workspace{name} ({workspace}). Use that Workspace, or archive it.")
        }
        Holder::ProjectRoot => {
            "in the Project's own folder. Switch that folder to another branch.".to_owned()
        }
        Holder::Elsewhere { .. } => "in another worktree of this repository. Switch that \
             worktree to another branch."
            .to_owned(),
    }
}

/// The Project a `create_workspace` from `origin` acts in: the one `named`,
/// or an automation run's own. Returns the refusal when it names none or no
/// Project id.
pub(crate) fn project_of(origin: &Origin, named: Option<&str>) -> Result<ProjectId, Envelope> {
    match (named, &origin.kind) {
        (Some(text), _) => text
            .trim()
            .parse::<ProjectId>()
            .map_err(|_| no_project(origin, text)),
        (None, OriginKind::Automation { project, .. }) => Ok(*project),
        (None, _) => Err(Envelope::new(
            Code::InvalidArgs,
            format!(
                "Name the `projectId`, from `{}`.",
                origin.spelling.tool("list_projects")
            ),
        )),
    }
}

/// Where the new Workspace's branch comes from, as the protocol says it,
/// and the base branch to cut it from: `args`' `source`, or its
/// `baseBranch` alone. A Linear identifier is resolved across the connected
/// accounts, and none or more than one refuses.
async fn source_of(
    shared: &Arc<Shared>,
    args: &CreateWorkspace,
) -> Result<(SourceRequest, Option<String>), Envelope> {
    let Some(source) = &args.source else {
        return Ok((SourceRequest::DefaultBranch, args.base_branch.clone()));
    };
    Ok(match source {
        WorkspaceSource::Base { base } => (SourceRequest::DefaultBranch, base.clone()),
        WorkspaceSource::Branch { branch } => (
            SourceRequest::Branch {
                name: branch.trim().to_owned(),
                duplicate: false,
            },
            None,
        ),
        WorkspaceSource::PullRequest { number } => (
            SourceRequest::PullRequest {
                number: *number,
                accepted: None,
            },
            None,
        ),
        WorkspaceSource::ForgeIssue { number } => (
            SourceRequest::Issue {
                repo: None,
                number: *number,
                assigned_ok: false,
                id: None,
            },
            None,
        ),
        WorkspaceSource::LinearIssue { identifier } => {
            let found = work_on_issue::identify(shared, identifier.trim(), None)
                .await
                .map_err(|failure| linear_failed(identifier, &failure))?;
            (
                SourceRequest::LinearIssue {
                    account: found.account,
                    issue: found.issue,
                },
                None,
            )
        }
    })
}

/// What a failed Linear lookup of `identifier` tells the caller.
fn linear_failed(identifier: &str, failure: &Failure) -> Envelope {
    match failure {
        Failure::Integrations(IntegrationsFailure::LinearIssueAmbiguous { .. }) => Envelope::new(
            Code::InvalidArgs,
            format!(
                "{identifier} is in more than one connected Linear account, so Ensemblr can't \
                 tell which to use. Name the branch or pull request with `source` instead."
            ),
        ),
        Failure::Integrations(
            IntegrationsFailure::LinearIssueNotFound { .. }
            | IntegrationsFailure::LinearNotConnected,
        ) => Envelope::new(Code::NotFound, failure.to_string()),
        failure => failed("Looking up the Linear issue", failure),
    }
}

/// The refusal of `named`, a Project id nothing records, spelled for
/// `origin`'s tools.
pub(crate) fn no_project(origin: &Origin, named: &str) -> Envelope {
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
        .filter(|entry| origin.reaches(entry.project.id))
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
        .filter(|entry| origin.reaches(entry.workspace.project))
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
    let method = match args.method.unwrap_or(if preview.preserve_commits {
        MergeMethod::Merge
    } else {
        MergeMethod::Squash
    }) {
        MergeMethod::Squash => ensemblr_core::review::merge::MergeMethod::Squash,
        MergeMethod::Merge => ensemblr_core::review::merge::MergeMethod::Merge,
        MergeMethod::Rebase => ensemblr_core::review::merge::MergeMethod::Rebase,
    };
    if preview.preserve_commits
        && (method != ensemblr_core::review::merge::MergeMethod::Merge
            || !preview.methods.contains(&method))
    {
        return Ok(
            json!({ "outcome": "failed", "message": "These commits must keep their IDs. Use merge or leave the decision to the user in the app. If the repository forbids merge, the user must decide in the app." }),
        );
    }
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
        Ok(outcome) => Ok(merged_answer(method, outcome)),
        Err(Failure::Review(ReviewFailure::NoPullRequest)) => Err(no_pull_request()),
        Err(failure) => Ok(merge_failed(&failure)),
    }
}

/// What the agent reads of a merge by `method` that came out as `outcome`: of
/// an issue left open for want of an account, `unconnected` names the tracker,
/// and `furtherIssues` says what became of each issue the description's
/// closing lines name, `furtherUnnamed` counting those past the named ones.
fn merged_answer(
    method: ensemblr_core::review::merge::MergeMethod,
    outcome: MergeOutcome,
) -> Value {
    match outcome {
        MergeOutcome::Merged {
            number,
            issue,
            unconnected,
            further,
            base,
            ..
        } => json!({
            "outcome": "merged",
            "method": method,
            "prNumber": number,
            "closeOut": issue,
            "unconnected": unconnected,
            "furtherIssues": further.issues,
            "furtherUnnamed": further.unnamed,
            "base": base,
        }),
        MergeOutcome::Queued { number } => json!({
            "outcome": "queued",
            "method": method,
            "prNumber": number,
        }),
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

#[cfg(test)]
mod tests {
    use ensemblr_core::review::closing::{ClosingFate, ClosingIssue, ClosingIssues};
    use std::path::PathBuf;

    use ensemblr_control::envelope::Code;
    use ensemblr_core::BranchName;
    use ensemblr_core::branch::Holder;
    use ensemblr_core::review::CommitId;
    use ensemblr_protocol::{Failure, GhCommand};

    use super::{create_failed, merged_answer};
    use crate::control::ops::workspace::tests::fixture::Fixture;
    use ensemblr_core::review::merge::{
        IssueCloseOut, LocalBaseSync, MergeMethod, MergeOutcome, UnconnectedTracker,
    };

    #[test]
    fn an_agents_merge_names_every_further_issue_with_its_fate() {
        let outcome = MergeOutcome::Merged {
            number: 7,
            issue: IssueCloseOut::Closed,
            unconnected: None,
            further: ClosingIssues {
                issues: vec![ClosingIssue {
                    name: "ENG-2".to_owned(),
                    url: Some("https://linear.app/acme/issue/ENG-2".to_owned()),
                    fate: ClosingFate::OutOfScope,
                    reason: None,
                }],
                unnamed: 3,
            },
            base: LocalBaseSync::UpToDate,
            archived: false,
        };

        let answer = merged_answer(MergeMethod::Squash, outcome);

        assert_eq!(
            answer["furtherIssues"],
            serde_json::json!([{
                "name": "ENG-2",
                "url": "https://linear.app/acme/issue/ENG-2",
                "fate": "out_of_scope",
            }])
        );
        assert_eq!(answer["furtherUnnamed"], 3);
    }

    #[test]
    fn an_agents_merge_tells_an_unconnected_tracker_from_a_close_that_failed() {
        let answer = |unconnected| {
            let outcome = MergeOutcome::Merged {
                number: 7,
                issue: IssueCloseOut::Failed,
                unconnected,
                further: ClosingIssues::default(),
                base: LocalBaseSync::UpToDate,
                archived: false,
            };
            merged_answer(MergeMethod::Squash, outcome)
        };

        let unconnected = answer(Some(UnconnectedTracker::Linear));
        let failed = answer(None);

        assert_eq!(unconnected["closeOut"], "failed");
        assert_eq!(unconnected["unconnected"], "linear");
        assert_eq!(failed["closeOut"], "failed");
        assert!(failed["unconnected"].is_null());
    }

    #[tokio::test]
    async fn a_fork_a_foreign_worktree_and_a_forge_failure_say_what_to_do() {
        let fixture = Fixture::new().await;
        let told = |failure: Failure| create_failed(&fixture.shared, &failure);

        let fork = told(Failure::ForkAsks {
            number: 7,
            repository: Some("bob/kaneo".to_owned()),
            author: "bob".to_owned(),
            commit: CommitId::from_bytes([1; 20]),
        });
        let elsewhere = told(Failure::BranchCheckedOut {
            branch: BranchName::new("feature").unwrap(),
            holder: Holder::Elsewhere {
                path: PathBuf::from("/private/worktree"),
            },
        });
        let forge = told(Failure::GhFailed {
            command: GhCommand::PrView,
            status: Some(1),
        });

        assert_eq!(fork.code, Code::Conflict);
        assert!(
            fork.error.contains("#7 comes from bob/kaneo") && fork.error.contains("Ask them"),
            "{}",
            fork.error
        );
        assert_eq!(elsewhere.code, Code::Conflict);
        assert!(!elsewhere.error.contains("/private"), "{}", elsewhere.error);
        assert!(
            elsewhere.error.contains("another worktree") && !elsewhere.error.contains("remove"),
            "{}",
            elsewhere.error
        );
        assert_eq!(forge.code, Code::Internal);
        assert!(forge.error.contains("`gh` failed"), "{}", forge.error);
        assert!(!forge.error.contains("PrView"), "{}", forge.error);

        let missing = told(Failure::BranchNotFound {
            branch: BranchName::new("gone").unwrap(),
        });
        assert_eq!(missing.code, Code::NotFound);
        assert!(!missing.error.contains("baseBranch"), "{}", missing.error);
    }
}
