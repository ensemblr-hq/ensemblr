//! Writes to the keyring that commit metadata with them, and put the old
//! values back when either refuses. No other keyring call runs meanwhile.

use ensemblr_protocol::Failure;
use ensemblr_secrets::{Key, Secret};

use super::{Keyring, refused};

impl Keyring {
    /// Stores a value and then commits its metadata. A failed commit puts
    /// the previous value back (or removes a newly created one) before any
    /// other keyring call can observe the provisional value. Uses `key`, `label` and
    /// `value` for the write, and returns the result of `commit` or the keyring operation.
    /// # Errors
    /// Returns keyring or metadata commit failures.
    pub(crate) async fn set_and_commit(
        &self,
        key: &Key,
        label: &str,
        value: &Secret,
        commit: impl FnOnce() -> Result<(), Failure>,
    ) -> Result<(), Failure> {
        let _change = self.inner.changes.lock().await;
        let previous = self.get_unlocked(key).await?;
        self.set_unlocked(key, label, value).await?;
        let Err(failure) = commit() else {
            return Ok(());
        };
        let restored = match previous {
            Some(previous) => self.set_unlocked(key, label, &previous).await,
            None => self.delete_unlocked(key).await,
        };
        if let Err(cleanup) = restored {
            tracing::error!(%cleanup, family = key.as_str().split(':').next().unwrap_or("unknown"), "couldn't compensate a metadata write failure");
        }
        Err(failure)
    }

    /// The secrets under `keys`, read with no write in between.
    ///
    /// # Errors
    ///
    /// Returns a keyring failure for any of them.
    pub(crate) async fn get_together<const N: usize>(
        &self,
        keys: [&Key; N],
    ) -> Result<[Option<Secret>; N], Failure> {
        let _change = self.inner.changes.lock().await;
        let mut found = [const { None }; N];
        for (found, key) in found.iter_mut().zip(keys) {
            *found = self.get_unlocked(key).await?;
        }
        Ok(found)
    }

    /// Removes a value before committing its metadata removal. If the
    /// keyring refuses, `commit` is never called and the metadata remains
    /// available for a retry. Removes `key`, naming a restored value
    /// `label`, then runs `commit`.
    ///
    /// # Errors
    ///
    /// Returns keyring or metadata commit failures.
    pub(crate) async fn delete_and_commit(
        &self,
        key: &Key,
        label: &str,
        commit: impl FnOnce() -> Result<(), Failure>,
    ) -> Result<(), Failure> {
        let _change = self.inner.changes.lock().await;
        let previous = self.get_unlocked(key).await?;
        if let Err(failure) = self.delete_unlocked(key).await {
            if let Some(previous) = previous
                && let Err(cleanup) = self.set_unlocked(key, label, &previous).await
            {
                tracing::error!(%cleanup, family = key.as_str().split(':').next().unwrap_or("unknown"), "couldn't compensate a failed keyring delete");
            }
            return Err(failure);
        }
        let Err(failure) = commit() else {
            return Ok(());
        };
        if let Some(previous) = previous
            && let Err(cleanup) = self.set_unlocked(key, label, &previous).await
        {
            tracing::error!(%cleanup, family = key.as_str().split(':').next().unwrap_or("unknown"), "couldn't compensate a metadata delete failure");
        }
        Err(failure)
    }

    /// Removes a family before committing its metadata removal. If the
    /// keyring refuses, `commit` is never called and the metadata remains
    /// available for a retry. Removes every secret under `prefix`, then
    /// runs `commit`.
    ///
    /// # Errors
    ///
    /// Returns keyring or metadata commit failures.
    pub(crate) async fn delete_prefix_and_commit(
        &self,
        prefix: &Key,
        commit: impl FnOnce() -> Result<(), Failure>,
    ) -> Result<(), Failure> {
        let _change = self.inner.changes.lock().await;
        let previous = self
            .store()
            .await?
            .entries_prefix(prefix)
            .await
            .map_err(refused)?;
        if let Err(failure) = self.delete_prefix_unlocked(prefix).await {
            self.restore_family(&previous, "failed keyring family delete")
                .await;
            return Err(failure);
        }
        let Err(failure) = commit() else {
            return Ok(());
        };
        self.restore_family(&previous, "metadata family delete failure")
            .await;
        Err(failure)
    }

    /// Restores `previous` keys and values in this keyring, logging failed compensation
    /// under the operation classification `why`. Returns nothing.
    async fn restore_family(&self, previous: &[(Key, Secret)], why: &str) {
        for (key, value) in previous {
            if let Err(cleanup) = self.set_unlocked(key, key.as_str(), value).await {
                tracing::error!(%cleanup, family = key.as_str().split(':').next().unwrap_or("unknown"), %why, "couldn't compensate a family delete");
            }
        }
    }
}
