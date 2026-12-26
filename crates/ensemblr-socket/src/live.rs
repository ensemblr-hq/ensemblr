//! Pull-driven subscription ownership and reconnection.

use crate::connection::{Protocol, Route};
use std::fmt::{self, Display};
use std::time::Duration;

/// One update, a single gap, or the opening state of a replacement route.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step<U, S> {
    /// An update from the current route.
    Update(U),
    /// The route ended after all buffered updates were read.
    Disconnected,
    /// A replacement route's opening state.
    Resubscribed(S),
}

/// An owned update route. Dropping it ends the active subscription once.
pub struct Live<P: Protocol> {
    route: Option<Route<P>>,
}

impl<P: Protocol> fmt::Debug for Live<P> {
    /// Writes route presence to `f` without exposing protocol payloads.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Live")
            .field("connected", &self.connected())
            .finish()
    }
}

impl<P: Protocol> Live<P> {
    /// Owns `route` until it ends or this value is dropped.
    pub(crate) const fn new(route: Route<P>) -> Self {
        Self { route: Some(route) }
    }

    /// Returns whether this subscription still has a route to read.
    #[must_use]
    pub const fn connected(&self) -> bool {
        self.route.is_some()
    }

    /// Ends the current route immediately, discarding any queued suffix.
    pub fn end(&mut self) {
        self.route = None;
    }

    /// Reads one update or gap; after a gap, uses `open` and `transient` to reopen.
    /// Cancellation leaves the route and opening state unconsumed.
    /// # Errors
    /// Returns the first error that `transient` declines.
    pub async fn next<S, E: Display, F>(
        &mut self,
        open: impl FnMut() -> F,
        transient: fn(&E) -> bool,
    ) -> Result<Step<P::Update, S>, E>
    where
        F: Future<Output = Result<(Self, S), E>>,
    {
        if let Some(route) = &mut self.route {
            if let Some(update) = route.recv().await {
                return Ok(Step::Update(update));
            }
            self.end();
            return Ok(Step::Disconnected);
        }
        let (live, state) = retry(open, transient).await?;
        *self = live;
        Ok(Step::Resubscribed(state))
    }

    /// Reads through `open` and `transient`, replacing `snapshot` only on reopening.
    /// # Errors
    /// Returns the first error that `transient` declines.
    pub async fn follow<S: Clone, E: Display, F>(
        &mut self,
        snapshot: &mut S,
        open: impl FnMut() -> F,
        transient: fn(&E) -> bool,
    ) -> Result<Step<P::Update, S>, E>
    where
        F: Future<Output = Result<(Self, S), E>>,
    {
        let step = self.next(open, transient).await?;
        if let Step::Resubscribed(state) = &step {
            snapshot.clone_from(state);
        }
        Ok(step)
    }
}

/// Tries `operation` immediately, waiting between failures accepted by `transient`.
/// Returns its value or its first permanent error. Cancellation resets the delay.
pub(crate) async fn retry<T, E: Display, F>(
    operation: impl FnMut() -> F,
    transient: impl Fn(&E) -> bool,
) -> Result<T, E>
where
    F: Future<Output = Result<T, E>>,
{
    retry_from(Duration::from_millis(100), operation, transient, |error| {
        tracing::debug!(%error, "the daemon is still unreachable");
    })
    .await
}

/// Tries `operation` immediately, and again after each failure `transient`
/// accepts, handing that failure to `failed` and then pausing: `pause` the
/// first time, twice as long each time after, up to two seconds. Returns the
/// value of the first call that succeeds. `failed` logs in the caller's
/// module, so each caller keeps its own tracing target.
///
/// # Errors
///
/// The first failure `transient` declines.
pub async fn retry_from<T, E, F>(
    mut pause: Duration,
    mut operation: impl FnMut() -> F,
    transient: impl Fn(&E) -> bool,
    failed: impl Fn(&E),
) -> Result<T, E>
where
    F: Future<Output = Result<T, E>>,
{
    loop {
        match operation().await {
            Err(error) if transient(&error) => {
                failed(&error);
                tokio::time::sleep(pause).await;
                pause = (pause * 2).min(Duration::from_secs(2));
            }
            result => return result,
        }
    }
}

#[cfg(test)]
mod tests;
