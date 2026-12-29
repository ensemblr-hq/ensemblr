//! Opens Workspaces from Linear's custom script (ADR 0229) or the Issues view.

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;

use ensemblr_core::integrations::{
    LinearAccountId, LinearIssueId, LinearOrganizationId, LinearProjectRef, LinearTeamId, TeamRef,
    links_name,
};
use ensemblr_core::{Lifecycle, ProjectId, Source, Tracker, WorkspaceId};
use ensemblr_protocol::{
    Failure, IntegrationsFailure, IntegrationsResponse, NewWorkspace, Response, SourceRequest,
    WorkOnIssue,
};

use super::accounts;
use crate::control::ops::workspace::trackers::{
    Backend, IssueLookupFailure, Trouble, lookup_issue,
};
use crate::integrations::links;
use crate::shared::Shared;
use crate::{control, workspaces};

/// Opens Linear's `identifier` on `shared`, using `work_dir` as a Project hint.
/// A request from the Issues view names its `account` and gets its result directly.
/// A script request also broadcasts its result and reports whether an app received it.
pub(super) async fn open(
    shared: &Arc<Shared>,
    identifier: String,
    work_dir: Option<&Path>,
    account: Option<LinearAccountId>,
) -> Result<Response, Failure> {
    let (workspace, created) = match resolve(shared, &identifier, work_dir, account).await {
        Ok(opened) => opened,
        Err(failure) => {
            if account.is_none() {
                control::work_on_issue(
                    shared,
                    WorkOnIssue::Refused {
                        identifier,
                        failure: failure.clone(),
                    },
                );
            }
            return Err(failure);
        }
    };
    let shown = account.is_none()
        && control::work_on_issue(
            shared,
            WorkOnIssue::Opened {
                workspace,
                seed: created,
            },
        );
    Ok(Response::Integrations(
        IntegrationsResponse::LinearIssueOpened {
            workspace,
            created,
            shown,
        },
    ))
}

/// A Linear issue found by its identifier.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Identified {
    /// The account it was found through.
    pub(crate) account: LinearAccountId,
    /// Its id.
    pub(crate) issue: LinearIssueId,
    /// Its team.
    pub(crate) team: TeamRef,
    /// Its Linear project, if it is in one.
    pub(crate) linear_project: Option<LinearProjectRef>,
}

/// Finds the issue `identifier` names in the named `account`, or across
/// `shared`'s connected accounts: the one place an identifier is resolved,
/// for the script, the Linear view and an automation run's `createWorkspace`
/// (ADR 0251).
///
/// # Errors
///
/// A [`Failure::Integrations`] saying why: no account connected, no account
/// has the issue, or more than one does.
pub(crate) async fn identify(
    shared: &Arc<Shared>,
    identifier: &str,
    account: Option<LinearAccountId>,
) -> Result<Identified, Failure> {
    if identifier.trim().is_empty() {
        return Err(Failure::InvalidRequest {
            field: "identifier".to_owned(),
        });
    }
    let backend = Backend(
        Arc::new(crate::integrations::tracker::TrackerRegistry),
        false,
        None,
    );
    let accounts = account.map_or_else(|| backend.accounts(shared), |id| vec![id.to_string()]);
    let (account, found) = lookup_issue(shared, &backend, accounts, identifier)
        .await
        .map_err(|why| lookup_failure(identifier, &why))?;
    let account: LinearAccountId = account.parse().map_err(|error| {
        tracing::error!(%error, "Linear lookup returned an invalid account id");
        Failure::Internal
    })?;
    Ok(Identified {
        account,
        issue: LinearIssueId::new(found.id),
        team: TeamRef {
            id: LinearTeamId::new(found.team_id),
            key: found.team_key,
        },
        linear_project: found.project,
    })
}

/// Looks up `identifier` in the named `account`, or across `shared`'s accounts.
/// Reuses its live
/// Workspace, or makes one in the Project selected by `work_dir` or the issue's
/// team. Returns the Workspace id and whether it was just created.
///
/// # Errors
/// Returns invalid identifiers, lookup refusals, or Workspace creation failures.
async fn resolve(
    shared: &Arc<Shared>,
    identifier: &str,
    work_dir: Option<&Path>,
    account: Option<LinearAccountId>,
) -> Result<(WorkspaceId, bool), Failure> {
    let found = identify(shared, identifier, account).await?;
    let (account, issue) = (found.account, found.issue.clone());
    let _opening = shared.integrations.linear.opening.lock().await;
    let row = accounts::get(shared, account).ok_or(Failure::Integrations(
        IntegrationsFailure::UnknownLinearAccount { account },
    ))?;
    if let Some(workspace) = existing(shared, &row.organization, &issue) {
        return Ok((workspace, false));
    }
    let project = select_project(shared, identifier, work_dir, &found)?;
    let response = Box::pin(workspaces::create(
        shared,
        NewWorkspace {
            id: None,
            project,
            source: SourceRequest::LinearIssue { account, issue },
            base: None,
            name: None,
            prompt: None,
        },
    ))
    .await?;
    let Response::Workspace { summary, .. } = response else {
        tracing::error!("creating a Workspace from Linear returned an unexpected response");
        return Err(Failure::Internal);
    };
    Ok((summary.id, true))
}

/// Turns the shared lookup's `why` for `identifier` into the script's typed failure.
fn lookup_failure(identifier: &str, why: &IssueLookupFailure) -> Failure {
    let problem = match why {
        IssueLookupFailure::Missing | IssueLookupFailure::Backend(Trouble::NotFound) => {
            IntegrationsFailure::LinearIssueNotFound {
                identifier: identifier.to_owned(),
            }
        }
        IssueLookupFailure::Ambiguous(_) => IntegrationsFailure::LinearIssueAmbiguous {
            identifier: identifier.to_owned(),
        },
        IssueLookupFailure::Backend(Trouble::NotConnected) => {
            IntegrationsFailure::LinearNotConnected
        }
        IssueLookupFailure::Backend(Trouble::PermissionDenied) => {
            IntegrationsFailure::LinearPermissionDenied
        }
        IssueLookupFailure::Backend(Trouble::RateLimited { retry_after_s }) => {
            IntegrationsFailure::LinearRateLimited {
                reset_at_ms: retry_after_s
                    .and_then(|seconds| i64::try_from(seconds).ok())
                    .map(|seconds| super::now_ms().saturating_add(seconds.saturating_mul(1_000))),
            }
        }
        IssueLookupFailure::Backend(Trouble::Network) => IntegrationsFailure::LinearUnreachable,
        IssueLookupFailure::Backend(
            Trouble::InvalidRequest | Trouble::DuplicateLinkedMoveFailed,
        ) => IntegrationsFailure::LinearInvalid {
            field: "identifier".to_owned(),
        },
    };
    Failure::Integrations(problem)
}

/// Returns the live Workspace in `shared` made from `issue` in `organization`,
/// else the one whose batch holds it, if any. One whose start was interrupted
/// holds nothing while it has no Session.
fn existing(
    shared: &Shared,
    organization: &LinearOrganizationId,
    issue: &LinearIssueId,
) -> Option<WorkspaceId> {
    let names = |tracker: &Tracker| {
        matches!(tracker, Tracker::Linear(linked)
            if &linked.organization == organization && &linked.issue == issue)
    };
    let records = shared.state.records();
    let live = || {
        records
            .workspaces
            .values()
            .map(|entry| &entry.workspace)
            .filter(|workspace| workspace.lifecycle == Lifecycle::Live)
            .filter(|workspace| !shared.state.released(workspace))
    };
    live()
        .find(|workspace| {
            matches!(&workspace.source, Source::Issue { tracker, .. } if names(tracker))
        })
        .or_else(|| {
            live().find(|workspace| workspace.issues.iter().any(|held| names(&held.tracker)))
        })
        .map(|workspace| workspace.id)
}

/// Selects a local Project for `identifier` on `shared`. Matches `work_dir`
/// against its checkouts or worktrees first, then tries Projects whose Issue
/// links name `found`'s team or Linear project. When none does, Projects
/// without a link are the candidates.
fn select_project(
    shared: &Shared,
    identifier: &str,
    work_dir: Option<&Path>,
    found: &Identified,
) -> Result<ProjectId, Failure> {
    let mut projects = work_dir
        .and_then(|path| path.canonicalize().ok())
        .filter(|path| path.is_dir())
        .map_or_else(Vec::new, |path| projects_at(shared, &path));
    if projects.is_empty() {
        projects = projects_for(shared, found);
    }
    match projects.as_slice() {
        [project] => Ok(*project),
        [] => Err(Failure::Integrations(
            IntegrationsFailure::NoProjectForIssue {
                identifier: identifier.to_owned(),
            },
        )),
        _ => Err(Failure::Integrations(
            IntegrationsFailure::SeveralProjectsForIssue {
                identifier: identifier.to_owned(),
                projects,
            },
        )),
    }
}

/// Returns the Projects on `shared` whose Issue links name `found`'s team or
/// Linear project, or those without a Linear link when none does. One whose
/// pick can't be read is in neither.
fn projects_for(shared: &Shared, found: &Identified) -> Vec<ProjectId> {
    let mut matching = Vec::new();
    let mut unmapped = Vec::new();
    for (project, links) in links::all(shared) {
        let Some(links) = links.linear else {
            continue;
        };
        if links.is_empty() {
            unmapped.push(project);
        } else if links_name(&links, &found.team, found.linear_project.as_ref()) {
            matching.push(project);
        }
    }
    if matching.is_empty() {
        unmapped
    } else {
        matching
    }
}

/// Returns the Projects of `shared`'s deepest checkout or live worktree
/// containing the canonical `directory`. Multiple roots of one Project count once.
fn projects_at(shared: &Shared, directory: &Path) -> Vec<ProjectId> {
    let (mut roots, children) = {
        let records = shared.state.records();
        let mut roots: Vec<_> = records
            .projects
            .values()
            .map(|entry| (entry.project.id, entry.place.path.clone()))
            .collect();
        let mut children = Vec::new();
        for entry in records.workspaces.values() {
            let workspace = &entry.workspace;
            if workspace.lifecycle == Lifecycle::Live
                && records.projects.contains_key(&workspace.project)
            {
                roots.push((workspace.project, entry.place.path.clone()));
                children.extend(
                    workspace
                        .live_children()
                        .map(|child| (workspace.project, workspace.id, child.id)),
                );
            }
        }
        (roots, children)
    };
    roots.extend(
        children
            .into_iter()
            .filter_map(|(project, workspace, child)| {
                workspaces::children::path(shared, workspace, child).map(|path| (project, path))
            }),
    );
    let matches: Vec<_> = roots
        .into_iter()
        .filter_map(|(project, root)| {
            let root = root.canonicalize().ok()?;
            directory
                .starts_with(&root)
                .then(|| (root.components().count(), project))
        })
        .collect();
    let deepest = matches.iter().map(|(depth, _)| *depth).max();
    matches
        .into_iter()
        .filter(|(depth, _)| Some(*depth) == deepest)
        .map(|(_, project)| project)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}
