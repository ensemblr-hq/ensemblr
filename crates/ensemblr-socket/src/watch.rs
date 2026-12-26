//! Long-polled snapshots with the client's connection and retry policy.

use crate::live::retry;
use std::fmt::Display;

/// A source of snapshots on the client's chosen connection.
pub trait Watch: Send + Sync {
    /// The complete observed state.
    type Snapshot: Clone + Eq + Send + Sync;
    /// A failure to read that state.
    type Error: Display + Send;
    /// Waits for a change after `after`, or a fresh snapshot for `None`.
    /// # Errors
    /// Returns the client's connection or response failure.
    fn watch(
        &self,
        after: Option<&Self::Snapshot>,
    ) -> impl Future<Output = Result<Self::Snapshot, Self::Error>> + Send;
    /// Returns whether this client can reopen after `error`.
    fn retry(&self, error: &Self::Error) -> bool;
}

/// An owned long poll and its most recently returned snapshot.
#[derive(Debug)]
pub struct WatchFeed<C: Watch> {
    client: C,
    snapshot: C::Snapshot,
}

impl<C: Watch> WatchFeed<C> {
    /// Reads the initial snapshot once from `client` and returns its feed.
    /// # Errors
    /// Returns the first watch failure.
    pub async fn open(client: C) -> Result<Self, C::Error> {
        let snapshot = client.watch(None).await?;
        Ok(Self { client, snapshot })
    }

    /// Returns the latest snapshot, including the first answer.
    #[must_use]
    pub const fn snapshot(&self) -> &C::Snapshot {
        &self.snapshot
    }

    /// Returns a changed snapshot or the first fresh snapshot after reopening.
    /// # Errors
    /// Returns a pinned client's failure or any permanent failure.
    pub async fn next(&mut self) -> Result<C::Snapshot, C::Error> {
        loop {
            let current = match self.client.watch(Some(&self.snapshot)).await {
                Ok(current) if current == self.snapshot => continue,
                Ok(current) => current,
                Err(error) if self.client.retry(&error) => {
                    retry(|| self.client.watch(None), |error| self.client.retry(error)).await?
                }
                Err(error) => return Err(error),
            };
            self.snapshot.clone_from(&current);
            return Ok(current);
        }
    }
}

#[cfg(test)]
mod tests;
