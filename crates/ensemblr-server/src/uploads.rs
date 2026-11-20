//! How many blobs an Account may upload at once. Each upload holds a file
//! open and grows it, so one Account sending everything at once could fill
//! the disk faster than the limit on its total notices.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use ensemblr_base::AccountId;
use tokio::sync::{AcquireError, OwnedSemaphorePermit, Semaphore};

/// The most uploads one Account has going at once. Further ones wait.
pub(crate) const MAX_UPLOADS_PER_ACCOUNT: usize = 4;

/// The large JSON bodies (over 1 MiB, or of no announced length), event
/// batches and Published copies, the whole server reads at once, whoever
/// sends them. Each holds its body and what it decodes to in memory.
pub(crate) const MAX_BODIES_ON_SERVER: usize = 8;

/// How long a JSON body may take to arrive in all, even while it keeps
/// making progress. It matches the client's `EVENTS_TIMEOUT`
/// (`ensemblr-sync`), so no client still waiting is cut off; a body still
/// arriving after it gives its permits back. A body that stalls is cut off
/// sooner, by `upload_stall`.
pub(crate) const BODY_DEADLINE: std::time::Duration = std::time::Duration::from_secs(300);

/// How long a blob upload may take in all, its wait for a place among the
/// Account's uploads included. It matches the client's `BLOB_TIMEOUT`
/// (`ensemblr-sync`), so no client still waiting is cut off, and a body
/// that trickles in holds neither a place nor a shutdown past it.
pub(crate) const BLOB_DEADLINE: std::time::Duration = std::time::Duration::from_secs(600);

/// A counting semaphore for each Account. Event batches being read have
/// their own, with the same cap.
#[derive(Debug, Default)]
pub(crate) struct Uploads {
    accounts: Mutex<HashMap<AccountId, Arc<Semaphore>>>,
}

impl Uploads {
    /// Waits until `account` has fewer than [`MAX_UPLOADS_PER_ACCOUNT`]
    /// uploads going, and counts one more until the permit drops. The
    /// semaphores are never closed, so it never fails.
    pub(crate) async fn start(
        &self,
        account: AccountId,
    ) -> Result<OwnedSemaphorePermit, AcquireError> {
        let semaphore = {
            let mut accounts = self.accounts.lock().unwrap_or_else(PoisonError::into_inner);
            // Every upload going or waiting holds the semaphore, so an
            // Account whose is held by the map alone has none.
            accounts.retain(|_, semaphore| Arc::strong_count(semaphore) > 1);
            Arc::clone(
                accounts
                    .entry(account)
                    .or_insert_with(|| Arc::new(Semaphore::new(MAX_UPLOADS_PER_ACCOUNT))),
            )
        };
        semaphore.acquire_owned().await
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use ensemblr_base::AccountId;
    use tokio::time::timeout;
    use uuid::Uuid;

    use super::{MAX_UPLOADS_PER_ACCOUNT, Uploads};

    const WAIT: Duration = Duration::from_millis(100);

    #[tokio::test]
    async fn an_account_has_four_uploads_going_and_the_fifth_waits_for_one_to_end() {
        let uploads = Uploads::default();
        let account = AccountId::from_uuid(Uuid::from_u128(1));
        let mut going = Vec::new();
        for _ in 0..MAX_UPLOADS_PER_ACCOUNT {
            going.push(uploads.start(account).await.unwrap());
        }

        assert!(timeout(WAIT, uploads.start(account)).await.is_err());
        going.pop();
        assert!(timeout(WAIT, uploads.start(account)).await.is_ok());
    }

    #[tokio::test]
    async fn another_account_isnt_held_up_by_a_full_one() {
        let uploads = Uploads::default();
        let first = AccountId::from_uuid(Uuid::from_u128(1));
        let second = AccountId::from_uuid(Uuid::from_u128(2));
        let mut going = Vec::new();
        for _ in 0..MAX_UPLOADS_PER_ACCOUNT {
            going.push(uploads.start(first).await.unwrap());
        }

        assert!(timeout(WAIT, uploads.start(second)).await.is_ok());
    }
}
