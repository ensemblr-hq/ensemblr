//! Browser sign-in with a verifier held only by the signing-in Environment.
use std::sync::Arc;
use std::time::Duration;
use tokio::time::Instant;

use ensemblr_core::integrations::SignInId;

use ensemblr_kaneo::callback::{Callback, CallbackError};

use ensemblr_kaneo::pkce::{self, Pkce};
use ensemblr_kaneo::{Endpoints, oauth};
use ensemblr_protocol::{Failure, IntegrationsFailure, IntegrationsResponse, Response};
use tokio::sync::oneshot;
use zeroize::Zeroizing;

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
    stopped: bool,
    /// Set for an attempt another Environment's callback finishes (ADR
    /// 0193): the redirect it was started with and the `state` to expect.
    relayed: Option<Relayed>,
    endpoints: Endpoints,
    client_id: String,
}

/// What a relayed attempt checks its code against.
#[derive(Debug)]
struct Relayed {
    redirect_uri: String,
    state: String,
}

/// Wraps an integration failure for the caller.
fn failure(failure: IntegrationsFailure) -> Failure {
    Failure::Integrations(failure)
}

/// Validates the keyring and `address`/`api_address` in `shared`, registering a public client for `redirect`; returns its endpoints and client id.
/// # Errors
/// Returns typed sign-in, callback or service failures.
async fn prepare(
    shared: &Arc<Shared>,
    address: &str,
    api_address: Option<&str>,
    redirect: &str,
) -> Result<(Endpoints, String), Failure> {
    if let ensemblr_protocol::KeyringState::Unavailable { problem } =
        shared.integrations.keyring.state()
    {
        return Err(failure(IntegrationsFailure::KeyringUnavailable {
            keyring: problem,
        }));
    }
    let endpoints = if address.is_empty() && api_address.is_none() {
        shared.config.integrations.kaneo.clone()
    } else {
        Endpoints::new(address, api_address).map_err(|e| super::problem::failure(&e))?
    };
    let registration = oauth::register(&endpoints, redirect)
        .await
        .map_err(|e| super::problem::failure(&e))?;
    Ok((endpoints, registration.client_id))
}

/// Starts a browser attempt in `shared` at `address` and optional `api_address`, returning its id and authorize URL.
/// # Errors
/// Returns typed sign-in, callback or service failures.
pub(super) async fn start(
    shared: &Arc<Shared>,
    address: &str,
    api_address: Option<&str>,
) -> Result<Response, Failure> {
    lock(&shared.integrations.kaneo.sign_ins)
        .retain(|_, attempt| attempt.started.elapsed() < TIMEOUT);
    let state = pkce::random(24).map_err(|_| Failure::Internal)?;
    let pkce = Pkce::new().map_err(|_| Failure::Internal)?;
    let callback = bind(shared, state.clone()).map_err(|_| {
        refused(
            shared,
            ensemblr_protocol::IntegrationsNotice::KaneoPortsBusy,
        )
    })?;
    let (endpoints, client_id) =
        prepare(shared, address, api_address, &callback.redirect_uri()).await?;
    let url = oauth::authorize_url(
        &endpoints,
        &client_id,
        &callback.redirect_uri(),
        &pkce.challenge,
        &state,
    );
    let attempt = SignInId::from_uuid(uuid::Uuid::now_v7());
    let (cancel, canceled) = oneshot::channel();
    lock(&shared.integrations.kaneo.sign_ins).insert(
        attempt,
        Attempt {
            callback: Some(callback),
            cancel: Some(cancel),
            canceled: Some(canceled),
            pkce,
            started: Instant::now(),
            stopped: false,
            relayed: None,
            endpoints,
            client_id,
        },
    );
    tracing::info!(%attempt, "a Kaneo sign-in started");
    Ok(Response::Integrations(
        IntegrationsResponse::SignInStarted { attempt, url },
    ))
}

/// `KaneoSignIn { relay }` → `SignInStarted`: the sign-in binds nothing; the
/// authorize URL sends Kaneo to the app's callback, `relay.redirect_uri`,
/// which must be an IPv4 loopback callback with a nonzero port. The PKCE verifier stays here.
/// # Errors
/// Returns typed sign-in, callback or service failures.
pub(super) async fn start_relayed(
    shared: &Arc<Shared>,
    relay: ensemblr_protocol::KaneoRelay,
    address: &str,
    api_address: Option<&str>,
) -> Result<Response, Failure> {
    let pkce = Pkce::new().map_err(|_| Failure::Internal)?;
    if relay.state.is_empty() || !relayable(&relay.redirect_uri) {
        return Err(Failure::InvalidRequest {
            field: "relay".to_owned(),
        });
    }
    let (endpoints, client_id) = prepare(shared, address, api_address, &relay.redirect_uri).await?;
    let url = oauth::authorize_url(
        &endpoints,
        &client_id,
        &relay.redirect_uri,
        &pkce.challenge,
        &relay.state,
    );
    let attempt = SignInId::from_uuid(uuid::Uuid::now_v7());
    lock(&shared.integrations.kaneo.sign_ins).insert(
        attempt,
        Attempt {
            callback: None,
            cancel: None,
            canceled: None,
            pkce,
            started: Instant::now(),
            stopped: false,
            endpoints,
            client_id,
            relayed: Some(Relayed {
                redirect_uri: relay.redirect_uri,
                state: relay.state,
            }),
        },
    );
    tracing::info!(%attempt, "a relayed Kaneo sign-in started");
    Ok(Response::Integrations(
        IntegrationsResponse::SignInStarted { attempt, url },
    ))
}

/// Returns whether `uri` is an IPv4 loopback callback with a nonzero port.
fn relayable(uri: &str) -> bool {
    uri.strip_prefix("http://127.0.0.1:")
        .and_then(|rest| rest.strip_suffix("/callback"))
        .and_then(|port| port.parse::<u16>().ok())
        .is_some_and(|port| port != 0)
}

/// `FinishKaneoSignIn` → `KaneoSignedIn`: the code the app's callback
/// caught, for a relayed attempt. The `state` is compared in constant time;
/// the attempt is used up whatever the answer.
/// # Errors
/// Returns typed sign-in, callback or service failures.
pub(super) async fn finish_relayed(
    shared: &Arc<Shared>,
    attempt: SignInId,
    code: &ensemblr_protocol::SecretValue,
    state: &str,
) -> Result<Response, Failure> {
    let held = lock(&shared.integrations.kaneo.sign_ins).remove(&attempt);
    if held.as_ref().is_some_and(|held| held.stopped) {
        return Err(refused(
            shared,
            ensemblr_protocol::IntegrationsNotice::KaneoSignInCanceled,
        ));
    }
    let Some((relayed, pkce, started, endpoints, client_id)) = held.and_then(|held| {
        let Attempt {
            pkce,
            started,
            relayed,
            endpoints,
            client_id,
            ..
        } = held;
        relayed.map(|relayed| (relayed, pkce, started, endpoints, client_id))
    }) else {
        return Err(failure(IntegrationsFailure::UnknownSignIn { attempt }));
    };
    if started.elapsed() >= TIMEOUT {
        return Err(refused(
            shared,
            ensemblr_protocol::IntegrationsNotice::KaneoSignInTimedOut,
        ));
    }
    if !same(relayed.state.as_bytes(), state.as_bytes()) {
        return Err(refused(
            shared,
            ensemblr_protocol::IntegrationsNotice::KaneoSignInDenied,
        ));
    }
    let verifier = Zeroizing::new(pkce.verifier.clone());
    finish(
        shared,
        &endpoints,
        &client_id,
        code.expose(),
        &relayed.redirect_uri,
        &verifier,
    )
    .await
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

/// Stops `attempt` in `shared`, freeing its listener and returning Done; its wait reports cancellation.
/// # Errors
/// Returns typed sign-in, callback or service failures.
pub(super) fn cancel(shared: &Arc<Shared>, attempt: SignInId) -> Result<Response, Failure> {
    let mut sign_ins = lock(&shared.integrations.kaneo.sign_ins);
    let Some(held) = sign_ins.get_mut(&attempt) else {
        return Err(failure(IntegrationsFailure::UnknownSignIn { attempt }));
    };
    if let Some(cancel) = held.cancel.take() {
        let _gone = cancel.send(());
    }
    held.stopped = true;
    held.callback.take();
    Ok(Response::Done)
}

/// Waits for `attempt` in `shared`, returning the installed browser-session account.
/// Completion claims the unstopped attempt under the cancellation lock before exchanging its code.
/// # Errors
/// Returns typed sign-in, callback or service failures.
pub(super) async fn wait(shared: &Arc<Shared>, attempt: SignInId) -> Result<Response, Failure> {
    let (callback, canceled, verifier, endpoints, client_id) = {
        let mut sign_ins = lock(&shared.integrations.kaneo.sign_ins);
        if sign_ins.get(&attempt).is_some_and(|held| held.stopped) {
            sign_ins.remove(&attempt);
            return Err(refused(
                shared,
                ensemblr_protocol::IntegrationsNotice::KaneoSignInCanceled,
            ));
        }
        let held = sign_ins
            .get_mut(&attempt)
            .filter(|held| held.callback.is_some())
            .ok_or(failure(IntegrationsFailure::UnknownSignIn { attempt }))?;
        match (held.callback.take(), held.canceled.take()) {
            (Some(callback), Some(canceled)) => (
                callback,
                canceled,
                Zeroizing::new(held.pkce.verifier.clone()),
                held.endpoints.clone(),
                held.client_id.clone(),
            ),
            _ => return Err(failure(IntegrationsFailure::UnknownSignIn { attempt })),
        }
    };
    let redirect_uri = callback.redirect_uri();
    let came = tokio::select! {
        code = callback.code() => Some(code),
        _ = canceled => None,
    };
    let active = lock(&shared.integrations.kaneo.sign_ins)
        .remove(&attempt)
        .is_some_and(|held| !held.stopped);
    if !active {
        return Err(refused(
            shared,
            ensemblr_protocol::IntegrationsNotice::KaneoSignInCanceled,
        ));
    }
    let code = match came {
        Some(Ok(code)) => code,
        Some(Err(CallbackError::TimedOut)) => {
            return Err(refused(
                shared,
                ensemblr_protocol::IntegrationsNotice::KaneoSignInTimedOut,
            ));
        }
        Some(Err(CallbackError::Denied | CallbackError::PortsBusy)) => {
            return Err(refused(
                shared,
                ensemblr_protocol::IntegrationsNotice::KaneoSignInDenied,
            ));
        }
        None => {
            return Err(refused(
                shared,
                ensemblr_protocol::IntegrationsNotice::KaneoSignInCanceled,
            ));
        }
    };
    finish(
        shared,
        &endpoints,
        &client_id,
        &code,
        &redirect_uri,
        &verifier,
    )
    .await
}

/// Exchanges `code` using the local `verifier`, `client_id` and `redirect_uri` at `endpoints`, installing the session in `shared`.
/// # Errors
/// Returns exchange, identity, spec, expiry or keyring failures.
async fn finish(
    shared: &Arc<Shared>,
    endpoints: &Endpoints,
    client_id: &str,
    code: &str,
    redirect_uri: &str,
    verifier: &str,
) -> Result<Response, Failure> {
    let session = oauth::exchange(endpoints, client_id, code, redirect_uri, verifier)
        .await
        .map_err(|error| match error {
            ensemblr_kaneo::KaneoError::Unauthorized => refused(
                shared,
                ensemblr_protocol::IntegrationsNotice::KaneoSignInDenied,
            ),
            other => super::problem::failure(&other),
        })?;
    let lifetime = i64::try_from(session.expires_in)
        .ok()
        .and_then(|seconds| seconds.checked_mul(1000))
        .ok_or(Failure::Internal)?;
    let expiry = chrono::Utc::now()
        .timestamp_millis()
        .checked_add(lifetime)
        .ok_or(Failure::Internal)?;
    super::connect::connect(
        shared,
        &endpoints.web,
        Some(&endpoints.api),
        ensemblr_protocol::SecretValue::new(session.access.expose().to_owned()),
        ensemblr_protocol::KaneoCredentialKind::Session,
        Some(expiry),
    )
    .await
}

/// Emits `notice` through `shared` and returns the shared tracker refusal.
pub(super) fn refused(
    shared: &Arc<Shared>,
    notice: ensemblr_protocol::IntegrationsNotice,
) -> Failure {
    tracing::info!(?notice, "Kaneo sign-in ended without a connection");
    crate::integrations::feed::notice(shared, None, notice);
    Failure::Integrations(IntegrationsFailure::Tracker {
        tracker: ensemblr_protocol::TrackerProblem::PermissionDenied,
    })
}

/// Binds a loopback listener for `state` in `shared` with Kaneo result pages.
/// # Errors
/// Returns `PortsBusy` when no callback listener can be bound.
pub(super) fn bind(shared: &Shared, state: String) -> Result<Callback, CallbackError> {
    #[cfg(test)]
    if let Some(ports) = lock(&shared.integrations.kaneo.callback_ports).as_ref() {
        return Callback::bind(ports, state, TIMEOUT);
    }
    let _ = shared;
    oauth::callback(state, TIMEOUT)
}
