//! What a Machine that leaves the Fleet forgets (ADR 0259): first the tables,
//! then the keyring.

use std::collections::BTreeSet;

use ensemblr_core::fleet::FleetList;
use ensemblr_core::fleet::sync::ItemKey;
use ensemblr_core::integrations::{InfisicalAccountId, KaneoAccountId, LinearAccountId};
use ensemblr_protocol::Failure;

use super::{accounts, commit, kaneo_family, stamps};
use crate::fleet::store::insert_list;
use crate::integrations::keyring::Keyring;
use crate::integrations::local::keys;
use crate::integrations::secrets::rows::{self, Place as RowPlace};
use crate::integrations::{infisical, kaneo, linear};
use crate::shared::Shared;
use crate::store::StoreError;

/// The first step of leaving, in one transaction: the list that removes this
/// Machine is stored, and every shared account, its caches and every shared
/// row leave the tables. From then on nothing finds a shared token. The
/// stamps of what has a value in the keyring stay, to name what
/// [`leftovers`] deletes. Returns the lock on items, which the caller holds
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
        for (key, (stamp, account)) in &stamps {
            if stamp.deleted {
                sql.execute("DELETE FROM fleet_items WHERE item = ?1", [key.to_text()])?;
            }
            let Some(account) = account else { continue };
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
                ItemKey::AppRow { .. } | ItemKey::ProjectRow { .. } => {}
            }
        }
        rows::remove_shared(sql)
    })?;
    Ok(turn)
}

/// Deletes from the keyring the values of what a stamp names and the tables
/// no longer hold, and then those stamps: the second step of leaving, run
/// again by the upkeep for as long as the keyring refused. It opens no
/// keyring.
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
    let accounts: BTreeSet<String> = accounts(shared).into_iter().map(|held| held.id).collect();
    for (key, (stamp, account)) in stamps {
        if stamp.deleted {
            continue;
        }
        let linear = matches!(key, ItemKey::Linear { .. });
        let held = account.as_ref().is_some_and(|id| {
            accounts.contains(id) || (linear && linear::accounts::has(shared, id))
        });
        let deleted = match (&key, RowPlace::shared(&key)) {
            (_, Some((place, name))) => {
                if rows.iter().any(|row| row.is(&place, &name)) {
                    continue;
                }
                keyring.delete(&place.key(&name)).await
            }
            _ if held => continue,
            _ => match delete_account(&keyring, &key, account.as_deref()).await {
                Some(done) => done,
                None => Ok(()),
            },
        };
        match deleted {
            Ok(()) => {
                if let Err(reason) = commit(shared, |sql| {
                    sql.execute("DELETE FROM fleet_items WHERE item = ?1", [key.to_text()])?;
                    Ok(())
                }) {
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

/// Deletes every secret of the account `key` with the local id `account`;
/// `None` when there is no such id to delete under.
async fn delete_account(
    keyring: &Keyring,
    key: &ItemKey,
    account: Option<&str>,
) -> Option<Result<(), Failure>> {
    let account = account?;
    let family = match key {
        ItemKey::Infisical { .. } => keys::infisical_all(account.parse().ok()?),
        ItemKey::Kaneo { .. } => kaneo_family(account.parse().ok()?),
        ItemKey::Linear { .. } => keys::linear_all(account.parse().ok()?),
        ItemKey::AppRow { .. } | ItemKey::ProjectRow { .. } => return None,
    };
    Some(keyring.delete_prefix(&family).await.map(drop))
}
