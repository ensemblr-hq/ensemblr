//! Applying a freshly rescanned plan by recording in-place ownership only.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use ensemblr_core::control::Lineage;
use ensemblr_core::cutover::{CutoverPlan, CutoverSession, CutoverVerdict};
use ensemblr_core::events::WorkspaceEvent;
use ensemblr_core::modes::SessionModes;
use ensemblr_core::{HarnessSessionId, ProjectId, SessionId, WorkspaceId};
use ensemblr_protocol::{CutoverApplyProblem, CutoverFailure, CutoverResponse, Failure, Response};

use crate::shared::Shared;
use crate::{projects, sessions, workspaces};

use super::scan;

pub(super) async fn plan(
    shared: &Arc<Shared>,
    plan: CutoverPlan,
) -> Result<CutoverResponse, Failure> {
    let mut project_ids = existing_projects(shared);
    let mut workspace_ids = existing_workspaces(shared);
    let mut common_ids = BTreeMap::new();
    let mut adopted_projects = 0_u32;
    let mut adopted_workspaces = 0_u32;
    let mut adopted_sessions = 0_u32;

    for project in &plan.facts.projects {
        let path = PathBuf::from(project.source.as_str());
        if project.verdict == CutoverVerdict::Adopt {
            revalidate(
                shared,
                project,
                CutoverApplyProblem::Project,
                "Project",
                scan::project_still_matches,
            )
            .await?;
            let response = projects::add(shared, path.clone())
                .await
                .map_err(|error| apply_error(CutoverApplyProblem::Project, &error))?;
            let Response::Project { project: added } = response else {
                tracing::error!(path = %path.display(), "adopting a Project returned the wrong answer");
                return Err(apply_failure(CutoverApplyProblem::Project));
            };
            project_ids.insert(canonical(&path), added.id);
            adopted_projects = adopted_projects.saturating_add(1);
        }
        let id = project_ids.get(&canonical(&path)).copied().ok_or_else(|| {
            tracing::error!(path = %path.display(), "the adopted Project has no record");
            apply_failure(CutoverApplyProblem::Project)
        })?;
        common_ids.insert(canonical(Path::new(project.common_dir.as_str())), id);
    }

    for workspace in &plan.facts.workspaces {
        if workspace.verdict != CutoverVerdict::Adopt {
            continue;
        }
        let common = canonical(Path::new(workspace.common_dir.as_str()));
        let project = common_ids.get(&common).copied().ok_or_else(|| {
            tracing::error!(path = %common.display(), "the Workspace's Project was not adopted");
            apply_failure(CutoverApplyProblem::Workspace)
        })?;
        let source = PathBuf::from(workspace.source.as_str());
        revalidate(
            shared,
            workspace,
            CutoverApplyProblem::Workspace,
            "Workspace",
            scan::workspace_still_matches,
        )
        .await?;
        let id = workspaces::adopt(shared, project, &source, &workspace.name, &workspace.branch)
            .map_err(|error| apply_error(CutoverApplyProblem::Workspace, &error))?;
        workspace_ids.insert(canonical(&source), id);
        adopted_workspaces = adopted_workspaces.saturating_add(1);
    }

    for session in &plan.facts.sessions {
        if session.verdict != CutoverVerdict::Adopt {
            continue;
        }
        let workspace = session_workspace(&plan, &workspace_ids, session)?;
        let harness_session = session
            .harness_session
            .parse::<ensemblr_base::SessionId>()
            .map(HarnessSessionId::of)
            .map_err(|error| apply_error(CutoverApplyProblem::HarnessSession, &error))?;
        let event = WorkspaceEvent::SessionOpened {
            session: SessionId::from_uuid(uuid::Uuid::now_v7()),
            harness: session.harness,
            model: None,
            thinking: None,
            harness_session: Some(harness_session),
            branch_of: None,
            modes: SessionModes::OFF,
            lineage: Lineage::ROOT,
            worktree: None,
        };
        workspaces::record(shared, workspace, &event, |_| Ok(()))
            .map_err(|error| apply_error(CutoverApplyProblem::HarnessSession, &error))?;
        sessions::imported(shared, workspace);
        adopted_sessions = adopted_sessions.saturating_add(1);
    }

    Ok(CutoverResponse::Applied {
        plan,
        adopted_projects,
        adopted_workspaces,
        adopted_sessions,
    })
}

fn session_workspace(
    plan: &CutoverPlan,
    workspace_ids: &BTreeMap<PathBuf, WorkspaceId>,
    session: &CutoverSession,
) -> Result<WorkspaceId, Failure> {
    plan.facts
        .workspaces
        .iter()
        .find(|workspace| {
            workspace.project == session.project && workspace.name == session.workspace
        })
        .and_then(|workspace| workspace_ids.get(&canonical(Path::new(workspace.source.as_str()))))
        .copied()
        .ok_or_else(|| {
            tracing::error!(
                project = session.project,
                workspace = session.workspace,
                "the Harness Session's Workspace was not adopted"
            );
            apply_failure(CutoverApplyProblem::HarnessSession)
        })
}

async fn revalidate<T>(
    shared: &Arc<Shared>,
    item: &T,
    detail: CutoverApplyProblem,
    kind: &'static str,
    check: fn(&crate::Config, &T) -> Result<bool, Failure>,
) -> Result<(), Failure>
where
    T: Clone + CutoverSource + Send + 'static,
{
    let source = source(item).to_owned();
    let shared = Arc::clone(shared);
    let item = item.clone();
    let matches = tokio::task::spawn_blocking(move || check(&shared.config, &item))
        .await
        .map_err(|error| apply_error(detail.clone(), &error))?
        .map_err(|error| apply_error(detail.clone(), &error))?;
    if matches {
        Ok(())
    } else {
        tracing::error!(
            path = source,
            kind,
            "the cutover source changed before adoption"
        );
        Err(apply_failure(detail))
    }
}

trait CutoverSource {
    fn source(&self) -> &str;
}

impl CutoverSource for ensemblr_core::cutover::CutoverProject {
    fn source(&self) -> &str {
        self.source.as_str()
    }
}

impl CutoverSource for ensemblr_core::cutover::CutoverWorkspace {
    fn source(&self) -> &str {
        self.source.as_str()
    }
}

fn source(item: &impl CutoverSource) -> &str {
    item.source()
}

fn existing_projects(shared: &Shared) -> BTreeMap<PathBuf, ProjectId> {
    shared
        .state
        .records()
        .projects
        .iter()
        .map(|(id, entry)| (canonical(&entry.place.path), *id))
        .collect()
}

fn existing_workspaces(shared: &Shared) -> BTreeMap<PathBuf, WorkspaceId> {
    shared
        .state
        .records()
        .workspaces
        .iter()
        .map(|(id, entry)| (canonical(&entry.place.path), *id))
        .collect()
}

fn canonical(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_owned())
}

fn apply_failure(detail: CutoverApplyProblem) -> Failure {
    Failure::Cutover(CutoverFailure::Apply { detail })
}

fn apply_error(detail: CutoverApplyProblem, error: &dyn std::fmt::Display) -> Failure {
    tracing::error!(%error, ?detail, "the cutover apply failed");
    apply_failure(detail)
}
