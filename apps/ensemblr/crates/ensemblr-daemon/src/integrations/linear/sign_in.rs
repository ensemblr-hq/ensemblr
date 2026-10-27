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
use ensemblr_linear::{LinearError, Token, client, oauth, queries};
use ensemblr_protocol::{
    Failure, IntegrationsFailure, IntegrationsNotice, IntegrationsResponse, LinearScope, Response,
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
}

fn failure(failure: IntegrationsFailure) -> Failure {
    Failure::Integrations(failure)
}

/// `LinearSignIn` → `SignInStarted { attempt, url }`.
pub(super) fn start(shared: &Arc<Shared>) -> Result<Response, Failure> {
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
        },
    );
    tracing::info!(%attempt, "a Linear sign-in started");
    Ok(Response::Integrations(
        IntegrationsResponse::SignInStarted { attempt, url },
    ))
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
    // Two browser callbacks may select the same organization at once. Keep
    // choosing its local id and installing its tokens as one operation so
    // the later sign-in replaces the first instead of leaving orphan keys.
    let _connecting = shared.integrations.linear.connecting.lock().await;
    let organization = LinearOrganizationId::new(viewer.organization.id);
    let previous = accounts::by_organization(shared, &organization);
    let account = previous.as_ref().map_or_else(
        || LinearAccountId::from_uuid(uuid::Uuid::now_v7()),
        |row| row.id,
    );
    let row = Row {
        id: account,
        organization,
        organization_name: viewer.organization.name,
        url_key: viewer.organization.url_key,
        viewer_id: viewer.viewer.id,
        viewer_name: viewer.viewer.name,
        access_expires_at: tokens::expires_at(&tokens),
        reconnect: false,
    };
    if tokens::keep(shared, account, &tokens).await.is_err() {
        // A new account must not leave partial secrets. An existing one
        // keeps its row and cache; a rotated refresh token may already be
        // the only credential that remains valid.
        if previous.is_none() {
            let _forgotten = shared
                .integrations
                .keyring
                .delete_prefix(&keys::linear_all(account))
                .await;
        }
        let keyring = match shared.integrations.keyring.state() {
            ensemblr_protocol::KeyringState::Unavailable { problem } => problem,
            _ => ensemblr_protocol::KeyringProblem::NoKeyring,
        };
        return Err(failure(IntegrationsFailure::KeyringUnavailable { keyring }));
    }
    let account = match accounts::upsert(shared, &row) {
        Ok(account) => account,
        Err(error) => {
            if previous.is_none() {
                let _forgotten = shared
                    .integrations
                    .keyring
                    .delete_prefix(&keys::linear_all(account))
                    .await;
            }
            tracing::warn!(%error, "couldn't keep a Linear account");
            return Err(Failure::Internal);
        }
    };
    tracing::info!(%account, "a Linear account is connected");
    changed(shared);
    let warming = Arc::clone(shared);
    let task = tokio::spawn(async move {
        if let Err(problem) = super::reads::load_metadata(&warming, account).await {
            tracing::debug!(?problem, "couldn't read a new Linear account's tables");
        }
        let synced = sync::sync(&warming, account, LinearScope::Unstarted).await;
        if synced == Ok(true) {
            crate::integrations::trackers::changed(&warming);
        }
    });
    shared.state.keep_task(task.abort_handle());
    let info = accounts::get(shared, account)
        .map(|row| row.info())
        .ok_or(Failure::Internal)?;
    Ok(Response::Integrations(
        IntegrationsResponse::LinearSignedIn { account: info },
    ))
}

/// An account came or went: the feed, the Backlog and the setup check
/// hear of it.
fn changed(shared: &Arc<Shared>) {
    feed::changed(shared);
    crate::integrations::trackers::changed(shared);
    if let Err(failure) = crate::setup::recheck(shared, Some(vec![CheckId::Linear])) {
        tracing::debug!(%failure, "couldn't check Linear again");
    }
}

/// `LinearSignOut` → `Integrations(Info)`: the token revoked with Linear
/// (a notice if Linear doesn't confirm it), then the account forgotten.
pub(super) async fn sign_out(
    shared: &Arc<Shared>,
    account: LinearAccountId,
) -> Result<Response, Failure> {
    if accounts::get(shared, account).is_none() {
        return Err(failure(IntegrationsFailure::UnknownLinearAccount {
            account,
        }));
    }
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
    shared
        .integrations
        .keyring
        .delete_prefix(&keys::linear_all(account))
        .await
        .inspect_err(|failure| {
            tracing::warn!(%failure, "couldn't forget a Linear account's tokens");
        })?;
    accounts::delete(shared, account).map_err(|error| {
        tracing::warn!(%error, "couldn't forget a Linear account");
        Failure::Internal
    })?;
    tracing::info!(%account, revoked, "a Linear account is disconnected");
    changed(shared);
    Ok(feed::overview(shared))
}
