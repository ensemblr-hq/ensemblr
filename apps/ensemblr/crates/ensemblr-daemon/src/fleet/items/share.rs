//! Making what this Machine had before it shared anything the Fleet's
//! (ADR 0259).

use std::sync::Arc;
use std::sync::atomic::Ordering;

use ensemblr_core::fleet::sync::{ItemKey, Stamp};
use ensemblr_protocol::Failure;
use ensemblr_secrets::Key;

use super::{Held, Place, commit, publish, put, value_of};
use crate::integrations::keyring::Keyring;
use crate::integrations::secrets::rows::{self, Place as RowPlace};
use crate::shared::Shared;

/// Makes the Fleet's the `item` under `key` that `shared` has never shared: it
/// is stamped 1 in the store, and an own row moves to where shared rows are.
/// Answers it as it is held from then on; `None` for one that waits for a
/// received version of itself, one without its value and one the store or the
/// keyring refused, which stay as they are. The caller holds the items lock.
pub(super) async fn share(shared: &Shared, key: &ItemKey, item: &Held) -> Option<Held> {
    if crate::state::lock(&shared.fleet.pending_items).contains_key(key)
        || !matches!(value_of(shared, key, &item.place).await, Ok(Some(_)))
    {
        return None;
    }
    let stamp = Stamp {
        revision: 1,
        ..item.stamp
    };
    let done = if let Place::Row(own @ RowPlace::Own(_)) = &item.place {
        let (place, name) = RowPlace::shared(key)?;
        share_own(shared, own, (&place, &name), key, &stamp)
            .await
            .map(|()| Place::Row(place))
    } else {
        let account = item.place.account();
        commit(shared, |sql| put(sql, key, &stamp, account.as_deref())).map(|()| item.place.clone())
    };
    match done {
        Ok(place) => Some(Held {
            stamp,
            place,
            usable: item.usable,
        }),
        Err(reason) => {
            tracing::warn!(kind = key.kind(), %reason, "couldn't share an item");
            None
        }
    }
}

/// Notes in `shared` that an exchange has completed, and tells the apps about
/// the first one since the daemon started.
pub(in crate::fleet) fn completed(shared: &Arc<Shared>) {
    if super::me(shared).is_some() && !shared.fleet.synced.swap(true, Ordering::Relaxed) {
        publish(shared);
    }
}

/// Makes the Machine's own row `name` at `own` the shared one at `place`,
/// filed under `key` with `stamp`.
///
/// # Errors
///
/// Why the keyring or the store refused.
pub(super) async fn share_own(
    shared: &Shared,
    own: &RowPlace,
    (place, name): (&RowPlace, &str),
    key: &ItemKey,
    stamp: &Stamp,
) -> Result<(), String> {
    let keyring = shared.integrations.keyring.quiet();
    let value = keyring
        .get(&own.key(name))
        .await
        .map_err(|failure| failure.to_string())?
        .ok_or_else(|| "the row has no value".to_owned())?;
    let updated_at = rows::updated_at(shared, own, name)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| "the row is gone".to_owned())?;
    keyring
        .set_and_commit(&place.key(name), &format!("Secret {name}"), &value, || {
            commit(shared, |sql| {
                rows::upsert(sql, place, name, rows::length(&value), &updated_at, false)?;
                rows::remove(sql, own, name)?;
                put(sql, key, stamp, None)?;
                super::record_source(sql, key, &own.key(name))
            })
            .map_err(|_| Failure::Internal)
        })
        .await
        .map_err(|failure| failure.to_string())?;
    forget_value(&keyring, &own.key(name)).await;
    Ok(())
}

/// Removes a value no row names any more, logging a failure.
pub(super) async fn forget_value(keyring: &Keyring, key: &Key) {
    if let Err(error) = keyring.delete(key).await {
        tracing::warn!(%error, "couldn't remove a moved row's old value");
    }
}
