//! Retrying reads whose connection or route can recover.

use std::future::Future;
use std::time::Duration;

use ensemblr_client::{ClientError, retry_from};

/// The pause before a feed that failed to open, in a way waiting can fix,
/// is opened again; it doubles up to two seconds.
pub(crate) const RETRY_FIRST: Duration = Duration::from_secs(1);

/// [`retry_from`] for a read of the daemon: calls `open` until it succeeds,
/// trying again while it fails in a way waiting can fix (a route or a
/// connection that dropped), after `pause` and then longer ones. `retrying`
/// hears each such failure.
///
/// # Errors
///
/// The first failure waiting won't fix.
pub(crate) async fn retried<V, F>(
    open: impl Fn() -> F,
    pause: Duration,
    retrying: impl Fn(&ClientError),
) -> Result<V, ClientError>
where
    F: Future<Output = Result<V, ClientError>>,
{
    retry_from(pause, open, ClientError::is_transient, retrying).await
}

/// Whether `error` says the route to the daemon failed, not that the daemon
/// refused: a feed it ended opens again once its client connects anew
/// (ADR 0334).
pub(crate) const fn route_failed(error: &ClientError) -> bool {
    matches!(error, ClientError::Unroutable(_)) || error.is_transient()
}
