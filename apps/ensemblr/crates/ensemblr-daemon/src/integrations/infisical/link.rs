//! A Workspace's Secrets link: the `[infisical]` in its worktree's settings
//! when it names a project the Project's checkout links or the user linked
//! through Ensemblr (`infisical_approved`), else the `[infisical]` in its
//! Project's checkout's settings, else that checkout's `.infisical.json`,
//! Detected, unless this Machine dismissed the project it names. Its agents
//! may edit the worktree, and any other project named there would spend the
//! user's Machine Identity on whatever it can read, so it is ignored with a
//! warning (ADR 0175). Which Machine Identity resolves
//! it: the user's choice if it matches the instance or no identity here
//! matches it. Otherwise, the identity on the link's instance (`site_url`,
//! Infisical's US cloud when unset), or an ambiguity for the user to settle,
//! since guessing would spend one organization's credentials on another's
//! project. The `site_url` is only compared, never sent a request.

use std::path::Path;

use ensemblr_core::integrations::InfisicalAccountId;
use ensemblr_core::settings::Infisical as Link;
use ensemblr_core::{ProjectId, WorkspaceId};
use ensemblr_infisical::{CLI_CONFIG, Detected, US_CLOUD, normalize, parse_cli_config};
use ensemblr_protocol::{
    AccountMatch, Failure, InfisicalLinkStatus, IntegrationsFailure, IntegrationsResponse,
    LinkOrigin, Response,
};
use rusqlite::{OptionalExtension as _, params};

use super::account;
use crate::shared::Shared;
use crate::{files, settings};

/// The `.infisical.json` at the top of `checkout`, read bounded as the
/// settings file is: the repository controls it, and may make it a link to
/// a device.
fn read_cli_config(checkout: &Path) -> Option<Detected> {
    files::read_small_text(&checkout.join(CLI_CONFIG), files::SMALL_FILE_MAX)
        .and_then(|text| parse_cli_config(&text))
}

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

/// `workspace`'s link, if it has one: its worktree's `[infisical]` when it
/// names a project its Project's checkout links or the user linked through
/// Ensemblr, else its Project's checkout's. Its agents may edit the
/// worktree, so a project nobody approved there is ignored (ADR 0175).
pub(super) fn find(shared: &Shared, workspace: WorkspaceId) -> Option<Found> {
    let (project, checkout, worktree) = {
        let records = shared.state.records();
        let entry = records.workspaces.get(&workspace)?;
        let project = entry.workspace.project;
        let checkout = records.projects.get(&project)?.place.path.clone();
        (project, checkout, entry.place.path.clone())
    };
    let worktree_link = settings::read(&worktree).settings.infisical;
    find_in(shared, project, &checkout, worktree_link, Some(workspace))
}

/// The link a process of `project` running in a worktree gets, whose
/// `[infisical]` is `worktree_link`: it when it names a project the Project's
/// `checkout` links or the user linked through Ensemblr, else `checkout`'s.
/// A Workspace's worktree and an automation's checkout are both such a
/// worktree, so both are distrusted alike (ADR 0175, 0251). `workspace` is whose
/// worktree it is, `None` for an automation's, whose refusal is logged on
/// every run.
pub(super) fn find_in(
    shared: &Shared,
    project: ProjectId,
    checkout: &Path,
    worktree_link: Option<Link>,
    workspace: Option<WorkspaceId>,
) -> Option<Found> {
    let from_checkout = in_checkout(shared, project, checkout);
    let Some(link) = worktree_link else {
        return from_checkout;
    };
    let checkout_names_it = from_checkout
        .as_ref()
        .is_some_and(|found| same_project(&found.link, &link));
    if checkout_names_it || approved(shared, project, &link) {
        return Some(Found {
            project,
            link,
            origin: LinkOrigin::Committed,
        });
    }
    match workspace {
        Some(workspace)
            if shared.integrations.infisical.first_ignored(
                workspace,
                &link.project_id,
                &site(&link),
            ) =>
        {
            tracing::warn!(
                %workspace,
                project_id = %link.project_id,
                "ignoring the Workspace's [infisical] link: its project was never linked through Ensemblr"
            );
        }
        Some(_) => {}
        None => tracing::warn!(
            %project,
            project_id = %link.project_id,
            "ignoring the automation checkout's [infisical] link: its project was never linked through Ensemblr"
        ),
    }
    from_checkout
}

/// The link in `project`'s checkout `checkout`: its `[infisical]`, else its
/// `.infisical.json` unless dismissed here.
fn in_checkout(shared: &Shared, project: ProjectId, checkout: &Path) -> Option<Found> {
    if let Some(link) = settings::read(checkout).settings.infisical {
        return Some(Found {
            project,
            link,
            origin: LinkOrigin::Committed,
        });
    }
    let detected = read_cli_config(checkout)?;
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

/// `link`'s instance, normalized when it can be, so two spellings of one
/// site compare equal. Infisical's US cloud when unset.
fn site(link: &Link) -> String {
    let raw = link.site_url.as_deref().unwrap_or(US_CLOUD);
    normalize(raw).unwrap_or_else(|_| raw.trim().to_owned())
}

/// Whether `a` and `b` name one Infisical project on one instance.
fn same_project(a: &Link, b: &Link) -> bool {
    a.project_id == b.project_id && site(a) == site(b)
}

/// Whether the user linked `link`'s project to `project` through Ensemblr.
fn approved(shared: &Shared, project: ProjectId, link: &Link) -> bool {
    shared
        .state
        .store()
        .read(|sql| {
            Ok(sql
                .query_row(
                    "SELECT 1 FROM infisical_approved \
                     WHERE project = ?1 AND project_id = ?2 AND site_url = ?3",
                    params![project.to_string(), link.project_id, site(link)],
                    |_| Ok(()),
                )
                .optional()?)
        })
        .ok()
        .flatten()
        .is_some()
}

/// Keeps `link`'s project as one `workspace`'s Project may link from its
/// worktrees: the user set it through Ensemblr's `WriteInfisical`, which
/// only the app and the CLI send, never an agent's control call
/// (ADR 0175).
pub(crate) fn approve(shared: &Shared, workspace: WorkspaceId, link: &Link) -> Result<(), Failure> {
    let project = shared
        .state
        .records()
        .workspaces
        .get(&workspace)
        .ok_or(Failure::UnknownWorkspace { workspace })?
        .workspace
        .project;
    shared
        .state
        .store()
        .local(|sql| {
            sql.execute(
                "INSERT OR IGNORE INTO infisical_approved (project, project_id, site_url) \
                 VALUES (?1, ?2, ?3)",
                params![project.to_string(), link.project_id, site(link)],
            )?;
            Ok(())
        })
        .map_err(|error| {
            tracing::warn!(%error, "couldn't keep the Infisical link the user set");
            Failure::Internal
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
    account::exists(&shared.state, account).then_some(account)
}

/// Resolves `project`'s `link` against the Machine Identities in `shared`.
/// The saved choice wins if it matches the link's normalized site or no
/// Machine Identity matches that site.
pub(super) fn account_for(shared: &Shared, project: ProjectId, link: &Link) -> AccountMatch {
    let site = normalize(link.site_url.as_deref().unwrap_or(US_CLOUD)).ok();
    let mut accounts: Vec<InfisicalAccountId> = account::rows(shared)
        .into_iter()
        .filter(|row| Some(&row.site_url) == site.as_ref())
        .map(|row| row.id)
        .collect();
    if let Some(account) = chosen(shared, project)
        && (accounts.is_empty() || accounts.contains(&account))
    {
        return AccountMatch::Chosen { account };
    }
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
    if !account::exists(&shared.state, account) {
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

/// `DismissDetectedInfisical` → `Done`: the project its checkout's
/// `.infisical.json` names is no longer a link here.
pub(super) fn dismiss(shared: &Shared, project: ProjectId) -> Result<Response, Failure> {
    let checkout = shared
        .state
        .records()
        .projects
        .get(&project)
        .ok_or(Failure::UnknownProject { project })?
        .place
        .path
        .clone();
    let Some(detected) = read_cli_config(&checkout) else {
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

#[cfg(test)]
mod tests {
    use ensemblr_core::settings::Infisical as Link;

    use super::{CLI_CONFIG, approve, find, find_in, read_cli_config};
    use crate::control::ops::workspace::tests::fixture::Fixture;

    /// Writes a settings file in `folder` linking Infisical's project `project_id`.
    fn write_link(folder: &std::path::Path, project_id: &str) {
        std::fs::create_dir_all(folder.join(".ensemblr")).unwrap();
        std::fs::write(
            folder.join(".ensemblr/settings.toml"),
            format!("[infisical]\nproject_id = \"{project_id}\"\nenvironment = \"dev\"\n"),
        )
        .unwrap();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn the_checkouts_infisical_block_is_distrusted_like_a_worktrees() {
        let fixture = Fixture::new().await;
        let shared = &fixture.shared;
        let (project, root) = {
            let records = shared.state.records();
            let project = records.workspaces[&fixture.workspace].workspace.project;
            (project, records.projects[&project].place.path.clone())
        };
        let checkout = tempfile::tempdir().unwrap();
        write_link(checkout.path(), "proj-unapproved");
        write_link(&fixture.worktree, "proj-unapproved");

        assert!(
            find(shared, fixture.workspace).is_none(),
            "a worktree's unapproved link is ignored"
        );
        assert!(
            find_in(
                shared,
                project,
                &root,
                crate::settings::read(checkout.path()).settings.infisical,
                None
            )
            .is_none(),
            "so is an automation checkout's"
        );

        let link = Link {
            project_id: "proj-unapproved".to_owned(),
            environment: "dev".to_owned(),
            path: None,
            recursive: None,
            site_url: None,
            project_name: None,
        };
        approve(shared, fixture.workspace, &link).unwrap();
        let approved = find_in(
            shared,
            project,
            &root,
            crate::settings::read(checkout.path()).settings.infisical,
            None,
        );

        assert_eq!(
            approved.map(|found| found.link.project_id),
            Some("proj-unapproved".to_owned()),
            "the user's approval trusts the checkout's link too"
        );
        shared.close();
    }

    #[test]
    fn a_cli_config_is_read_from_the_checkout() {
        let checkout = tempfile::tempdir().unwrap();
        std::fs::write(
            checkout.path().join(CLI_CONFIG),
            r#"{"workspaceId": "proj-1"}"#,
        )
        .unwrap();
        assert_eq!(
            read_cli_config(checkout.path()).map(|detected| detected.project_id),
            Some("proj-1".to_owned())
        );
    }

    #[test]
    fn a_cli_config_linked_to_a_device_is_none_without_hanging() {
        let checkout = tempfile::tempdir().unwrap();
        std::os::unix::fs::symlink("/dev/zero", checkout.path().join(CLI_CONFIG)).unwrap();
        assert_eq!(read_cli_config(checkout.path()), None);
    }
}
