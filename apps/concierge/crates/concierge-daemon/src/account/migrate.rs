//! A daemon from before several Accounts kept its one Account in
//! `account.json` (ADR 0070). This one makes it the first entry of
//! `accounts.json` (ADR 0097), and the Machine id the store had stays with
//! that Account: everything in the log lives in it from then on, and its
//! server sees the same Machine as before.

use std::path::Path;

use concierge_core::{AccountChoice, AccountId, MachineId};
use concierge_store::{Store, StoreError};
use ensemblr_update::UpdateError;

use super::saved::{self, Legacy};
use crate::layout::Layout;
use crate::sync::{CURSOR_KEY, DIVERGED_KEY, account_key};

/// Moves the Account for `layout` into `accounts.json` using the open
/// `store`. Runs `before_migration` before changing legacy Account state.
/// A move cut short is finished at the next start.
///
/// # Errors
///
/// Returns the update confirmation error from `before_migration`.
/// Other migration failures are logged and retried at the next start.
pub(crate) fn migrate(
    layout: &Layout,
    store: &mut Store,
    before_migration: impl FnOnce() -> Result<(), UpdateError>,
) -> Result<(), UpdateError> {
    let legacy_file = layout.account();
    let legacy = match saved::read_legacy(&legacy_file) {
        Ok(Some(legacy)) => legacy,
        Ok(None) => return Ok(()),
        Err(error) => {
            tracing::warn!(%error, file = %legacy_file.display(), "couldn't read the Account a daemon from before several Accounts kept");
            return Ok(());
        }
    };
    let file = layout.accounts();
    match saved::read(&file) {
        Ok(accounts) if accounts.is_empty() => {}
        Ok(_) => {
            before_migration()?;
            remove_legacy(&legacy_file);
            return Ok(());
        }
        Err(error) => {
            tracing::warn!(%error, file = %file.display(), "couldn't read the Accounts, so the old Account stays where it is");
            return Ok(());
        }
    }
    let Some(account) = legacy.account_id() else {
        return Ok(());
    };
    before_migration()?;
    let stream = match adopt(store, account) {
        Ok(stream) => stream,
        Err(error) => {
            tracing::error!(%error, "couldn't give the Account the store's stream");
            return Ok(());
        }
    };
    if let Err(error) = write(&file, legacy, stream) {
        tracing::error!(%error, file = %file.display(), "couldn't save the Account in its new file");
        return Ok(());
    }
    tracing::info!(%account, %stream, "moved the Account into accounts.json");
    remove_legacy(&legacy_file);
    Ok(())
}

/// Gives `account` the `store`'s stream of This Machine only, unless a move cut short
/// did already, and moves the sync's notes about the server to the
/// Account's own keys. Returns the Account's stream.
///
/// # Errors
///
/// Returns the store error if adopting the stream or moving the notes fails.
fn adopt(store: &mut Store, account: AccountId) -> Result<MachineId, StoreError> {
    let stream = if let Some(stream) = store.stream_for(AccountChoice::Account(account)) {
        stream
    } else {
        let stream = store.machine();
        store.adopt_stream(stream, account)?;
        stream
    };
    let mut moved = Vec::new();
    for key in [DIVERGED_KEY, CURSOR_KEY] {
        if let Some(value) = store.meta(key)? {
            moved.push((account_key(key, account), value));
            moved.push((key.to_owned(), String::new()));
        }
    }
    let pairs: Vec<(&str, &str)> = moved
        .iter()
        .map(|(key, value)| (key.as_str(), value.as_str()))
        .collect();
    store.append_with_meta([], &pairs)?;
    Ok(stream)
}

fn write(file: &Path, legacy: Legacy, stream: MachineId) -> std::io::Result<()> {
    saved::write(file, &[legacy.with_stream(stream)])
}

fn remove_legacy(file: &Path) {
    if let Err(error) = saved::remove(file) {
        tracing::warn!(%error, file = %file.display(), "couldn't remove the old Account file");
    }
}

#[cfg(test)]
mod tests {
    use concierge_core::{AccountChoice, AccountId};
    use concierge_store::Store;
    use ensemblr_sync::wire::MachineToken;

    use super::migrate;
    use crate::account::saved::{self, Legacy};
    use crate::layout::Layout;
    use crate::sync::{DIVERGED_KEY, account_key};

    const ACCOUNT: &str = "0198c3a5-6e0b-7c2a-9d41-5a3f8e2b1c07";

    #[test]
    fn the_old_account_moves_into_accounts_json_and_keeps_the_machine_id() {
        let directory = tempfile::tempdir().unwrap();
        let layout = Layout::new(directory.path().to_owned(), directory.path().to_owned());
        let database = layout.database();
        let machine = {
            let mut store = Store::open(&database).unwrap();
            store.append_with_meta([], &[(DIVERGED_KEY, "1")]).unwrap();
            store.machine()
        };
        let legacy = Legacy {
            server: "https://sync.example.com".to_owned(),
            email: "ada@example.com".to_owned(),
            account: ACCOUNT.to_owned(),
            token: MachineToken::new("secret-token".to_owned()),
        };
        std::fs::write(layout.account(), serde_json::to_vec(&legacy).unwrap()).unwrap();

        let mut store = Store::open(&database).unwrap();
        let result = migrate(&layout, &mut store, || {
            Err(ensemblr_update::UpdateError::Cancelled)
        });
        assert!(result.is_err());
        assert!(layout.account().exists());
        assert!(!layout.accounts().exists());
        assert_eq!(store.machine(), machine);

        migrate(&layout, &mut store, || Ok(())).unwrap();
        migrate(&layout, &mut store, || panic!("no legacy Account remains")).unwrap();
        assert!(!layout.account().exists());
        let accounts = saved::read(&layout.accounts()).unwrap();
        assert_eq!(accounts, [legacy.with_stream(machine)]);
        let account: AccountId = ACCOUNT.parse().unwrap();
        assert_eq!(
            store.stream_for(AccountChoice::Account(account)),
            Some(machine)
        );
        assert_ne!(store.machine(), machine);
        assert_eq!(store.meta(DIVERGED_KEY).unwrap(), None);
        assert_eq!(
            store.meta(&account_key(DIVERGED_KEY, account)).unwrap(),
            Some("1".to_owned())
        );
    }
}
