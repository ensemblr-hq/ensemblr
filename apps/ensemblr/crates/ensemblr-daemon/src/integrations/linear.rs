//! Builder B: Linear in the daemon (plan §2.5). Accounts are this
//! Machine's, one per organization; their tokens are in the keyring
//! (`local::keys`), their identities in `linear_accounts`. The cache is
//! `linear_issues`, synced by scope when something asks (ADR 0108). Reads
//! merge every account and narrow on failures; a write goes to exactly
//! one account and an ambiguous one is refused. B also brings the control
//! port's real backend (`control::ops::workspace::linear`'s `Backend`, its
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
//! `reads` (the Linear view's requests), `assets` (the images), `port`
//! (the control layer's backend), `close_out`, `directive`.

mod accounts;
pub(crate) mod assets;
mod cache;
mod call;
mod close_out;
mod comments;
mod directive;
pub(crate) mod port;
mod problem;
mod reads;
mod relay;
mod script;
mod sign_in;
mod sync;
#[cfg(test)]
mod tests;
mod tokens;
pub(crate) mod work_on_issue;

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use ensemblr_core::Tracker;
use ensemblr_core::integrations::{
    LinearAccountId, LinearIssueId, LinearIssueRef, SignInId, TeamRef, TrackerIssue,
};
use ensemblr_core::setup::{CheckProblem, CheckState};
use ensemblr_protocol::{
    AccountFailure, Failure, IntegrationsFailure, IntegrationsRequest, IntegrationsResponse,
    LinearAccountInfo, LinearAccountState, LinearProblem, LinearScope, Response, SourceFreshness,
    SourceProblem, TrackerSource,
};
use tokio::sync::{Mutex as AsyncMutex, RwLock, Semaphore, watch};

pub(crate) use self::close_out::Closer;
pub(crate) use self::directive::directive;
use crate::shared::Shared;
use crate::state;

/// Linear's state: the sign-ins in flight, the short account-install gate,
/// each account's token lock and call lane, the syncs in flight and when
/// each scope last synced.
#[derive(Debug, Default)]
pub(crate) struct Linear {
    sign_ins: Mutex<HashMap<SignInId, sign_in::Attempt>>,
    /// Callbacks this Environment holds for another's relayed sign-in.
    callbacks: Mutex<HashMap<ensemblr_core::CallbackId, relay::Bound>>,
    connecting: tokio::sync::Mutex<()>,
    /// Serializes reopening or creating a Workspace from Linear's custom script.
    opening: tokio::sync::Mutex<()>,
    credentials: Mutex<HashMap<LinearAccountId, Arc<RwLock<()>>>>,
    refreshing: Mutex<HashMap<LinearAccountId, Arc<tokio::sync::Mutex<()>>>>,
    lanes: Mutex<HashMap<LinearAccountId, Arc<Semaphore>>>,
    syncs: Mutex<HashMap<sync::Key, watch::Receiver<Option<sync::Outcome>>>>,
    synced: Mutex<HashMap<sync::Key, Option<Instant>>>,
    deltas: Mutex<HashMap<LinearAccountId, Arc<AsyncMutex<sync::DeltaState>>>>,
    limited: Mutex<HashMap<LinearAccountId, i64>>,
    narrowed: Mutex<HashSet<(LinearAccountId, LinearProblem)>>,
}

/// A Linear issue as a new Workspace takes it: its `Source::Issue`'s
/// tracker, title and page, and its team for `[linear] teams`.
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
}

/// Runs Linear's `request` on `shared` and returns its response or typed refusal.
///
/// # Errors
///
/// The [`Failure`] the delegated Linear operation returns, or
/// `Failure::Unsupported` for a request that isn't Linear's.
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
        R::LinearScript => Ok(Response::Integrations(IntegrationsResponse::LinearScript {
            state: script::read(&shared.config.harness_homes.home)?,
        })),
        R::SetUpLinearScript { replace } => {
            Ok(Response::Integrations(IntegrationsResponse::LinearScript {
                state: script::write(&shared.config.harness_homes.home, replace)?,
            }))
        }
        R::LinearSignIn { relay: None } => sign_in::start(shared),
        request @ (R::LinearSignIn { relay: Some(_) }
        | R::FinishLinearSignIn { .. }
        | R::BindLinearCallback
        | R::AwaitLinearCallback { .. }
        | R::CancelLinearCallback { .. }) => relay::handle(shared, request).await,
        R::AwaitLinearSignIn { attempt } => sign_in::wait(shared, attempt).await,
        R::CancelLinearSignIn { attempt } => sign_in::cancel(shared, attempt),
        R::LinearSignOut { account } => sign_in::sign_out(shared, account).await,
        request @ (R::LinearIssues { .. }
        | R::LinearIssuesCached { .. }
        | R::LinearSearch { .. }
        | R::LinearIssue { .. }
        | R::LinearMetadata { .. }
        | R::LinearUpdateIssue { .. }
        | R::LinearAsset { .. }) => read(shared, request).await,
        _ => Err(Failure::Unsupported),
    }
}

/// Answers a request that reads or changes Linear's issues and assets.
///
/// # Arguments
///
/// * `shared` - the daemon's state.
/// * `request` - one of the issue, search, metadata, update and asset
///   requests.
///
/// # Errors
///
/// The [`Failure`] of the read, or [`Failure::Unsupported`] for any other
/// request.
async fn read(shared: &Arc<Shared>, request: IntegrationsRequest) -> Result<Response, Failure> {
    use IntegrationsRequest as R;
    match request {
        R::LinearIssues {
            filter,
            force,
            quiet,
        } => reads::issues(shared, &filter, Some(force), quiet).await,
        R::LinearIssuesCached { filter } => reads::issues(shared, &filter, None, true).await,
        R::LinearSearch {
            term,
            account,
            team,
            started,
        } => reads::search(shared, &term, account, team.as_ref(), started).await,
        R::LinearIssue { account, issue } => {
            reads::issue(shared, account, &issue).await.map(|detail| {
                Response::Integrations(IntegrationsResponse::LinearIssue {
                    detail: Box::new(detail),
                })
            })
        }
        R::LinearMetadata { account, force } => reads::metadata(shared, account, force).await,
        R::LinearUpdateIssue {
            account,
            issue,
            patch,
        } => reads::update(shared, account, &issue, &patch).await,
        R::LinearAsset { account, url } => assets::fetch(shared, account, &url).await,
        _ => Err(Failure::Unsupported),
    }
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
    let accounts = accounts::all(shared);
    if accounts.is_empty() {
        return Err(Failure::Integrations(
            IntegrationsFailure::LinearNotConnected,
        ));
    }
    let row = accounts
        .into_iter()
        .find(|row| row.id == account)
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
    })
}

/// The unstarted issues of every connected account, from the cache, each
/// with its team and organization; `takers` empty, as C fills them.
pub(crate) fn backlog(shared: &Shared) -> Vec<TrackerIssue> {
    let connected: Vec<accounts::Row> = accounts::all(shared)
        .into_iter()
        .filter(|row| !row.reconnect)
        .collect();
    cache::rows(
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
            let failure = if row.reconnect {
                Some(LinearProblem::ReconnectRequired)
            } else {
                failure.and_then(|failure| serde_json::from_str(&failure).ok())
            };
            SourceFreshness {
                source: TrackerSource::Linear { account: row.id },
                fetched_at,
                refreshing: running.contains(&(row.id, LinearScope::Unstarted)),
                failure: failure.map(|linear| SourceProblem::Linear { linear }),
                failure_since,
            }
        })
        .collect()
}

/// Refreshes each connected account's Unstarted scope and returns its
/// freshness. `force` requests a full sync even if that scope is fresh.
pub(crate) async fn refresh(shared: &Arc<Shared>, force: bool) -> Vec<SourceFreshness> {
    let connected: Vec<LinearAccountId> = accounts::all(shared)
        .into_iter()
        .filter(|row| !row.reconnect)
        .map(|row| row.id)
        .collect();
    sync::each(shared, &connected, LinearScope::Unstarted, force).await;
    freshness(shared)
}

/// Tells the Backlog and Integrations followers about a cache change or a
/// successful write to `written` through Ensemblr.
fn changed(shared: &Arc<Shared>, written: Option<&LinearIssueId>) {
    super::trackers::changed(shared);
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
        changed |= previous.insert((failure.account, failure.problem));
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
const fn state_of(reconnect: bool) -> LinearAccountState {
    if reconnect {
        LinearAccountState::ReconnectRequired
    } else {
        LinearAccountState::Connected
    }
}

/// Now, in ms since the epoch.
fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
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
