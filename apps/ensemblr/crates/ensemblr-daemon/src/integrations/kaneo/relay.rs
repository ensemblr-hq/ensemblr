//! Loopback relay that carries a code, never the PKCE verifier.
use std::sync::Arc;
use std::time::Duration;
use tokio::time::Instant;

use ensemblr_core::CallbackId;
use ensemblr_kaneo::callback::{Callback, CallbackError};
use ensemblr_protocol::{
    Failure, IntegrationsFailure, IntegrationsRequest, IntegrationsResponse, Response, SecretValue,
};
use tokio::sync::oneshot;

use super::sign_in;
use crate::shared::Shared;
use crate::state::lock;

/// How long a callback waits for the browser.
const TIMEOUT: Duration = Duration::from_mins(5);

/// A callback bound for another Environment's sign-in.
#[derive(Debug)]
pub(super) struct Bound {
    /// Taken by the one wait.
    callback: Option<Callback>,
    cancel: Option<oneshot::Sender<()>>,
    canceled: Option<oneshot::Receiver<()>>,
    started: Instant,
    stopped: bool,
}

/// Returns the refusal for an unknown callback.
fn unknown() -> Failure {
    Failure::InvalidRequest {
        field: "callback".to_owned(),
    }
}

/// Handles relayed sign-in `request` against `shared`, returning its callback or account response.
/// # Errors
/// Returns callback, cancellation or sign-in failures.
pub(super) async fn handle(
    shared: &Arc<Shared>,
    request: IntegrationsRequest,
) -> Result<Response, Failure> {
    match request {
        IntegrationsRequest::FinishKaneoSignIn {
            attempt,
            code,
            state,
        } => sign_in::finish_relayed(shared, attempt, &code, &state).await,
        IntegrationsRequest::BindKaneoCallback => bind(shared),
        IntegrationsRequest::AwaitKaneoCallback { callback } => wait(shared, callback).await,
        IntegrationsRequest::CancelKaneoCallback { callback } => cancel(shared, callback),
        _ => Err(Failure::Unsupported),
    }
}

/// `BindKaneoCallback` → `KaneoCallbackBound`: binds Kaneo's loopback
/// callback exactly as this Environment's own sign-in does, and keeps it
/// until it is awaited, canceled or five minutes old.
/// # Errors
/// Returns callback, cancellation or sign-in failures.
fn bind(shared: &Arc<Shared>) -> Result<Response, Failure> {
    let state = ensemblr_kaneo::pkce::random(24).map_err(|_| Failure::Internal)?;
    lock(&shared.integrations.kaneo.callbacks).retain(|_, bound| bound.started.elapsed() < TIMEOUT);
    let callback = sign_in::bind(shared, state.clone()).map_err(|_| {
        refused(
            shared,
            ensemblr_protocol::IntegrationsNotice::KaneoPortsBusy,
        )
    })?;
    let redirect_uri = callback.redirect_uri();
    let id = CallbackId::from_uuid(uuid::Uuid::now_v7());
    let (cancel, canceled) = oneshot::channel();
    lock(&shared.integrations.kaneo.callbacks).insert(
        id,
        Bound {
            callback: Some(callback),
            cancel: Some(cancel),
            canceled: Some(canceled),
            started: Instant::now(),
            stopped: false,
        },
    );
    Ok(Response::Integrations(
        IntegrationsResponse::KaneoCallbackBound {
            callback: id,
            redirect_uri,
            state,
        },
    ))
}

/// Waits for callback `id` in `shared`, returning its secret code.
/// Completion claims the unstopped callback under the cancellation lock before accepting its code.
/// # Errors
/// Returns callback, cancellation or sign-in failures.
async fn wait(shared: &Arc<Shared>, id: CallbackId) -> Result<Response, Failure> {
    let (callback, canceled) = {
        let mut callbacks = lock(&shared.integrations.kaneo.callbacks);
        if callbacks.get(&id).is_some_and(|held| held.stopped) {
            callbacks.remove(&id);
            return Err(refused(
                shared,
                ensemblr_protocol::IntegrationsNotice::KaneoSignInCanceled,
            ));
        }
        let held = callbacks
            .get_mut(&id)
            .filter(|held| held.callback.is_some())
            .ok_or_else(unknown)?;
        match (held.callback.take(), held.canceled.take()) {
            (Some(callback), Some(canceled)) => (callback, canceled),
            _ => return Err(unknown()),
        }
    };
    let came = tokio::select! {
        code = callback.code() => Some(code),
        _ = canceled => None,
    };
    let active = lock(&shared.integrations.kaneo.callbacks)
        .remove(&id)
        .is_some_and(|held| !held.stopped);
    if !active {
        return Err(refused(
            shared,
            ensemblr_protocol::IntegrationsNotice::KaneoSignInCanceled,
        ));
    }
    match came {
        Some(Ok(code)) => Ok(Response::Integrations(
            IntegrationsResponse::KaneoCallbackCaught {
                code: SecretValue::new(code),
            },
        )),
        Some(Err(CallbackError::TimedOut)) => Err(refused(
            shared,
            ensemblr_protocol::IntegrationsNotice::KaneoSignInTimedOut,
        )),
        Some(Err(CallbackError::Denied | CallbackError::PortsBusy)) => Err(refused(
            shared,
            ensemblr_protocol::IntegrationsNotice::KaneoSignInDenied,
        )),
        None => Err(refused(
            shared,
            ensemblr_protocol::IntegrationsNotice::KaneoSignInCanceled,
        )),
    }
}

/// Cancels callback `id` in `shared`, freeing its port and returning Done.
/// # Errors
/// Returns callback, cancellation or sign-in failures.
fn cancel(shared: &Shared, id: CallbackId) -> Result<Response, Failure> {
    let mut callbacks = lock(&shared.integrations.kaneo.callbacks);
    let held = callbacks.get_mut(&id).ok_or_else(unknown)?;
    if let Some(cancel) = held.cancel.take() {
        let _gone = cancel.send(());
    }
    held.stopped = true;
    held.callback.take();
    Ok(Response::Done)
}

/// Emits `notice` through `shared` and returns the shared tracker refusal.
fn refused(shared: &Arc<Shared>, notice: ensemblr_protocol::IntegrationsNotice) -> Failure {
    tracing::info!(?notice, "Kaneo sign-in ended without a connection");
    crate::integrations::feed::notice(shared, None, notice);
    Failure::Integrations(IntegrationsFailure::Tracker {
        tracker: ensemblr_protocol::TrackerProblem::PermissionDenied,
    })
}
