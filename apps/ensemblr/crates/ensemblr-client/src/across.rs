//! What spans two Environments (ADR 0189, 0193). Daemons never talk to each
//! other, so whatever needs two is the client's, with two [`Client`]s in
//! hand. Here rather than in the app, it is tested against two real daemons
//! without GPUI, and the CLI can reach it later.

use ensemblr_core::config::copy::copyable;
use ensemblr_core::config::patch::ConfigChange;
use ensemblr_core::config::resolve::Source;
use ensemblr_core::integrations::{
    InfisicalAccountId, KaneoAccountId, KaneoOrganizationId, LinearAccountId, LinearOrganizationId,
    TrackerIssue, TrackerKey,
};
use ensemblr_core::workspace::Lifecycle;
use ensemblr_core::{ProjectId, WorkspaceId};
use ensemblr_protocol::settings::CloneLine;
use ensemblr_protocol::{
    IntegrationsInfo, KaneoAccountState, LinearAccountInfo, LinearRelay, NewWorkspace, ProjectInfo,
    SignInExport, SignInRef, SourceRequest, TrackerAccountState, WorkState, WorkspaceSummary,
};

use crate::client::Client;
use crate::error::ClientError;

/// Why something across two Environments didn't happen.
#[derive(Debug, thiserror::Error)]
pub enum AcrossError {
    /// One of the two Environments failed.
    #[error(transparent)]
    Client(#[from] ClientError),
    /// The Workspace got a message or a change since the app looked.
    #[error("the Workspace isn't empty any more")]
    Touched,
    /// The Project has no `origin`, so it can't be cloned to another
    /// Environment.
    #[error("the Project has no remote")]
    NoRemote,
    /// The target isn't signed in to the account of the issue the Workspace
    /// is made from.
    #[error("not signed in to the issue's account")]
    NotSignedIn,
}

/// What [`copy_settings`] wrote.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SettingsCopied {
    /// How many values.
    pub count: usize,
}

/// Returns the Project with `origin` on `to`. If unregistered, asks `to` to
/// adopt or clone `origin_url`, passing clone progress to `log`.
///
/// # Remarks
///
/// A clone can fail because another one of the same repository got there
/// first and took its folder, so a failed clone lists again and reuses a
/// Project with the same `origin`, and no other.
///
/// # Errors
///
/// [`AcrossError::NoRemote`] when `origin_url` is empty;
/// [`AcrossError::Client`] when either Environment fails.
pub async fn ensure_project(
    to: &Client,
    origin: &str,
    origin_url: &str,
    log: impl FnMut(CloneLine) + Send,
) -> Result<ProjectInfo, AcrossError> {
    if let Some(found) = project_at(to, origin).await? {
        return Ok(found);
    }
    if origin_url.is_empty() {
        return Err(AcrossError::NoRemote);
    }
    match to
        .clone_project_logged(origin_url.to_owned(), None, log)
        .await
    {
        Ok(cloned) => Ok(cloned),
        Err(error) => match project_at(to, origin).await {
            Ok(Some(found)) => Ok(found),
            Ok(None) | Err(_) => Err(error.into()),
        },
    }
}

/// Returns the Project `to` lists with `origin`, if any.
///
/// # Errors
///
/// As every request.
async fn project_at(to: &Client, origin: &str) -> Result<Option<ProjectInfo>, ClientError> {
    Ok(to
        .list_projects()
        .await?
        .into_iter()
        .find(|project| project.origin.as_deref() == Some(origin)))
}

/// Returns the source `to` makes a Workspace from for `issue`, through the
/// account `to` itself holds for it, or `None` when it isn't signed in to that
/// account. A GitHub or GitLab issue needs no account, and `assigned_ok` says
/// whether it may be taken though it is assigned: the Issues view alone says
/// yes. `id` is the forge's own id of such an issue, where the caller holds it,
/// so another one under the same number is refused. Other issues ignore both.
///
/// # Remarks
///
/// An account id means something to one daemon alone, so the one that listed
/// `issue` is never passed on. A Linear account is its organization's; a
/// Kaneo one is an organization's, preferring the user who listed it.
///
/// # Errors
///
/// As every request, and when a Kaneo instance can't resolve the issue's page.
pub async fn issue_source(
    to: &Client,
    issue: &TrackerIssue,
    assigned_ok: bool,
    id: Option<String>,
) -> Result<Option<SourceRequest>, ClientError> {
    Ok(match &issue.key {
        TrackerKey::Github { repo, number } | TrackerKey::Gitlab { repo, iid: number } => {
            Some(SourceRequest::Issue {
                repo: Some(repo.clone()),
                number: *number,
                assigned_ok,
                id,
            })
        }
        TrackerKey::Linear {
            organization,
            issue: id,
        } => linear_account(&to.integrations_overview().await?, organization).map(|account| {
            SourceRequest::LinearIssue {
                account,
                issue: id.clone(),
            }
        }),
        TrackerKey::Kaneo { organization, .. } => {
            let info = to.integrations_overview().await?;
            let Some(account) = kaneo_account(&info, organization, issue.viewer.as_deref()) else {
                return Ok(None);
            };
            Some(SourceRequest::KaneoIssue {
                account,
                issue: to.resolve_kaneo_link(account, issue.url.clone()).await?,
            })
        }
    })
}

/// Returns the Projects of `to` that a Workspace can be made in from `issue`:
/// those that take it, or none when `to` isn't signed in to its account, since
/// [`issue_source`] would then have nothing to make it from.
///
/// # Errors
///
/// As every request.
pub async fn issue_takers(
    to: &Client,
    issue: &TrackerIssue,
) -> Result<Vec<ProjectId>, ClientError> {
    let Some(container) = issue.container.clone() else {
        return Ok(Vec::new());
    };
    let forge = matches!(
        issue.key,
        TrackerKey::Github { .. } | TrackerKey::Gitlab { .. }
    );
    if !forge && !can_read(&to.integrations_overview().await?, issue) {
        return Ok(Vec::new());
    }
    to.issue_takers(issue.key.clone(), container).await
}

/// Whether an account of `info` reads `issue`, by the choice [`issue_source`]
/// makes. A GitHub or GitLab issue needs none.
fn can_read(info: &IntegrationsInfo, issue: &TrackerIssue) -> bool {
    match &issue.key {
        TrackerKey::Github { .. } | TrackerKey::Gitlab { .. } => true,
        TrackerKey::Linear { organization, .. } => linear_account(info, organization).is_some(),
        TrackerKey::Kaneo { organization, .. } => {
            kaneo_account(info, organization, issue.viewer.as_deref()).is_some()
        }
    }
}

/// Returns the account of `info` that reads `organization`'s Linear issues and
/// hasn't been refused, if any.
fn linear_account(
    info: &IntegrationsInfo,
    organization: &LinearOrganizationId,
) -> Option<LinearAccountId> {
    info.linear
        .iter()
        .find(|account| {
            account.organization == *organization
                && account.state != TrackerAccountState::ReconnectRequired
        })
        .map(|account| account.id)
}

/// Returns the account of `info` that reads `organization`'s Kaneo issues: the
/// one signed in as `viewer` when there is one.
///
/// # Remarks
///
/// Usable means what it means to the daemon: one that must be connected again,
/// or whose instance lacks what Ensemblr needs, has every read refused. One
/// whose instance can't be reached may answer by the time it is asked.
fn kaneo_account(
    info: &IntegrationsInfo,
    organization: &KaneoOrganizationId,
    viewer: Option<&str>,
) -> Option<KaneoAccountId> {
    let usable = || {
        info.kaneo.iter().filter(|account| {
            matches!(
                account.state,
                KaneoAccountState::Connected | KaneoAccountState::Unreachable
            ) && account
                .organizations
                .iter()
                .any(|held| held.id == organization.as_str())
        })
    };
    usable()
        .find(|account| viewer == Some(account.user.id.as_str()))
        .or_else(|| usable().next())
        .map(|account| account.id)
}

/// The picker: creates `new` on `to`, then deletes `workspace` on `from` if
/// it is still untouched, and returns what `to` made. When `from` refuses the
/// delete, or can't be reached to be sent it, nothing on `from` changes and
/// what `to` had made is deleted, as far as `to` can still be reached. When
/// the answer is lost, `from` may have deleted its Workspace already, so the
/// one on `to` is kept.
///
/// # Errors
///
/// [`AcrossError::Touched`] when `workspace` got a message or a change since
/// the app looked; [`AcrossError::Client`] when either Environment fails.
pub async fn recreate_on(
    from: &Client,
    workspace: WorkspaceId,
    to: &Client,
    new: NewWorkspace,
) -> Result<WorkspaceSummary, AcrossError> {
    require_untouched(from, workspace).await?;
    let made = to.create_workspace(new).await?.summary;
    if let Err(error) = from.delete_untouched_workspace(workspace).await {
        if matches!(
            error,
            ClientError::Daemon(_) | ClientError::Unreachable { .. } | ClientError::Unroutable(_)
        ) {
            let _ = to.delete_untouched_workspace(made.id).await;
        }
        return Err(match error {
            ClientError::Daemon(ensemblr_protocol::Failure::WorkspaceTouched { .. }) => {
                AcrossError::Touched
            }
            other => AcrossError::Client(other),
        });
    }
    Ok(made)
}

/// ADR 0189's rule on the daemon's own answer: live and ready, no Session
/// ever opened in it, no changed file and no commit. (The app adds its
/// `opening` tabs.)
async fn require_untouched(from: &Client, workspace: WorkspaceId) -> Result<(), AcrossError> {
    let now = from.subscribe_workspaces().await?;
    let untouched = now
        .workspaces()
        .iter()
        .find(|summary| summary.id == workspace)
        .is_some_and(|summary| {
            summary.lifecycle == Lifecycle::Live
                && summary.state == WorkState::Ready
                && summary
                    .changes
                    .as_ref()
                    .is_none_or(|changes| changes.files == 0 && changes.ahead == 0)
        })
        && !now
            .sessions()
            .iter()
            .any(|session| session.workspace == workspace);
    if untouched {
        Ok(())
    } else {
        Err(AcrossError::Touched)
    }
}

/// "Copy settings to…": every [`ensemblr_core::config::copy::copyable`]
/// value the user set on `from`, in one `patch_config` on `to`, and `from`'s
/// limit on pickups when it has one, which counts as one more. A value the
/// target's `managed.locked` locks is left out, as the daemon would refuse
/// the whole patch for it. Returns how many values were written.
///
/// # Errors
///
/// [`AcrossError::Client`] when either Environment fails.
pub async fn copy_settings(from: &Client, to: &Client) -> Result<SettingsCopied, AcrossError> {
    let source = from.subscribe_config().await?;
    let target = to.subscribe_config().await?;
    let locked = &target.start().values;
    let changes: Vec<ConfigChange> = source
        .start()
        .values
        .iter()
        .filter(|set| set.source == Source::Config && copyable(set.id))
        .filter(|set| {
            !locked
                .iter()
                .any(|there| there.id == set.id && there.locked)
        })
        .map(|set| ConfigChange {
            id: set.id,
            value: Some(set.value.clone()),
        })
        .collect();
    let limit = from.automation_host().await?.limit;
    let written = changes.len();
    if !changes.is_empty() {
        to.patch_config(changes).await?;
    }
    if limit.is_some() {
        to.set_automation_limit(limit).await?;
    }
    Ok(SettingsCopied {
        count: written + usize::from(limit.is_some()),
    })
}

/// Copies an Infisical account: `ExportSignIn` on `from`,
/// `InfisicalAddAccount` on `to`.
///
/// # Errors
///
/// [`AcrossError::Client`] when either Environment fails.
pub async fn copy_infisical(
    from: &Client,
    account: InfisicalAccountId,
    to: &Client,
) -> Result<(), AcrossError> {
    let exported = from
        .export_sign_in(SignInRef::Infisical { account })
        .await?;
    let SignInExport::Infisical {
        label,
        site_url,
        client_id,
        client_secret,
    } = exported
    else {
        return Err(ClientError::Unexpected.into());
    };
    to.add_infisical_account(Some(label), site_url, client_id, client_secret)
        .await?;
    Ok(())
}

/// Copies `gh`'s token: `ExportSignIn { Gh }` on `from`, `ImportGhToken` on
/// `to`.
///
/// # Errors
///
/// [`AcrossError::Client`] when either Environment fails.
pub async fn copy_gh(from: &Client, to: &Client) -> Result<(), AcrossError> {
    let SignInExport::Gh { token, .. } = from.export_sign_in(SignInRef::Gh).await? else {
        return Err(ClientError::Unexpected.into());
    };
    to.import_gh_token(token).await?;
    Ok(())
}

/// A Linear sign-in for `to` with the browser on this Machine: `own` binds
/// the callback, `to` runs PKCE, and `open_url` opens Linear's page. Linear
/// rotates refresh tokens, so `to` gets its own authorization, never copied
/// tokens.
///
/// # Errors
///
/// [`AcrossError::Client`] when an Environment fails, the user denies, or
/// the callback times out.
pub async fn linear_sign_in_for(
    own: &Client,
    to: &Client,
    open_url: impl FnOnce(&str) + Send,
) -> Result<LinearAccountInfo, AcrossError> {
    let (callback, redirect_uri, state) = own.bind_linear_callback().await?;
    let relayed = async {
        let started = to
            .linear_sign_in_relayed(LinearRelay {
                redirect_uri,
                state: state.clone(),
            })
            .await?;
        open_url(&started.url);
        let code = own.await_linear_callback(callback).await?;
        to.finish_linear_sign_in(started.attempt, code, state).await
    }
    .await;
    if relayed.is_err() {
        // Frees the port; a callback that was caught is already gone.
        let _ = own.cancel_linear_callback(callback).await;
    }
    Ok(relayed?)
}

#[cfg(test)]
mod tests {
    use ensemblr_core::integrations::{KaneoAccountId, KaneoOrganizationId, LinearOrganizationId};
    use ensemblr_protocol::IntegrationsInfo;
    use serde_json::{Value, json};

    use super::{kaneo_account, linear_account};

    /// Returns the integrations of a daemon holding `linear` and `kaneo`.
    fn info(linear: &Value, kaneo: &Value) -> IntegrationsInfo {
        serde_json::from_value(json!({
            "keyring": {"keyring": "memory"}, "linear_client_id": true,
            "linear": linear, "kaneo": kaneo, "infisical": [],
        }))
        .unwrap()
    }

    /// Returns a Kaneo account numbered `n`, signed in as `user` to
    /// organization `org`, in `state`.
    fn kaneo(n: u8, user: &str, state: &str) -> Value {
        json!({"id": format!("00000000-0000-0000-0000-0000000000{n:02}"),
            "user": {"id": user, "name": user}, "state": {"state": state},
            "organizations": [{"id": "org"}]})
    }

    /// Returns the id of the Kaneo account numbered `n`.
    fn id(n: u8) -> KaneoAccountId {
        format!("00000000-0000-0000-0000-0000000000{n:02}")
            .parse()
            .unwrap()
    }

    #[test]
    fn a_kaneo_issue_takes_the_viewers_account_and_else_any_account_of_the_organization() {
        let held = info(
            &json!([]),
            &json!([kaneo(1, "u-1", "connected"), kaneo(2, "u-2", "connected")]),
        );
        let org = KaneoOrganizationId::new("org");
        assert_eq!(kaneo_account(&held, &org, Some("u-2")), Some(id(2)));
        assert_eq!(kaneo_account(&held, &org, Some("u-9")), Some(id(1)));
        assert_eq!(kaneo_account(&held, &org, None), Some(id(1)));
        assert_eq!(
            kaneo_account(&held, &KaneoOrganizationId::new("other"), Some("u-2")),
            None
        );
    }

    #[test]
    fn a_kaneo_account_whose_instance_is_refused_gives_way_to_a_usable_one() {
        let org = KaneoOrganizationId::new("org");
        let refused = kaneo(1, "u-1", "spec_refused");
        let alone = info(&json!([]), &json!([refused]));
        assert_eq!(kaneo_account(&alone, &org, Some("u-1")), None);
        let beside = info(
            &json!([]),
            &json!([refused, kaneo(2, "u-2", "unreachable")]),
        );
        assert_eq!(kaneo_account(&beside, &org, Some("u-1")), Some(id(2)));
    }

    #[test]
    fn a_refused_account_reads_no_issue() {
        let held = info(&json!([]), &json!([kaneo(1, "u-1", "reconnect_required")]));
        assert_eq!(
            kaneo_account(&held, &KaneoOrganizationId::new("org"), Some("u-1")),
            None
        );
        assert_eq!(
            linear_account(&held, &LinearOrganizationId::new("org")),
            None
        );
    }
}
