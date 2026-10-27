//! A Workspace's Secrets link: the committed `[infisical]` in its
//! worktree's settings, else its `.infisical.json`, Detected, unless this
//! Machine dismissed the project it names. Which Machine Identity resolves
//! it: the user's choice on this Machine while that account is here, else
//! the one account whose instance is the link's (`site_url`, Infisical's US
//! cloud when unset), else none or an ambiguity for the user to settle,
//! since guessing would spend one organization's credentials on another's
//! project. The `site_url` is only compared, never sent a request.

use std::path::PathBuf;

use ensemblr_core::integrations::InfisicalAccountId;
use ensemblr_core::settings::Infisical as Link;
use ensemblr_core::{Lifecycle, ProjectId, WorkspaceId};
use ensemblr_infisical::{US_CLOUD, normalize, read_cli_config};
use ensemblr_protocol::{
    AccountMatch, Failure, InfisicalLinkStatus, IntegrationsFailure, IntegrationsResponse,
    LinkOrigin, Response,
};
use rusqlite::{OptionalExtension as _, params};

use super::account;
use crate::shared::Shared;

/// A Workspace's link, its Project and where it comes from.
#[derive(Debug, Clone)]
pub(super) struct Found {
    pub(super) project: ProjectId,
    pub(super) link: Link,
    pub(super) origin: LinkOrigin,
}

/// The environment a `.infisical.json` without one means, as the CLI has
/// it.
const DEFAULT_ENVIRONMENT: &str = "dev";

/// `workspace`'s link, if it has one.
pub(super) fn find(shared: &Shared, workspace: WorkspaceId) -> Option<Found> {
    let (project, committed, worktree) = {
        let records = shared.state.records();
        let entry = records.workspaces.get(&workspace)?;
        (
            entry.workspace.project,
            entry.settings.settings.infisical.clone(),
            entry.place.path.clone(),
        )
    };
    if let Some(link) = committed {
        return Some(Found {
            project,
            link,
            origin: LinkOrigin::Committed,
        });
    }
    let detected = read_cli_config(&worktree)?;
    if dismissed(shared, project).as_deref() == Some(detected.project_id.as_str()) {
        return None;
    }
    Some(Found {
        project,
        link: Link {
            project_id: detected.project_id,
            environment: detected
                .environment
                .unwrap_or_else(|| DEFAULT_ENVIRONMENT.to_owned()),
            path: None,
            recursive: None,
            site_url: detected.domain,
            project_name: None,
        },
        origin: LinkOrigin::Detected,
    })
}

/// The project id of the `.infisical.json` dismissed for `project` here.
fn dismissed(shared: &Shared, project: ProjectId) -> Option<String> {
    shared
        .state
        .store()
        .read(|sql| {
            Ok(sql
                .query_row(
                    "SELECT project_id FROM infisical_dismissed WHERE project = ?1",
                    [project.to_string()],
                    |row| row.get::<_, String>(0),
                )
                .optional()?)
        })
        .ok()
        .flatten()
}

/// The Machine Identity this Machine chose for `project`, if it is still
/// here.
fn chosen(shared: &Shared, project: ProjectId) -> Option<InfisicalAccountId> {
    let account = shared
        .state
        .store()
        .read(|sql| {
            Ok(sql
                .query_row(
                    "SELECT account FROM infisical_choices WHERE project = ?1",
                    [project.to_string()],
                    |row| row.get::<_, String>(0),
                )
                .optional()?)
        })
        .ok()
        .flatten()?
        .parse()
        .ok()?;
    account::exists(shared, account).then_some(account)
}

/// Which Machine Identity resolves `link` of `project`.
pub(super) fn account_for(shared: &Shared, project: ProjectId, link: &Link) -> AccountMatch {
    if let Some(account) = chosen(shared, project) {
        return AccountMatch::Chosen { account };
    }
    let Ok(site) = normalize(link.site_url.as_deref().unwrap_or(US_CLOUD)) else {
        return AccountMatch::None;
    };
    let mut accounts: Vec<InfisicalAccountId> = account::rows(shared)
        .into_iter()
        .filter(|row| row.site_url == site)
        .map(|row| row.id)
        .collect();
    match accounts.len() {
        0 => AccountMatch::None,
        1 => AccountMatch::Matched {
            account: accounts.remove(0),
        },
        _ => AccountMatch::Ambiguous { accounts },
    }
}

/// `InfisicalLinkStatus` → `InfisicalLink`.
pub(super) fn status(shared: &Shared, workspace: WorkspaceId) -> Result<Response, Failure> {
    if !shared.state.records().workspaces.contains_key(&workspace) {
        return Err(Failure::UnknownWorkspace { workspace });
    }
    let status = match find(shared, workspace) {
        Some(found) => InfisicalLinkStatus {
            account: account_for(shared, found.project, &found.link),
            link: Some(found.link),
            origin: Some(found.origin),
            names: shared.integrations.infisical.names(workspace),
        },
        None => InfisicalLinkStatus {
            link: None,
            origin: None,
            account: AccountMatch::None,
            names: Vec::new(),
        },
    };
    Ok(Response::Integrations(
        IntegrationsResponse::InfisicalLink {
            status: Box::new(status),
        },
    ))
}

/// `ChooseInfisicalAccount` → `Done`.
pub(super) fn choose(
    shared: &Shared,
    project: ProjectId,
    account: InfisicalAccountId,
) -> Result<Response, Failure> {
    if !shared.state.records().projects.contains_key(&project) {
        return Err(Failure::UnknownProject { project });
    }
    if !account::exists(shared, account) {
        return Err(Failure::Integrations(
            IntegrationsFailure::UnknownInfisicalAccount { account },
        ));
    }
    shared
        .state
        .store()
        .local(|sql| {
            sql.execute(
                "INSERT INTO infisical_choices (project, account) VALUES (?1, ?2) \
                 ON CONFLICT (project) DO UPDATE SET account = excluded.account",
                params![project.to_string(), account.to_string()],
            )?;
            Ok(())
        })
        .map_err(|error| {
            tracing::warn!(%error, "couldn't keep the Machine Identity chosen");
            Failure::Internal
        })?;
    Ok(Response::Done)
}

/// The worktrees of `project` a detected link may be in: its own checkout,
/// then its live Workspaces'.
fn worktrees(shared: &Shared, project: ProjectId) -> Result<Vec<PathBuf>, Failure> {
    let records = shared.state.records();
    let root = records
        .projects
        .get(&project)
        .ok_or(Failure::UnknownProject { project })?
        .place
        .path
        .clone();
    let live = records
        .workspaces
        .values()
        .filter(|entry| {
            entry.workspace.project == project && entry.workspace.lifecycle == Lifecycle::Live
        })
        .map(|entry| entry.place.path.clone());
    Ok(std::iter::once(root).chain(live).collect())
}

/// `DismissDetectedInfisical` → `Done`: the project its `.infisical.json`
/// names is no longer a link here.
pub(super) fn dismiss(shared: &Shared, project: ProjectId) -> Result<Response, Failure> {
    let detected = worktrees(shared, project)?
        .iter()
        .find_map(|worktree| read_cli_config(worktree));
    let Some(detected) = detected else {
        return Ok(Response::Done);
    };
    shared
        .state
        .store()
        .local(|sql| {
            sql.execute(
                "INSERT INTO infisical_dismissed (project, project_id) VALUES (?1, ?2) \
                 ON CONFLICT (project) DO UPDATE SET project_id = excluded.project_id",
                params![project.to_string(), detected.project_id],
            )?;
            Ok(())
        })
        .map_err(|error| {
            tracing::warn!(%error, "couldn't keep the dismissal");
            Failure::Internal
        })?;
    Ok(Response::Done)
}
