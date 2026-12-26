//! Loopback relay that carries a code, never the PKCE verifier.
use std::sync::Arc;

use ensemblr_core::CallbackId;
use ensemblr_kaneo::callback::CallbackError;
use ensemblr_protocol::{
    Failure, IntegrationsRequest, IntegrationsResponse, Response, SecretValue,
};

use super::super::trackers::relay::unless_canceled;
use super::sign_in::{self, refused};
use crate::shared::Shared;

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
    shared.integrations.kaneo.callbacks.prune();
    let callback = sign_in::bind(shared, state.clone()).map_err(|_| {
        refused(
            shared,
            ensemblr_protocol::IntegrationsNotice::KaneoPortsBusy,
        )
    })?;
    let redirect_uri = callback.redirect_uri();
    let id = shared.integrations.kaneo.callbacks.hold(callback);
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
    let canceled_notice = || {
        refused(
            shared,
            ensemblr_protocol::IntegrationsNotice::KaneoSignInCanceled,
        )
    };
    let Some((callback, canceled)) = shared.integrations.kaneo.callbacks.claim(id)? else {
        return Err(canceled_notice());
    };
    let came = unless_canceled(callback.code(), canceled).await;
    if !shared.integrations.kaneo.callbacks.finish(id) {
        return Err(canceled_notice());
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
        None => Err(canceled_notice()),
    }
}

/// Cancels callback `id` in `shared`, freeing its port and returning Done.
/// # Errors
/// Returns callback, cancellation or sign-in failures.
fn cancel(shared: &Shared, id: CallbackId) -> Result<Response, Failure> {
    shared.integrations.kaneo.callbacks.stop(id)?;
    Ok(Response::Done)
}
