//! The Account this Machine last signed in to, kept in the store's meta so
//! it outlives a sign-out and a restart. A shared Task on This Machine only
//! that removed that Account stays closed to it while the Machine isn't
//! signed in to it (ADR 0066); the next sign-in replaces it.

use concierge_core::{AccountChoice, AccountId};

use super::{Account, Accounts};
use crate::store::StoreHandle;

/// The meta key that holds the Account's id.
const LAST_ACCOUNT: &str = "last_account";

impl Account {
    /// Writes down this Account as the one this Machine last signed in to.
    pub(crate) async fn remember_last(&self, store: &StoreHandle) {
        let meta = vec![(LAST_ACCOUNT.to_owned(), self.id.to_string())];
        if let Err(error) = store.append_with_meta(Vec::new(), meta).await {
            tracing::warn!(%error, "couldn't write down the Account this Machine signed in to");
        }
    }
}

impl Accounts {
    /// The Account a thing living in `home` is this Machine's in: that
    /// Account while this Machine is signed in to it, and for one on This
    /// Machine only the Account this Machine last signed in to. `None` when
    /// there is none.
    pub(crate) fn me_or_last(&self, store: &StoreHandle, home: AccountChoice) -> Option<AccountId> {
        if let Some(account) = self.of(home) {
            return Some(account.id);
        }
        if let AccountChoice::Account(account) = home {
            return Some(account);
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
