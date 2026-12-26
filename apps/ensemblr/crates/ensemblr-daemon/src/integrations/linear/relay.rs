//! Linear's sign-in relayed through the app (ADR 0193). A sign-in on an
//! Environment that isn't the app's own can't catch Linear's loopback
//! redirect: the app's Machine is where the browser runs. So the app's own
//! Environment binds the callback (`BindLinearCallback`) and waits for its
//! code (`AwaitLinearCallback`); the other Environment starts its sign-in
//! with that redirect (`LinearSignIn { relay }`) and finishes it with the
//! code the app carries over (`FinishLinearSignIn`). The code is worthless
//! without the PKCE verifier, which never leaves the Environment signing in.

use std::sync::Arc;

use ensemblr_core::CallbackId;
use ensemblr_linear::callback::{Callback, CallbackError};
use ensemblr_protocol::{
    Failure, IntegrationsFailure, IntegrationsRequest, IntegrationsResponse, Response, SecretValue,
};

use super::super::trackers::relay::{TIMEOUT, unless_canceled};
use super::{call, sign_in};
use crate::shared::Shared;

/// Wraps Linear's `failure` as the request's refusal.
fn failure(failure: IntegrationsFailure) -> Failure {
    Failure::Integrations(failure)
}

/// The answer to a relayed sign-in's requests.
pub(super) async fn handle(
    shared: &Arc<Shared>,
    request: IntegrationsRequest,
) -> Result<Response, Failure> {
    match request {
        IntegrationsRequest::LinearSignIn { relay: Some(relay) } => {
            sign_in::start_relayed(shared, relay)
        }
        IntegrationsRequest::FinishLinearSignIn {
            attempt,
            code,
            state,
        } => sign_in::finish_relayed(shared, attempt, &code, &state).await,
        IntegrationsRequest::BindLinearCallback => bind(shared),
        IntegrationsRequest::AwaitLinearCallback { callback } => wait(shared, callback).await,
        IntegrationsRequest::CancelLinearCallback { callback } => cancel(shared, callback),
        _ => Err(Failure::Unsupported),
    }
}

/// `BindLinearCallback` → `LinearCallbackBound`: binds Linear's loopback
/// callback exactly as this Environment's own sign-in does, and keeps it
/// until it is awaited, canceled or five minutes old.
///
/// # Errors
///
/// No client id, or every callback port busy.
fn bind(shared: &Arc<Shared>) -> Result<Response, Failure> {
    let endpoints =
        call::endpoints(shared).map_err(|_| failure(IntegrationsFailure::LinearClientIdMissing))?;
    let state = ensemblr_linear::pkce::random(24).map_err(|_| Failure::Internal)?;
    shared.integrations.linear.callbacks.prune();
    let callback = Callback::bind(&endpoints.callback_ports, state.clone(), TIMEOUT)
        .map_err(|_| failure(IntegrationsFailure::LinearSignInPortsBusy))?;
    let redirect_uri = callback.redirect_uri();
    let id = shared.integrations.linear.callbacks.hold(callback);
    Ok(Response::Integrations(
        IntegrationsResponse::LinearCallbackBound {
            callback: id,
            redirect_uri,
            state,
        },
    ))
}

/// `AwaitLinearCallback` → `LinearCallbackCaught`: waits for callback `id`.
///
/// # Errors
///
/// An unknown callback, or a sign-in that timed out, was denied or canceled.
async fn wait(shared: &Arc<Shared>, id: CallbackId) -> Result<Response, Failure> {
    let Some((callback, canceled)) = shared.integrations.linear.callbacks.claim(id)? else {
        return Err(failure(IntegrationsFailure::LinearSignInCanceled));
    };
    let came = unless_canceled(callback.code(), canceled).await;
    let active = shared.integrations.linear.callbacks.finish(id);
    match came {
        Some(Ok(code)) if active => Ok(Response::Integrations(
            IntegrationsResponse::LinearCallbackCaught {
                code: SecretValue::new(code),
            },
        )),
        Some(Err(CallbackError::TimedOut)) => {
            Err(failure(IntegrationsFailure::LinearSignInTimedOut))
        }
        Some(Err(CallbackError::Denied | CallbackError::PortsBusy)) => {
            Err(failure(IntegrationsFailure::LinearSignInDenied))
        }
        Some(Ok(_)) | None => Err(failure(IntegrationsFailure::LinearSignInCanceled)),
    }
}

/// `CancelLinearCallback` → `Done`: frees the port of callback `id`; a wait
/// fails with `linear_sign_in_canceled`.
///
/// # Errors
///
/// An unknown callback.
fn cancel(shared: &Shared, id: CallbackId) -> Result<Response, Failure> {
    shared.integrations.linear.callbacks.cancel(id)?;
    Ok(Response::Done)
}
