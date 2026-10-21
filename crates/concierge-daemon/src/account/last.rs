//! The Account this Machine last signed in to, kept in the store's meta so
//! it outlives a sign-out and a restart. A shared Task that removed that
//! Account stays closed to it while the Machine is signed out (ADR 0066);
//! the next sign-in replaces it.

use concierge_core::AccountId;

use super::Account;
use crate::store::StoreHandle;

/// The meta key that holds the Account's id.
const LAST_ACCOUNT: &str = "last_account";

impl Account {
    /// Writes down the Account this Machine is signed in to as the one it
    /// last signed in to. Signed out, nothing changes.
    pub(crate) async fn remember_last(&self, store: &StoreHandle) {
        let Some(me) = self.me() else {
            return;
        };
        let meta = vec![(LAST_ACCOUNT.to_owned(), me.account.to_string())];
        if let Err(error) = store.append_with_meta(Vec::new(), meta).await {
            tracing::warn!(%error, "couldn't write down the Account this Machine signed in to");
        }
    }

    /// The Account this Machine is signed in to or, signed out, the one it
    /// was last signed in to; `None` when it never signed in.
    pub(crate) fn me_or_last(&self, store: &StoreHandle) -> Option<AccountId> {
        if let Some(me) = self.me() {
            return Some(me.account);
        }
        match store.meta_now(LAST_ACCOUNT) {
            Ok(last) => last.and_then(|last| last.parse().ok()),
            Err(error) => {
                tracing::warn!(%error, "couldn't read the Account this Machine last signed in to");
                None
            }
        }
    }
}
