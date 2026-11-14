//! Linear's sign-in relayed through the app (ADR 0193). A sign-in on an
//! Environment that isn't the app's own can't catch Linear's loopback
//! redirect: the app's Machine is where the browser runs. So the app's own
//! Environment binds the callback (`BindLinearCallback`) and waits for its
//! code (`AwaitLinearCallback`); the other Environment starts its sign-in
//! with that redirect (`LinearSignIn { relay }`) and finishes it with the
//! code the app carries over (`FinishLinearSignIn`). The code is worthless
//! without the PKCE verifier, which never leaves the Environment signing in.

use std::sync::Arc;
use std::time::{Duration, Instant};

use ensemblr_core::CallbackId;
use ensemblr_linear::callback::{Callback, CallbackError};
use ensemblr_protocol::{
    Failure, IntegrationsFailure, IntegrationsRequest, IntegrationsResponse, Response, SecretValue,
};
use tokio::sync::oneshot;

use super::{call, sign_in};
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
}

fn failure(failure: IntegrationsFailure) -> Failure {
    Failure::Integrations(failure)
}

fn unknown() -> Failure {
    Failure::InvalidRequest {
        field: "callback".to_owned(),
    }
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
fn bind(shared: &Arc<Shared>) -> Result<Response, Failure> {
    let endpoints =
        call::endpoints(shared).map_err(|_| failure(IntegrationsFailure::LinearClientIdMissing))?;
    let state = ensemblr_linear::pkce::random(24).map_err(|_| Failure::Internal)?;
    lock(&shared.integrations.linear.callbacks)
        .retain(|_, bound| bound.started.elapsed() < TIMEOUT);
    let callback = Callback::bind(&endpoints.callback_ports, state.clone(), TIMEOUT)
        .map_err(|_| failure(IntegrationsFailure::LinearSignInPortsBusy))?;
    let redirect_uri = callback.redirect_uri();
    let id = CallbackId::from_uuid(uuid::Uuid::now_v7());
    let (cancel, canceled) = oneshot::channel();
    lock(&shared.integrations.linear.callbacks).insert(
        id,
        Bound {
            callback: Some(callback),
            cancel: Some(cancel),
            canceled: Some(canceled),
            started: Instant::now(),
        },
    );
    Ok(Response::Integrations(
        IntegrationsResponse::LinearCallbackBound {
            callback: id,
            redirect_uri,
            state,
        },
    ))
}

/// `AwaitLinearCallback` → `LinearCallbackCaught`.
async fn wait(shared: &Arc<Shared>, id: CallbackId) -> Result<Response, Failure> {
    let (callback, canceled) = {
        let mut callbacks = lock(&shared.integrations.linear.callbacks);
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
    lock(&shared.integrations.linear.callbacks).remove(&id);
    match came {
        Some(Ok(code)) => Ok(Response::Integrations(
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
        None => Err(failure(IntegrationsFailure::LinearSignInCanceled)),
    }
}

/// `CancelLinearCallback` → `Done`: frees the port; a wait fails with
/// `linear_sign_in_canceled`.
fn cancel(shared: &Shared, id: CallbackId) -> Result<Response, Failure> {
    let mut callbacks = lock(&shared.integrations.linear.callbacks);
    let held = callbacks.get_mut(&id).ok_or_else(unknown)?;
    if let Some(cancel) = held.cancel.take() {
        // The wait may have ended already; nothing waits for this then.
        let _gone = cancel.send(());
    }
    if held.callback.is_some() {
        // Nobody waits on it yet: it ends here.
        callbacks.remove(&id);
    }
    Ok(Response::Done)
}
