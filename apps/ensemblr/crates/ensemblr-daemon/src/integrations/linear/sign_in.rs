//! Signing in and out (plan §2.5 Sign-in). `LinearSignIn` binds the
//! callback on the first free port, answers the authorize URL (the app
//! opens it; the daemon never starts a browser), and `AwaitLinearSignIn`
//! waits for the browser, at most five minutes, then exchanges the code,
//! reads who and where, and keeps the account: one per organization, so
//! connecting one again replaces its tokens. Signing out revokes the token
//! with Linear and forgets the account, its tokens and its cached issues.

use std::sync::Arc;
use std::time::{Duration, Instant};

use ensemblr_core::integrations::{LinearAccountId, LinearOrganizationId, SignInId};
use ensemblr_core::setup::CheckId;
use ensemblr_linear::callback::{Callback, CallbackError};
use ensemblr_linear::model::Viewer;
use ensemblr_linear::pkce::{self, Pkce};
use ensemblr_linear::{Endpoints, LinearError, Token, client, oauth, queries};
use ensemblr_protocol::{
    Failure, IntegrationsFailure, IntegrationsNotice, IntegrationsResponse, IssueScope, Response,
};
use tokio::sync::oneshot;
use zeroize::Zeroizing;

use super::accounts::{self, Row};
use super::{call, sync, tokens};
use crate::integrations::{feed, local::keys};
use crate::shared::Shared;
use crate::state::lock;

/// How long a sign-in waits for the browser.
const TIMEOUT: Duration = Duration::from_mins(5);

/// A sign-in in flight.
#[derive(Debug)]
pub(crate) struct Attempt {
    /// Taken by the one wait.
    callback: Option<Callback>,
    /// What stops the wait.
    cancel: Option<oneshot::Sender<()>>,
    canceled: Option<oneshot::Receiver<()>>,
    pkce: Pkce,
    started: Instant,
    /// Set for an attempt another Environment's callback finishes (ADR
    /// 0193): the redirect it was started with and the `state` to expect.
    relayed: Option<Relayed>,
}

/// What a relayed attempt checks its code against.
#[derive(Debug)]
struct Relayed {
    redirect_uri: String,
    state: String,
}

fn failure(failure: IntegrationsFailure) -> Failure {
    Failure::Integrations(failure)
}

/// What every sign-in needs before it starts: the client id, a usable
/// keyring, the endpoints, a `state` and a PKCE pair.
fn prepare(shared: &Arc<Shared>) -> Result<(String, Endpoints, String, Pkce), Failure> {
    let client_id =
        super::client_id(shared).ok_or(failure(IntegrationsFailure::LinearClientIdMissing))?;
    if let ensemblr_protocol::KeyringState::Unavailable { problem } =
        shared.integrations.keyring.state()
    {
        return Err(failure(IntegrationsFailure::KeyringUnavailable {
            keyring: problem,
        }));
    }
    let endpoints =
        call::endpoints(shared).map_err(|_| failure(IntegrationsFailure::LinearClientIdMissing))?;
    let (Ok(state), Ok(pkce)) = (pkce::random(24), Pkce::new()) else {
        return Err(Failure::Internal);
    };
    lock(&shared.integrations.linear.sign_ins)
        .retain(|_, attempt| attempt.started.elapsed() < TIMEOUT);
    Ok((client_id, endpoints, state, pkce))
}

/// `LinearSignIn` → `SignInStarted { attempt, url }`.
pub(super) fn start(shared: &Arc<Shared>) -> Result<Response, Failure> {
    let (client_id, endpoints, state, pkce) = prepare(shared)?;
    let callback = Callback::bind(&endpoints.callback_ports, state.clone(), TIMEOUT)
        .map_err(|_| failure(IntegrationsFailure::LinearSignInPortsBusy))?;
    let url = oauth::authorize_url(
        &endpoints,
        &client_id,
        &callback.redirect_uri(),
        &pkce.challenge,
        &state,
    );
    let attempt = SignInId::from_uuid(uuid::Uuid::now_v7());
    let (cancel, canceled) = oneshot::channel();
    lock(&shared.integrations.linear.sign_ins).insert(
        attempt,
        Attempt {
            callback: Some(callback),
            cancel: Some(cancel),
            canceled: Some(canceled),
            pkce,
            started: Instant::now(),
            relayed: None,
        },
    );
    tracing::info!(%attempt, "a Linear sign-in started");
    Ok(Response::Integrations(
        IntegrationsResponse::SignInStarted { attempt, url },
    ))
}

/// `LinearSignIn { relay }` → `SignInStarted`: the sign-in binds nothing; the
/// authorize URL sends Linear to the app's callback, `relay.redirect_uri`,
/// which must be a loopback address on one of this Environment's callback
/// ports. The PKCE verifier stays here.
pub(super) fn start_relayed(
    shared: &Arc<Shared>,
    relay: ensemblr_protocol::LinearRelay,
) -> Result<Response, Failure> {
    let (client_id, endpoints, _own_state, pkce) = prepare(shared)?;
    if relay.state.is_empty() || !relayable(&relay.redirect_uri, &endpoints.callback_ports) {
        return Err(Failure::InvalidRequest {
            field: "relay".to_owned(),
        });
    }
    let url = oauth::authorize_url(
        &endpoints,
        &client_id,
        &relay.redirect_uri,
        &pkce.challenge,
        &relay.state,
    );
    let attempt = SignInId::from_uuid(uuid::Uuid::now_v7());
    lock(&shared.integrations.linear.sign_ins).insert(
        attempt,
        Attempt {
            callback: None,
            cancel: None,
            canceled: None,
            pkce,
            started: Instant::now(),
            relayed: Some(Relayed {
                redirect_uri: relay.redirect_uri,
                state: relay.state,
            }),
        },
    );
    tracing::info!(%attempt, "a relayed Linear sign-in started");
    Ok(Response::Integrations(
        IntegrationsResponse::SignInStarted { attempt, url },
    ))
}

/// Whether `uri` is `http://127.0.0.1:<port>/callback` with `<port>` one of
/// `ports`.
fn relayable(uri: &str, ports: &[u16]) -> bool {
    uri.strip_prefix("http://127.0.0.1:")
        .and_then(|rest| rest.strip_suffix("/callback"))
        .and_then(|port| port.parse::<u16>().ok())
        .is_some_and(|port| ports.contains(&port))
}

/// `FinishLinearSignIn` → `LinearSignedIn`: the code the app's callback
/// caught, for a relayed attempt. The `state` is compared in constant time;
/// the attempt is used up whatever the answer.
pub(super) async fn finish_relayed(
    shared: &Arc<Shared>,
    attempt: SignInId,
    code: &ensemblr_protocol::SecretValue,
    state: &str,
) -> Result<Response, Failure> {
    let held = lock(&shared.integrations.linear.sign_ins).remove(&attempt);
    let Some((relayed, pkce, started)) = held.and_then(|held| {
        let Attempt {
            pkce,
            started,
            relayed,
            ..
        } = held;
        relayed.map(|relayed| (relayed, pkce, started))
    }) else {
        return Err(failure(IntegrationsFailure::UnknownSignIn { attempt }));
    };
    if started.elapsed() >= TIMEOUT {
        return Err(failure(IntegrationsFailure::LinearSignInTimedOut));
    }
    if !same(relayed.state.as_bytes(), state.as_bytes()) {
        return Err(failure(IntegrationsFailure::LinearSignInDenied));
    }
    let verifier = Zeroizing::new(pkce.verifier.clone());
    finish(shared, code.expose(), &relayed.redirect_uri, &verifier).await
}

/// Whether two byte strings are equal, taking as long for any pair of the
/// same length.
fn same(one: &[u8], two: &[u8]) -> bool {
    one.len() == two.len()
        && one
            .iter()
            .zip(two)
            .fold(0_u8, |different, (a, b)| different | (a ^ b))
            == 0
}

/// `CancelLinearSignIn` → `Done`; its wait fails with
/// `linear_sign_in_canceled`.
pub(super) fn cancel(shared: &Shared, attempt: SignInId) -> Result<Response, Failure> {
    let mut sign_ins = lock(&shared.integrations.linear.sign_ins);
    let Some(held) = sign_ins.get_mut(&attempt) else {
        return Err(failure(IntegrationsFailure::UnknownSignIn { attempt }));
    };
    if let Some(cancel) = held.cancel.take() {
        // The wait may have ended already; nothing waits for this then.
        let _gone = cancel.send(());
    }
    if held.callback.is_some() {
        // Nobody waits on it yet: it ends here.
        sign_ins.remove(&attempt);
    }
    Ok(Response::Done)
}

/// `AwaitLinearSignIn` → `LinearSignedIn { account }`.
pub(super) async fn wait(shared: &Arc<Shared>, attempt: SignInId) -> Result<Response, Failure> {
    let (callback, canceled, verifier) = {
        let mut sign_ins = lock(&shared.integrations.linear.sign_ins);
        let held = sign_ins
            .get_mut(&attempt)
            .filter(|held| held.callback.is_some())
            .ok_or(failure(IntegrationsFailure::UnknownSignIn { attempt }))?;
        match (held.callback.take(), held.canceled.take()) {
            (Some(callback), Some(canceled)) => (
                callback,
                canceled,
                Zeroizing::new(held.pkce.verifier.clone()),
            ),
            _ => return Err(failure(IntegrationsFailure::UnknownSignIn { attempt })),
        }
    };
    let redirect_uri = callback.redirect_uri();
    let came = tokio::select! {
        code = callback.code() => Some(code),
        _ = canceled => None,
    };
    lock(&shared.integrations.linear.sign_ins).remove(&attempt);
    let code = match came {
        Some(Ok(code)) => code,
        Some(Err(CallbackError::TimedOut)) => {
            return Err(failure(IntegrationsFailure::LinearSignInTimedOut));
        }
        Some(Err(CallbackError::Denied | CallbackError::PortsBusy)) => {
            return Err(failure(IntegrationsFailure::LinearSignInDenied));
        }
        None => return Err(failure(IntegrationsFailure::LinearSignInCanceled)),
    };
    finish(shared, &code, &redirect_uri, &verifier).await
}

/// The code's exchange, who signed in where, and the account kept.
async fn finish(
    shared: &Arc<Shared>,
    code: &str,
    redirect_uri: &str,
    verifier: &str,
) -> Result<Response, Failure> {
    let endpoints =
        call::endpoints(shared).map_err(|_| failure(IntegrationsFailure::LinearClientIdMissing))?;
    let client_id =
        super::client_id(shared).ok_or(failure(IntegrationsFailure::LinearClientIdMissing))?;
    let refused = |error: LinearError| {
        failure(match error {
            LinearError::InvalidGrant | LinearError::Denied | LinearError::Forbidden => {
                IntegrationsFailure::LinearSignInDenied
            }
            LinearError::RateLimited { reset_at_ms } => {
                IntegrationsFailure::LinearRateLimited { reset_at_ms }
            }
            _ => IntegrationsFailure::LinearUnreachable,
        })
    };
    let tokens = oauth::exchange(&endpoints, &client_id, code, redirect_uri, verifier)
        .await
        .map_err(refused)?;
    let viewer: Viewer = client::run(
        &endpoints,
        &tokens.access,
        queries::VIEWER,
        serde_json::json!({}),
    )
    .await
    .map_err(refused)?;
    install(shared, viewer, &tokens, &client_id).await
}

/// Installs `viewer` in `shared` with `tokens` issued to `client_id`, then
/// warms its cache. Returns the signed-in account.
/// # Errors
/// Returns keyring or storage failures.
async fn install(
    shared: &Arc<Shared>,
    viewer: Viewer,
    tokens: &oauth::Tokens,
    client_id: &str,
) -> Result<Response, Failure> {
    let _connecting = shared.integrations.linear.connecting.lock().await;
    let organization = LinearOrganizationId::new(viewer.organization.id);
    let previous = accounts::by_organization(shared, &organization);
    let account = previous.as_ref().map_or_else(
        || LinearAccountId::from_uuid(uuid::Uuid::now_v7()),
        |row| row.id,
    );
    let _credentials = accounts::credentials(shared, account).write_owned().await;
    let row = Row {
        id: account,
        organization,
        organization_name: viewer.organization.name,
        url_key: viewer.organization.url_key,
        viewer_id: viewer.viewer.id,
        viewer_name: viewer.viewer.name,
        access_expires_at: tokens::expires_at(tokens),
        reconnect: false,
        waiting: false,
        client_id: Some(client_id.to_owned()),
    };
    let replacing_viewer = previous
        .as_ref()
        .is_some_and(|previous| previous.viewer_id != row.viewer_id);
    if replacing_viewer {
        accounts::prepare_replacement(shared, account).map_err(|error| {
            tracing::warn!(%error, "couldn't clear the previous Issues viewer's cache");
            Failure::Internal
        })?;
        sync::forget(shared, account);
        changed(shared);
        if tokens.refresh.is_none() {
            shared
                .integrations
                .keyring
                .delete(&keys::linear_refresh(account))
                .await?;
        }
    }
    let turn = shared.fleet.items.lock().await;
    let fleet = crate::fleet::items::me(shared);
    if let Err(problem) = tokens::keep_pair(shared, account, tokens).await {
        tracing::warn!(?problem, "couldn't install a Linear account's tokens");
        if previous.is_none() {
            forget_keys(shared, account).await;
        }
        let keyring = match shared.integrations.keyring.state() {
            ensemblr_protocol::KeyringState::Unavailable { problem } => problem,
            _ => ensemblr_protocol::KeyringProblem::NoKeyring,
        };
        return Err(failure(IntegrationsFailure::KeyringUnavailable { keyring }));
    }
    let saved = shared
        .state
        .store()
        .local(|sql| {
            accounts::save(sql, &row)?;
            crate::fleet::items::Change {
                key: ensemblr_core::fleet::sync::ItemKey::Linear {
                    organization: row.organization.as_str().to_owned(),
                },
                me: fleet,
                deleted: false,
                existing: previous.is_some(),
                fresh: row.access_expires_at,
            }
            .record(sql, Some(&account.to_string()))
        })
        .map(|()| account);
    let account = match saved {
        Ok(account) => account,
        Err(error) => {
            if previous.is_none() {
                forget_keys(shared, account).await;
            }
            tracing::warn!(%error, "couldn't keep a Linear account");
            return Err(Failure::Internal);
        }
    };
    drop(turn);
    crate::fleet::share_soon(shared);
    tracing::info!(%account, "a Linear account is connected");
    changed(shared);
    let warming = Arc::clone(shared);
    let task = tokio::spawn(async move {
        if let Err(problem) = super::reads::load_metadata(&warming, account).await {
            tracing::debug!(?problem, "couldn't read a new Linear account's tables");
        }
        let _ = sync::sync(&warming, account, IssueScope::Unstarted).await;
    });
    shared.state.keep_task(task.abort_handle());
    let info = accounts::get(shared, account)
        .map(|row| row.info())
        .ok_or(Failure::Internal)?;
    Ok(Response::Integrations(
        IntegrationsResponse::LinearSignedIn { account: info },
    ))
}

/// Removes provisional keys for `account` if its initial install failed.
async fn forget_keys(shared: &Shared, account: LinearAccountId) {
    if let Err(error) = shared
        .integrations
        .keyring
        .delete_prefix(&keys::linear_all(account))
        .await
    {
        tracing::warn!(%error, "couldn't remove a failed Linear account install's tokens");
    }
}

/// An account came or went: the feed, the Backlog and the setup check
/// hear of it.
fn changed(shared: &Arc<Shared>) {
    feed::changed(shared);
    super::changed(shared, None);
    if let Err(failure) = crate::setup::recheck(shared, Some(vec![CheckId::Linear])) {
        tracing::debug!(%failure, "couldn't check Linear again");
    }
}

/// Signs `account` out of `shared`, revoking its token and forgetting the account.
/// Returns integrations info, with a notice if Linear did not confirm revocation.
/// # Errors
/// Returns an unknown account, keyring or storage failure.
pub(super) async fn sign_out(
    shared: &Arc<Shared>,
    account: LinearAccountId,
) -> Result<Response, Failure> {
    let _connecting = shared.integrations.linear.connecting.lock().await;
    let existing = accounts::get(shared, account);
    if existing.is_none() {
        return Err(failure(IntegrationsFailure::UnknownLinearAccount {
            account,
        }));
    }
    let _credentials = accounts::credentials(shared, account).write_owned().await;
    let access = shared
        .integrations
        .keyring
        .get(&keys::linear_access(account))
        .await
        .ok()
        .flatten()
        .and_then(|secret| secret.as_str().map(|token| Token::new(token.to_owned())));
    let revoked = match (access, call::endpoints(shared)) {
        (Some(token), Ok(endpoints)) => oauth::revoke(&endpoints, &token).await.is_ok(),
        _ => false,
    };
    if !revoked {
        feed::notice(shared, None, IntegrationsNotice::LinearRevokeFailed);
    }
    let turn = shared.fleet.items.lock().await;
    let existing = existing.ok_or(Failure::Internal)?;
    shared
        .integrations
        .keyring
        .delete_prefix_and_commit(&keys::linear_all(account), || {
            shared
                .state
                .store()
                .local(|sql| {
                    accounts::delete_rows(sql, account)?;
                    crate::fleet::items::Change {
                        key: ensemblr_core::fleet::sync::ItemKey::Linear {
                            organization: existing.organization.as_str().to_owned(),
                        },
                        me: crate::fleet::items::me(shared),
                        deleted: true,
                        existing: true,
                        fresh: 0,
                    }
                    .record(sql, None)
                })
                .map_err(|_| Failure::Internal)
        })
        .await?;
    drop(turn);
    crate::fleet::share_soon(shared);
    sync::forget(shared, account);
    tracing::info!(%account, revoked, "a Linear account is disconnected");
    changed(shared);
    Ok(feed::overview(shared))
}
