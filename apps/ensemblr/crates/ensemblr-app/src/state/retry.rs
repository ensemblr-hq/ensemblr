//! Retrying reads whose connection or route can recover.

use std::future::Future;
use std::time::Duration;

use ensemblr_client::ClientError;

/// The pause before a feed that failed to open, in a way waiting can fix,
/// is opened again; it doubles up to [`RETRY_MOST`].
pub(crate) const RETRY_FIRST: Duration = Duration::from_secs(1);

/// The longest pause between two tries.
const RETRY_MOST: Duration = Duration::from_secs(2);

/// Calls `open` until it succeeds, trying again while it fails in a way
/// waiting can fix (a route or a connection that dropped), after a pause that
/// starts at `pause` and doubles up to [`RETRY_MOST`]. `retrying` hears each
/// such failure and the pause that follows it.
///
/// # Errors
///
/// The first failure waiting won't fix.
pub(crate) async fn retried<V, F>(
    open: impl Fn() -> F,
    mut pause: Duration,
    retrying: impl Fn(&ClientError, Duration),
) -> Result<V, ClientError>
where
    F: Future<Output = Result<V, ClientError>>,
{
    loop {
        match open().await {
            Err(error) if error.is_transient() => {
                retrying(&error, pause);
                tokio::time::sleep(pause).await;
                pause = (pause * 2).min(RETRY_MOST);
            }
            done => return done,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{RETRY_FIRST, retried};
    use ensemblr_client::ClientError;
    use std::cell::{Cell, RefCell};
    use std::time::Duration;

    /// Checks the retry schedule without real time and returns the first permanent error once.
    #[tokio::test(start_paused = true)]
    async fn transient_reads_retry_with_at_most_two_seconds_between_tries() {
        let attempts = Cell::new(0);
        let waits = RefCell::new(Vec::new());
        let result = retried(
            || {
                attempts.set(attempts.get() + 1);
                let error = if attempts.get() < 4 {
                    ClientError::Disconnected
                } else {
                    ClientError::Unexpected
                };
                async move { Err::<(), _>(error) }
            },
            RETRY_FIRST,
            |_, wait| waits.borrow_mut().push(wait),
        )
        .await;
        assert!(matches!(result, Err(ClientError::Unexpected)));
        assert_eq!(attempts.get(), 4);
        assert_eq!(
            *waits.borrow(),
            [
                Duration::from_secs(1),
                Duration::from_secs(2),
                Duration::from_secs(2)
            ]
        );
    }
}
