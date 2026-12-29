//! Builder B: Linear in the daemon (plan §2.5). Accounts are this
//! Machine's, one per organization; their tokens are in the keyring
//! (`local::keys`), their identities in `linear_accounts`. The cache is
//! `linear_issues`, synced by scope when something asks (ADR 0108). Reads
//! merge every account and narrow on failures; a write goes to exactly
//! one account and an ambiguous one is refused. B also brings the control
//! port's account implementation (the Tracker account seam, its
//! rules unchanged), the close-out's `LinkedIssueCloser`, the linked-issue
//! directive in the per-turn preamble, and the images.
//!
//! The frozen surface the other parts use: [`client_id`], [`accounts`]
//! (the feed), [`account_for`], [`issue_source`], [`backlog`],
//! [`freshness`] and [`refresh`] (C's Backlog and Workspaces from issues).
//!
//! Its parts: `accounts` (the rows), `sign_in`, `tokens` (refresh,
//! single-flight per account), `call` (GraphQL as an account, two at a
//! time), `cache` (the issue rows), `sync` (the scopes, coalesced),
//! `reads` (the Issues view's requests), `assets` (the images), `port`
//! (the control layer's backend), `close_out`, `directive`.

pub(crate) mod accounts;
mod implementation;
mod mapping;
pub(crate) use implementation::Implementation;
pub(crate) use mapping::CLOSED_TYPES;
pub(crate) mod assets;
mod cache;
mod call;
mod close_out;
mod closing;
mod comments;
mod directive;
pub(crate) mod port;
pub(crate) mod problem;
mod reads;
pub(super) mod ready;
mod relay;
mod script;
mod sign_in;
pub(crate) mod sync;
/// Encodes `detail` as the unchanged protocol reply.
///
/// # Errors
/// Returns `Internal` if a provider omitted its wire detail.
fn detail_response(detail: super::tracker::IssueDetail) -> Result<Response, Failure> {
    detail
        .wire
        .map(|detail| {
            Response::Integrations(IntegrationsResponse::Issue {
                detail: Box::new(detail),
            })
        })
        .ok_or(Failure::Internal)
}

/// Encodes `metadata` as the unchanged protocol reply.
///
/// # Errors
/// Returns `Internal` if a provider omitted its wire metadata.
fn metadata_response(metadata: super::tracker::IssueMetadata) -> Result<Response, Failure> {
    metadata
        .wire
        .map(|metadata| Response::Integrations(IntegrationsResponse::IssueMetadata { metadata }))
        .ok_or(Failure::Internal)
}

#[cfg(test)]
pub(crate) mod tests;
pub(crate) mod tokens;
pub(crate) mod work_on_issue;

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use ensemblr_core::Tracker;
use ensemblr_core::integrations::{
    IssueLink, LinearAccountId, LinearIssueId, LinearIssueRef, LinearOrganizationId,
    LinearProjectRef, LinkKind, SignInId, TeamRef, TrackerIssue,
};
use ensemblr_core::setup::{CheckProblem, CheckState};
use ensemblr_protocol::{
    AccountFailure, Failure, IntegrationsFailure, IntegrationsRequest, IntegrationsResponse,
    IssuePatch, IssueScope, LinearAccountInfo, LinkChoice, Response, SourceFreshness,
    SourceProblem, TrackerAccountState, TrackerProblem, TrackerSource,
};
use tokio::sync::{Mutex as AsyncMutex, RwLock, Semaphore, watch};

pub(crate) use self::directive::directive;
pub(super) use self::ready::{carries_marker, has_status};
use super::tracker::TrackerAccounts as _;
use super::trackers::{self, now_ms};
use crate::shared::Shared;
use crate::state;
use ensemblr_core::integrations::TrackerAccountRef;

/// Linear's state: the sign-ins in flight, the short account-install gate,
/// each account's token lock and call lane, the syncs in flight and when
/// each scope last synced.
#[derive(Debug, Default)]
pub(crate) struct Linear {
    sign_ins: Mutex<HashMap<SignInId, sign_in::Attempt>>,
    /// Callbacks this Environment holds for another's relayed sign-in.
    callbacks: trackers::relay::Callbacks,
    pub(crate) connecting: tokio::sync::Mutex<()>,
    /// Serializes reopening or creating a Workspace from Linear's custom script.
    opening: tokio::sync::Mutex<()>,
    credentials: Mutex<HashMap<LinearAccountId, Arc<RwLock<()>>>>,
    refreshing: Mutex<HashMap<LinearAccountId, Arc<tokio::sync::Mutex<()>>>>,
    lanes: Mutex<HashMap<LinearAccountId, Arc<Semaphore>>>,
    syncs: Mutex<HashMap<sync::Key, watch::Receiver<Option<sync::Outcome>>>>,
    synced: Mutex<HashMap<sync::Key, Option<Instant>>>,
    deltas: Mutex<HashMap<LinearAccountId, Arc<AsyncMutex<sync::DeltaState>>>>,
    limited: Mutex<HashMap<LinearAccountId, i64>>,
    narrowed: Mutex<HashSet<(LinearAccountId, TrackerProblem)>>,
}

/// A Linear issue as a new Workspace takes it: its `Source::Issue`'s
/// tracker, title and page, and its team and Linear project for the
/// Project's Issue links.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LinearIssueSource {
    /// `Tracker::Linear` with the organization, id, identifier and team.
    pub(crate) tracker: Tracker,
    /// Its title.
    pub(crate) title: String,
    /// Its page.
    pub(crate) url: String,
    /// Its team.
    pub(crate) team: TeamRef,
    /// Its Linear project, if it is in one.
    pub(crate) project: Option<LinearProjectRef>,
}

/// Runs tracker `request` on `shared` and returns its response or typed refusal.
///
/// # Errors
/// Returns the selected account's validation, authentication or service refusal.
pub(super) async fn handle(
    shared: &Arc<Shared>,
    request: IntegrationsRequest,
) -> Result<Response, Failure> {
    use IntegrationsRequest as R;
    match request {
        R::OpenLinearIssue {
            identifier,
            work_dir,
            account,
        } => work_on_issue::open(shared, identifier, work_dir.as_deref(), account).await,
        R::ResolveLinearIssue {
            identifier,
            account,
        } => resolve(shared, &identifier, account).await,
        request @ (R::LinearScript | R::SetUpLinearScript { .. }) => {
            script_request(shared, &request)
        }
        request @ (R::LinearSignIn { .. }
        | R::FinishLinearSignIn { .. }
        | R::BindLinearCallback
        | R::AwaitLinearCallback { .. }
        | R::CancelLinearCallback { .. }
        | R::AwaitLinearSignIn { .. }
        | R::CancelLinearSignIn { .. }
        | R::LinearSignOut { .. }) => sign_in_request(shared, request).await,
        request @ (R::Issues { .. } | R::IssuesCached { .. } | R::SearchIssues { .. }) => {
            list_request(shared, request).await
        }
        R::Issue { account, issue } => super::tracker::TrackerRegistry
            .issue(shared, account, &issue, super::tracker::ReadDepth::Detail)
            .await
            .and_then(detail_response),
        R::IssueMetadata { account, force } => super::tracker::TrackerRegistry
            .metadata(shared, selected_account(shared, account)?, force)
            .await
            .and_then(metadata_response),
        R::UpdateIssue {
            account,
            issue,
            patch,
        } => update_issue(shared, account, issue, patch).await,
        R::IssueAsset { account, url } => issue_asset(shared, account, &url).await,
        _ => Err(Failure::Unsupported),
    }
}

/// Reads or writes the host's `linear` script for `request`.
///
/// # Errors
/// Returns script failures, or unsupported for another request.
fn script_request(
    shared: &Arc<Shared>,
    request: &IntegrationsRequest,
) -> Result<Response, Failure> {
    let home = &shared.config.harness_homes.home;
    let state = match request {
        IntegrationsRequest::LinearScript => script::read(home)?,
        IntegrationsRequest::SetUpLinearScript { replace } => script::write(home, *replace)?,
        _ => return Err(Failure::Unsupported),
    };
    Ok(Response::Integrations(IntegrationsResponse::LinearScript {
        state,
    }))
}

/// Runs the Linear sign-in or sign-out `request` on `shared`.
///
/// # Errors
/// Returns sign-in, callback or account failures.
async fn sign_in_request(
    shared: &Arc<Shared>,
    request: IntegrationsRequest,
) -> Result<Response, Failure> {
    use IntegrationsRequest as R;
    match request {
        R::LinearSignIn { relay: None } => sign_in::start(shared),
        R::AwaitLinearSignIn { attempt } => sign_in::wait(shared, attempt).await,
        R::CancelLinearSignIn { attempt } => sign_in::cancel(shared, attempt),
        R::LinearSignOut { account } => sign_in::sign_out(shared, account).await,
        request => relay::handle(shared, request).await,
    }
}

/// Answers the issue list `request` on `shared` from every selected tracker.
///
/// # Errors
/// Returns account or read failures, or unsupported for another request.
async fn list_request(
    shared: &Arc<Shared>,
    request: IntegrationsRequest,
) -> Result<Response, Failure> {
    use IntegrationsRequest as R;
    let registry = super::tracker::TrackerRegistry;
    match request {
        R::Issues {
            account,
            filter,
            force,
            quiet,
        } => {
            let filter = super::tracker::IssueFilter {
                asked: Some(super::kaneo::sync::mark(shared)),
                ..selected_filter(filter, account)
            };
            registry.issues(shared, &filter, Some(force), quiet).await
        }
        R::IssuesCached { account, filter } => {
            registry
                .issues(shared, &selected_filter(filter, account), None, true)
                .await
        }
        R::SearchIssues {
            term,
            account,
            team,
            started,
        } => {
            let filter = super::tracker::IssueFilter {
                account,
                container: team,
                control: false,
                asked: None,
                scope: if started {
                    IssueScope::Started
                } else {
                    IssueScope::Unstarted
                },
            };
            registry.search(shared, &term, &filter).await
        }
        _ => Err(Failure::Unsupported),
    }
    .map(list_response)
}

/// Applies `patch` to `issue` with the selected `account`'s tracker.
///
/// # Errors
/// Returns account selection or write failures.
async fn update_issue(
    shared: &Arc<Shared>,
    account: Option<TrackerAccountRef>,
    issue: LinearIssueId,
    patch: IssuePatch,
) -> Result<Response, Failure> {
    let selected = selected_account(shared, account)?;
    if let TrackerAccountRef::Kaneo(id) = selected {
        return super::kaneo::update_user(shared, id, issue.as_str(), &patch).await;
    }
    reads::update(shared, linear_account(selected)?, &issue, &patch).await
}

/// Fetches the image at `url` through the selected `account`'s tracker.
///
/// # Errors
/// Returns account selection or download failures.
async fn issue_asset(
    shared: &Arc<Shared>,
    account: Option<TrackerAccountRef>,
    url: &str,
) -> Result<Response, Failure> {
    super::tracker::TrackerRegistry::account(selected_account(shared, account)?)
        .asset(shared, selected_account(shared, account)?, url)
        .await
        .map(|path| Response::Integrations(IntegrationsResponse::AssetFile { path }))
}

/// Resolves a Linear issue identifier to the issue and the account that
/// holds it.
///
/// # Arguments
///
/// * `shared` - the daemon's state.
/// * `identifier` - the issue's identifier, such as `ENG-12`.
/// * `account` - the account to look it up with, or `None` to try each.
///
/// # Errors
///
/// A [`Failure::Integrations`] when no account is connected, none has the
/// issue, or more than one does, or when the network fails
/// (`LinearUnreachable`). `Failure::InvalidRequest` for a blank identifier
/// and `Failure::Internal` for an account id that doesn't parse, both
/// propagated from `work_on_issue::identify`.
async fn resolve(
    shared: &Arc<Shared>,
    identifier: &str,
    account: Option<LinearAccountId>,
) -> Result<Response, Failure> {
    let found = work_on_issue::identify(shared, identifier, account).await?;
    Ok(Response::Integrations(
        IntegrationsResponse::LinearIssueResolved {
            account: found.account,
            issue: found.issue,
        },
    ))
}

/// The OAuth client id this daemon signs in with: config.json's
/// `app.linear.clientId`, else the one the build carries; `None` turns
/// Connect off, and so does a daemon that reaches no Linear.
pub(crate) fn client_id(shared: &Shared) -> Option<String> {
    let endpoints = shared.config.integrations.linear.as_ref()?;
    shared
        .state
        .user_config()
        .linear
        .client_id
        .or_else(|| endpoints.client_id.clone())
}

/// Every Linear account on this Machine.
pub(crate) fn accounts(shared: &Shared) -> Vec<LinearAccountInfo> {
    accounts::all(shared)
        .iter()
        .map(accounts::Row::info)
        .collect()
}

/// `issue` of `account`, from Linear, as a new Workspace or its first
/// message takes it.
pub(crate) async fn issue_source(
    shared: &Arc<Shared>,
    account: LinearAccountId,
    issue: &LinearIssueId,
) -> Result<LinearIssueSource, Failure> {
    let (live, reconnect) = reach(shared, Some(account))?;
    let row = live
        .into_iter()
        .chain(reconnect)
        .next()
        .ok_or(Failure::Integrations(
            IntegrationsFailure::UnknownLinearAccount { account },
        ))?;
    let found = reads::lookup(shared, account, issue.as_str())
        .await
        .map_err(|problem| problem.failure(account, issue.as_str()))?;
    let team = TeamRef {
        id: ensemblr_core::integrations::LinearTeamId::new(found.team.id.clone()),
        key: found.team.key.clone(),
    };
    let reference = LinearIssueRef {
        organization: row.organization.clone(),
        issue: LinearIssueId::new(found.id.clone()),
        identifier: found.identifier.clone(),
        team: team.id.clone(),
    };
    Ok(LinearIssueSource {
        tracker: Tracker::Linear(Box::new(reference)),
        title: found.title,
        url: found.url,
        team,
        project: found.project.map(project_ref),
    })
}

/// The Linear project the cached `issue` of `organization` is in
/// ([`cache::project_of`]).
pub(crate) fn project_of(
    shared: &Shared,
    organization: &LinearOrganizationId,
    issue: &LinearIssueId,
) -> Option<LinearProjectRef> {
    cache::project_of(shared, organization, issue)
}

/// Linear's `project` of an issue, as an Issue link is matched against it.
fn project_ref(project: ensemblr_linear::model::ProjectRef) -> LinearProjectRef {
    LinearProjectRef {
        id: project.id,
        name: project.name,
    }
}

/// Every team and project the accounts in `shared` have cached, each with its
/// organization.
pub(super) fn offered(shared: &Shared) -> super::links::view::Offered {
    let mut offered = super::links::view::Offered::default();
    for row in accounts::all(shared) {
        let Some((metadata, _)) = cache::metadata(shared, row.id) else {
            continue;
        };
        let choice = |kind, id: &str, name: &str, key: &str| LinkChoice {
            link: IssueLink {
                kind,
                id: id.to_owned(),
                name: name.to_owned(),
                teams: Vec::new(),
            },
            key: key.to_owned(),
            organization: row.organization_name.clone(),
            linked: false,
        };
        let (teams, projects) = (&metadata.teams, &metadata.projects);
        offered.more_teams |= teams.has_next_page();
        offered.more_projects |= projects.has_next_page();
        offered.choices.extend(
            teams
                .nodes
                .iter()
                .map(|team| choice(LinkKind::Container, &team.id, &team.name, &team.key)),
        );
        offered.choices.extend(
            projects
                .nodes
                .iter()
                .map(|project| choice(LinkKind::Project, &project.id, &project.name, "")),
        );
    }
    offered
}

/// The unstarted issues of every connected account, from the cache, each
/// with its team and organization and its Linear project; `takers`
/// empty, as C fills them.
pub(crate) fn backlog(shared: &Shared) -> Vec<(TrackerIssue, Option<LinearProjectRef>)> {
    let connected: Vec<accounts::Row> = accounts::all(shared)
        .into_iter()
        .filter(|row| !row.reconnect)
        .collect();
    cache::rows_in_projects(
        shared,
        &connected,
        crate::integrations::local::SCOPE_UNSTARTED,
        None,
    )
}

/// Where each account's unstarted source stands, from `tracker_sources`.
pub(crate) fn freshness(shared: &Shared) -> Vec<SourceFreshness> {
    let running = state::lock(&shared.integrations.linear.syncs)
        .keys()
        .copied()
        .collect::<HashSet<sync::Key>>();
    accounts::all(shared)
        .into_iter()
        .map(|row| {
            let (fetched_at, failure, failure_since) = cache::source(shared, row.id);
            let failure = if row.waiting {
                Some(TrackerProblem::WaitingForFleet)
            } else if row.reconnect {
                Some(TrackerProblem::ReconnectRequired)
            } else {
                failure.and_then(|failure| serde_json::from_str(&failure).ok())
            };
            SourceFreshness {
                source: TrackerSource::Linear { account: row.id },
                fetched_at,
                refreshing: running.contains(&(row.id, IssueScope::Unstarted)),
                failure: failure.map(|linear| SourceProblem::Linear { linear }),
                failure_since,
            }
        })
        .collect()
}

/// Refreshes each connected account's Unstarted scope and returns its
/// freshness. `force` requests a full sync even if that scope is fresh.
#[cfg(test)]
pub(crate) async fn refresh(shared: &Arc<Shared>, force: bool) -> Vec<SourceFreshness> {
    Implementation
        .refresh(shared, IssueScope::Unstarted, force)
        .await
}

/// Tells the Backlog and Integrations followers about a cache change or a
/// successful write to `written` through Ensemblr.
fn changed(shared: &Arc<Shared>, written: Option<&LinearIssueId>) {
    crate::automation::pickup::takes::changed(shared);
    trackers::changed(shared);
    super::feed::linear_changed(shared, written);
}

/// Updates deduplication for the accounts that failed or `answered`.
/// Returns whether `failures` contains a new account or problem.
fn newly_narrowed(
    shared: &Shared,
    failures: &[AccountFailure],
    answered: &[LinearAccountId],
) -> bool {
    let mut previous = state::lock(&shared.integrations.linear.narrowed);
    let mut changed = false;
    previous.retain(|(id, problem)| {
        !answered.contains(id)
            && !failures
                .iter()
                .any(|failure| failure.account == *id && failure.problem != *problem)
    });
    for failure in failures {
        if let TrackerAccountRef::Linear(account) = failure.account {
            changed |= previous.insert((account, failure.problem));
        }
    }
    changed
}

/// The Linear setup check: a warning while no account is connected, or
/// while some must be connected again.
pub(crate) fn check(shared: &Shared) -> CheckState {
    let rows = accounts::all(shared);
    let reconnect = rows.iter().filter(|row| row.reconnect).count();
    if rows.is_empty() {
        CheckState::Warning(CheckProblem::LinearNotConnected)
    } else if reconnect > 0 {
        CheckState::Warning(CheckProblem::LinearReconnect {
            count: u32::try_from(reconnect).unwrap_or(u32::MAX),
        })
    } else {
        CheckState::Passed
    }
}

/// An account's state as the wire says it.
const fn state_of(reconnect: bool) -> TrackerAccountState {
    if reconnect {
        TrackerAccountState::ReconnectRequired
    } else {
        TrackerAccountState::Connected
    }
}

/// The accounts a call reaches and the ones it must leave out: `named`
/// alone, or every account; one that must be connected again is left out.
fn reach(
    shared: &Shared,
    named: Option<LinearAccountId>,
) -> Result<(Vec<accounts::Row>, Vec<accounts::Row>), Failure> {
    let all = accounts::all(shared);
    if all.is_empty() {
        return Err(Failure::Integrations(
            IntegrationsFailure::LinearNotConnected,
        ));
    }
    let wanted: Vec<accounts::Row> = match named {
        Some(account) => {
            let row =
                all.into_iter()
                    .find(|row| row.id == account)
                    .ok_or(Failure::Integrations(
                        IntegrationsFailure::UnknownLinearAccount { account },
                    ))?;
            vec![row]
        }
        None => all,
    };
    Ok(wanted.into_iter().partition(|row| !row.reconnect))
}

/// Converts the seam's merged `result` into Linear's unchanged wire answer.
fn list_response(result: super::tracker::Merged) -> Response {
    Response::Integrations(IntegrationsResponse::Issues {
        issues: result.rows,
        narrowed: result.notices,
    })
}

/// Applies `account` to `filter`, preserving the legacy nested selector otherwise.
/// Returns the seam's issue filter.
fn selected_filter(
    filter: ensemblr_protocol::TrackerFilter,
    account: Option<TrackerAccountRef>,
) -> super::tracker::IssueFilter {
    let legacy: super::tracker::IssueFilter = filter.into();
    super::tracker::IssueFilter {
        account: account.or(legacy.account),
        ..legacy
    }
}

/// Resolves `account` against `shared`, refusing absent or ambiguous defaults.
/// Returns the selected account or the existing Linear lookup failure.
///
/// # Errors
/// Returns the missing or ambiguous account refusal when no unique default exists.
fn selected_account(
    shared: &Shared,
    account: Option<TrackerAccountRef>,
) -> Result<TrackerAccountRef, Failure> {
    if let Some(account) = account {
        return Ok(account);
    }
    if accounts::all(shared).is_empty() {
        let rows = super::kaneo::accounts::all(shared);
        if let [row] = rows.as_slice() {
            return Ok(row.id.into());
        }
    }
    let (accounts, _) = reach(shared, None)?;
    match accounts.as_slice() {
        [account] => Ok(TrackerAccountRef::Linear(account.id)),
        [] => Err(Failure::Integrations(
            IntegrationsFailure::LinearNotConnected,
        )),
        _ => Err(Failure::Integrations(
            IntegrationsFailure::LinearAmbiguousAccount {
                accounts: accounts.iter().map(|account| account.id).collect(),
            },
        )),
    }
}

/// Returns the Linear id held by the phase-29 `account` selector.
///
/// # Errors
/// Returns Unsupported for a Kaneo account.
fn linear_account(account: TrackerAccountRef) -> Result<LinearAccountId, Failure> {
    match account {
        TrackerAccountRef::Linear(account) => Ok(account),
        TrackerAccountRef::Kaneo(_) => Err(Failure::Unsupported),
    }
}
