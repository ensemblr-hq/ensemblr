//! The loopback callbacks an Environment holds for another's relayed sign-in
//! (ADR 0193), for Linear and Kaneo alike. Each provider binds its own
//! listener, waits on it and words its own refusals.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Duration;

use ensemblr_core::CallbackId;
use ensemblr_linear::callback::Callback;
use ensemblr_protocol::Failure;
use tokio::sync::oneshot;
use tokio::time::Instant;

use crate::state::lock;

/// How long a callback waits for the browser.
pub(in crate::integrations) const TIMEOUT: Duration = Duration::from_mins(5);

/// A callback bound for another Environment's sign-in.
#[derive(Debug)]
struct Bound {
    /// Taken by the one wait.
    callback: Option<Callback>,
    cancel: Option<oneshot::Sender<()>>,
    canceled: Option<oneshot::Receiver<()>>,
    started: Instant,
    stopped: bool,
}

/// One provider's bound callbacks.
#[derive(Debug, Default)]
pub(in crate::integrations) struct Callbacks(Mutex<HashMap<CallbackId, Bound>>);

/// Returns what `code`, a claimed callback's wait, came to, or `None` when
/// `canceled` ended the wait first.
pub(in crate::integrations) async fn unless_canceled<T>(
    code: impl Future<Output = T>,
    canceled: oneshot::Receiver<()>,
) -> Option<T> {
    tokio::select! {
        code = code => Some(code),
        _ = canceled => None,
    }
}

/// The refusal for an unknown callback.
fn unknown() -> Failure {
    Failure::InvalidRequest {
        field: "callback".to_owned(),
    }
}

impl Callbacks {
    /// Drops the callbacks older than [`TIMEOUT`], freeing their ports.
    pub(in crate::integrations) fn prune(&self) {
        lock(&self.0).retain(|_, bound| bound.started.elapsed() < TIMEOUT);
    }

    /// Holds `callback` until it is waited on, ended or five minutes old;
    /// returns its new id.
    pub(in crate::integrations) fn hold(&self, callback: Callback) -> CallbackId {
        let id = CallbackId::from_uuid(uuid::Uuid::now_v7());
        let (cancel, canceled) = oneshot::channel();
        lock(&self.0).insert(
            id,
            Bound {
                callback: Some(callback),
                cancel: Some(cancel),
                canceled: Some(canceled),
                started: Instant::now(),
                stopped: false,
            },
        );
        id
    }

    /// Takes callback `id` for its one wait, with the signal that ends it;
    /// `None` when it was [stopped](Self::stop) before anyone waited.
    ///
    /// # Errors
    ///
    /// An invalid request for an unknown or already waited callback.
    pub(in crate::integrations) fn claim(
        &self,
        id: CallbackId,
    ) -> Result<Option<(Callback, oneshot::Receiver<()>)>, Failure> {
        let mut callbacks = lock(&self.0);
        if callbacks.get(&id).is_some_and(|held| held.stopped) {
            callbacks.remove(&id);
            return Ok(None);
        }
        let held = callbacks
            .get_mut(&id)
            .filter(|held| held.callback.is_some())
            .ok_or_else(unknown)?;
        match (held.callback.take(), held.canceled.take()) {
            (Some(callback), Some(canceled)) => Ok(Some((callback, canceled))),
            _ => Err(unknown()),
        }
    }

    /// Forgets callback `id` once its wait ended; returns whether it was
    /// still held and not stopped.
    pub(in crate::integrations) fn finish(&self, id: CallbackId) -> bool {
        lock(&self.0).remove(&id).is_some_and(|held| !held.stopped)
    }

    /// Ends the wait on callback `id`: forgets it at once when nobody waits on
    /// it yet, and else marks it, so a code that arrived at the same moment is
    /// refused.
    ///
    /// # Errors
    ///
    /// An invalid request for an unknown callback.
    pub(in crate::integrations) fn cancel(&self, id: CallbackId) -> Result<(), Failure> {
        let mut callbacks = lock(&self.0);
        let held = callbacks.get_mut(&id).ok_or_else(unknown)?;
        if let Some(cancel) = held.cancel.take() {
            let _gone = cancel.send(());
        }
        if held.callback.is_some() {
            callbacks.remove(&id);
        } else {
            held.stopped = true;
        }
        Ok(())
    }

    /// Stops callback `id`: ends its wait, frees its port and keeps it
    /// marked, so a code that arrived at the same moment is refused.
    ///
    /// # Errors
    ///
    /// An invalid request for an unknown callback.
    pub(in crate::integrations) fn stop(&self, id: CallbackId) -> Result<(), Failure> {
        let mut callbacks = lock(&self.0);
        let held = callbacks.get_mut(&id).ok_or_else(unknown)?;
        if let Some(cancel) = held.cancel.take() {
            let _gone = cancel.send(());
        }
        held.stopped = true;
        held.callback.take();
        Ok(())
    }
}
