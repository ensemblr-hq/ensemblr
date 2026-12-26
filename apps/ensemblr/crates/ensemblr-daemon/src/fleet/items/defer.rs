//! A received account whose lanes are busy is applied on a task of its own, so
//! no exchange waits for it (ADR 0259).

use std::future::Future;
use std::sync::Arc;

use ensemblr_core::fleet::sync::ItemKey;

use crate::shared::Shared;

/// Counts a received account as pending until it is applied or given up, which
/// keeps this Machine from sharing its own version over it.
pub(super) struct Pending {
    shared: Arc<Shared>,
    key: ItemKey,
}

impl Pending {
    /// Counts one more pending receipt of `key` on `shared`.
    pub(super) fn new(shared: &Arc<Shared>, key: &ItemKey) -> Self {
        *crate::state::lock(&shared.fleet.pending_items)
            .entry(key.clone())
            .or_default() += 1;
        Self {
            shared: Arc::clone(shared),
            key: key.clone(),
        }
    }
}

impl Drop for Pending {
    /// Removes this pending receipt from the Machine's in-memory count.
    fn drop(&mut self) {
        let mut pending = crate::state::lock(&self.shared.fleet.pending_items);
        if let Some(count) = pending.get_mut(&self.key) {
            *count -= 1;
            if *count == 0 {
                pending.remove(&self.key);
            }
        }
    }
}

/// Runs `apply`, which waits for the account's lanes, on a task of `shared`
/// that holds `pending`, and passes on what it changed.
///
/// # Errors
///
/// Always: why the account is left out of the exchange that brought it.
pub(super) fn defer(
    shared: &Arc<Shared>,
    pending: Pending,
    apply: impl Future<Output = Result<bool, String>> + Send + 'static,
) -> Result<bool, String> {
    let applying = Arc::clone(shared);
    let task = tokio::spawn(async move {
        let _pending = pending;
        match apply.await {
            Ok(true) => {
                super::publish(&applying);
                crate::fleet::share_soon(&applying);
            }
            Ok(false) => {}
            Err(reason) => tracing::warn!(%reason, "couldn't take in a deferred account"),
        }
    });
    shared.state.keep_task(task.abort_handle());
    Err("it waits for a sync that uses the account".into())
}
