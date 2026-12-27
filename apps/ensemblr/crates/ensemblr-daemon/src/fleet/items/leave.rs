//! What a Machine that leaves the Fleet forgets (ADR 0259): first the tables,
//! then the keyring.

use std::collections::BTreeSet;

use ensemblr_core::fleet::FleetList;
use ensemblr_core::fleet::sync::ItemKey;
use ensemblr_core::integrations::{InfisicalAccountId, KaneoAccountId, LinearAccountId};
use ensemblr_protocol::Failure;
use rusqlite::Transaction;

use super::{accounts, commit, kaneo_family, stamps};
use crate::fleet::store::{insert_list, mark_leaving};
use crate::integrations::keyring::Keyring;
use crate::integrations::local::keys;
use crate::integrations::secrets::rows::{self, Place as RowPlace};
use crate::integrations::{infisical, kaneo, linear, links};
use crate::shared::Shared;
use crate::store::StoreError;

/// The first step of leaving, in one transaction: the list that removes this
/// Machine is stored, and every shared account, its caches, every shared row
/// and every shared pick of Issue links leave the tables, and with them every
/// automation's approval, so nothing runs here until the user turns it on again
/// (ADR 0276). It notes that this Machine is leaving, which a daemon that stops
/// before the list is cleared finishes from. From then on nothing finds a
/// shared token. The stamps of what has a value in the keyring stay, to name
/// what [`leftovers`] deletes. Returns the lock on items, which the caller holds
/// until this Machine no longer reads as a member, so nothing is shared here
/// again in between.
///
/// # Errors
///
/// When the transaction fails, and this Machine is then still a member.
pub(in crate::fleet) async fn forget<'a>(
    shared: &'a Shared,
    list: &FleetList,
) -> Result<tokio::sync::MutexGuard<'a, ()>, StoreError> {
    let turn = shared.fleet.items.lock().await;
    let stamps = stamps(shared)?;
    shared.state.store().local(|sql| {
        insert_list(sql, list)?;
        mark_leaving(sql)?;
        crate::automation::store::disable_all(sql)?;
        for (key, (stamp, account)) in &stamps {
            if !key.is_row() && stamp.deleted {
                sql.execute("DELETE FROM fleet_items WHERE item = ?1", [key.to_text()])?;
            } else if matches!(key, ItemKey::IssueLinks { .. }) {
                links::remove_shared(sql, key)?;
                sql.execute("DELETE FROM fleet_items WHERE item = ?1", [key.to_text()])?;
            } else if let Some(account) = account {
                forget_account(sql, key, account)?;
            }
        }
        rows::remove_shared(sql)
    })?;
    Ok(turn)
}

/// Removes in `sql` the rows and caches of the account `key` names, whose
/// local id is `account`. Any other key, or an id that doesn't parse, removes
/// nothing.
///
/// # Errors
///
/// When the store refuses.
fn forget_account(sql: &Transaction<'_>, key: &ItemKey, account: &str) -> Result<(), StoreError> {
    match key {
        ItemKey::Infisical { .. } => {
            if let Ok(id) = account.parse::<InfisicalAccountId>() {
                infisical::account::delete_rows(sql, id)?;
            }
        }
        ItemKey::Kaneo { .. } => {
            if let Ok(id) = account.parse::<KaneoAccountId>() {
                kaneo::accounts::delete_rows(sql, id)?;
            }
        }
        ItemKey::Linear { .. } => {
            if let Ok(id) = account.parse::<LinearAccountId>() {
                linear::accounts::delete_rows(sql, id)?;
            }
        }
        ItemKey::AppRow { .. } | ItemKey::ProjectRow { .. } | ItemKey::IssueLinks { .. } => {}
    }
    Ok(())
}

/// Deletes from the keyring the values of what a stamp names and the tables
/// no longer hold, and then those stamps: the second step of leaving, run
/// again by the upkeep for as long as the keyring refused. It opens no
/// keyring. The stamps of Issue links stay: they have no value there, and
/// [`forget`] has already removed those of a Machine that left.
pub(in crate::fleet) async fn leftovers(shared: &Shared) {
    let _items = shared.fleet.items.lock().await;
    let (stamps, rows) = match (stamps(shared), rows::all(shared)) {
        (Ok(stamps), Ok(rows)) => (stamps, rows),
        (Err(error), _) | (_, Err(error)) => {
            tracing::warn!(%error, "couldn't read what is left to delete");
            return;
        }
    };
    let keyring = shared.integrations.keyring.quiet();
    let Ok(accounts) = accounts(shared) else {
        tracing::warn!("couldn't read accounts for shared credential cleanup");
        return;
    };
    let accounts: BTreeSet<String> = accounts.into_iter().map(|held| held.id).collect();
    for (key, (stamp, account)) in stamps {
        if key.is_row()
            && let Some(sources) = account.as_deref()
            && cleanup_sources(shared, &keyring, &rows, &key, sources)
                .await
                .is_err()
        {
            tracing::debug!(
                kind = key.kind(),
                "moved row cleanup waits for its keyring or store"
            );
            continue;
        }
        if stamp.deleted {
            if super::me(shared).is_none() && drop_stamp(shared, &key).is_err() {
                tracing::warn!("couldn't drop a left Fleet's tombstone");
            }
            continue;
        }
        if matches!(key, ItemKey::IssueLinks { .. }) {
            continue;
        }
        let Some(deleted) =
            delete_value(&keyring, &rows, &accounts, &key, account.as_deref()).await
        else {
            continue;
        };
        match deleted {
            Ok(()) => {
                if let Err(reason) = drop_stamp(shared, &key) {
                    tracing::warn!(%reason, "couldn't drop a deleted item's stamp");
                }
            }
            Err(failure) => tracing::debug!(
                kind = key.kind(),
                %failure,
                "a shared value is deleted once the keyring answers"
            ),
        }
    }
}

/// Deletes from `keyring` the value of `key`, unless the tables still hold
/// it: a row among `rows`, or the account with the local id `account` among
/// `accounts`. `None` when it is held, else how the deletion went.
async fn delete_value(
    keyring: &Keyring,
    rows: &[rows::Row],
    accounts: &BTreeSet<String>,
    key: &ItemKey,
    account: Option<&str>,
) -> Option<Result<(), Failure>> {
    if let Some((place, name)) = RowPlace::shared(key) {
        if rows.iter().any(|row| row.is(&place, &name)) {
            return None;
        }
        return Some(keyring.delete(&place.key(&name)).await);
    }
    if account.is_some_and(|id| accounts.contains(id)) {
        return None;
    }
    Some(delete_account(keyring, key, account).await)
}

/// Removes the stamp filed under `key`.
///
/// # Errors
///
/// Why the store refused.
fn drop_stamp(shared: &Shared, key: &ItemKey) -> Result<(), String> {
    commit(shared, |sql| {
        sql.execute("DELETE FROM fleet_items WHERE item = ?1", [key.to_text()])?;
        Ok(())
    })
}

/// Deletes every secret of the account `key` with the local id `account` from
/// `keyring`. With no id there is nothing to delete under.
///
/// # Errors
///
/// [`Failure::Internal`] for an id that doesn't parse, or the keyring's refusal.
async fn delete_account(
    keyring: &Keyring,
    key: &ItemKey,
    account: Option<&str>,
) -> Result<(), Failure> {
    let Some(account) = account else {
        return Ok(());
    };
    let family = match key {
        ItemKey::Infisical { .. } => {
            keys::infisical_all(account.parse().map_err(|_| Failure::Internal)?)
        }
        ItemKey::Kaneo { .. } => kaneo_family(account.parse().map_err(|_| Failure::Internal)?),
        ItemKey::Linear { .. } => keys::linear_all(account.parse().map_err(|_| Failure::Internal)?),
        ItemKey::AppRow { .. } | ItemKey::ProjectRow { .. } | ItemKey::IssueLinks { .. } => {
            return Ok(());
        }
    };
    keyring.delete_prefix(&family).await.map(drop)
}

/// Deletes moved keys encoded in `sources` for `key` from `keyring` unless `rows` still names them,
/// then clears their cleanup metadata in `shared`.
/// # Errors
/// Returns malformed cleanup metadata, keyring or store failures.
async fn cleanup_sources(
    shared: &Shared,
    keyring: &Keyring,
    rows: &[rows::Row],
    key: &ItemKey,
    sources: &str,
) -> Result<(), ()> {
    let sources: Vec<String> = serde_json::from_str(sources).map_err(|_| ())?;
    for source in sources {
        if !rows
            .iter()
            .any(|row| row.place.key(&row.name).as_str() == source)
        {
            keyring
                .delete(&ensemblr_secrets::Key::new(source))
                .await
                .map_err(|_| ())?;
        }
    }
    commit(shared, |sql| {
        sql.execute(
            "UPDATE fleet_items SET account = NULL WHERE item = ?1",
            [key.to_text()],
        )?;
        Ok(())
    })
    .map_err(|_| ())
}
