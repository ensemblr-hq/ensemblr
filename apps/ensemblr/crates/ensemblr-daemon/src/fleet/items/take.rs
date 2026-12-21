//! What a Machine takes from a received item, and what it makes the Fleet's
//! once an exchange has completed (ADR 0259).

use std::sync::Arc;

use ensemblr_core::fleet::MachineKey;
use ensemblr_core::fleet::sync::{ItemKey, Meet, Stamp, meet_account, meet_row};
use ensemblr_core::integrations::{InfisicalAccountId, KaneoAccountId, valid_env_name};
use ensemblr_protocol::{
    Failure, FleetItem, ItemValue, KaneoAccountInfo, KaneoCredentialKind, SecretValue,
};
use ensemblr_secrets::{Key, Secret};
use rusqlite::{Transaction, params};

use super::{Held, Place, accounts, commit, held, kaneo_family, publish, put, stamp_of};
use crate::integrations::keyring::{Keyring, kaneo_key};
use crate::integrations::local::keys;
use crate::integrations::secrets::rows::{self, Place as RowPlace};
use crate::integrations::{infisical, kaneo};
use crate::shared::Shared;

/// Takes in the received `items`, comparing each against what is held at
/// that moment. An item that can't be stored keeps its old stamp, so the next
/// exchange brings it again. Returns whether anything changed here.
#[cfg(test)]
pub(in crate::fleet) async fn apply(
    shared: &Arc<Shared>,
    me: MachineKey,
    items: Vec<FleetItem>,
) -> bool {
    apply_complete(shared, me, None, items)
        .await
        .unwrap_or(false)
}

/// Applies `items` for `me` to `shared`, rechecking authenticated `sender` at each write.
/// Returns whether anything changed, refusing to complete while any item is pending.
/// # Errors
/// Returns a failed read, write or deferred authorization.
pub(in crate::fleet) async fn apply_complete(
    shared: &Arc<Shared>,
    me: MachineKey,
    sender: Option<MachineKey>,
    items: Vec<FleetItem>,
) -> Result<bool, String> {
    let (linear, items): (Vec<_>, Vec<_>) = items
        .into_iter()
        .partition(|item| matches!(item.key, ItemKey::Linear { .. }));
    let mut complete = true;
    let mut changed = false;
    for item in linear {
        match super::linear::receive(shared, me, sender, item).await {
            Ok(done) => changed |= done,
            Err(_) => complete = false,
        }
    }
    let (kaneo_items, items): (Vec<_>, Vec<_>) = items
        .into_iter()
        .partition(|item| matches!(item.key, ItemKey::Kaneo { .. }));
    for item in kaneo_items {
        if take_kaneo_serialized(shared, me, sender, &item)
            .await
            .is_err()
        {
            complete = false;
        }
    }
    let lock = shared.fleet.items.lock().await;
    if super::me(shared) != Some(me) || !super::admits_sender(shared, sender) {
        return Err("no longer a member".into());
    }
    for item in items {
        match take(shared, me, &item).await {
            Ok(done) => changed |= done,
            Err(reason) => {
                complete = false;
                tracing::warn!(kind = item.key.kind(), %reason, "couldn't take in a shared item");
            }
        }
    }
    complete &= crate::state::lock(&shared.fleet.pending_items).is_empty();
    drop(lock);
    if changed {
        publish(shared);
    }
    if complete {
        Ok(changed)
    } else {
        Err("not every received item was applied".into())
    }
}

/// Applies one received `item`. Returns whether anything changed.
///
/// # Errors
///
/// Why it couldn't be read or stored, naming no name and no value.
async fn take(shared: &Arc<Shared>, me: MachineKey, item: &FleetItem) -> Result<bool, String> {
    let held = held(shared, me).map_err(|error| error.to_string())?;
    let ours = held.get(&item.key);
    if item.key.is_row() {
        take_row(shared, me, item, ours).await
    } else {
        take_account(shared, item, ours, None).await
    }
}

/// Applies `item` over `ours` in `shared`, using `kaneo_id` for a claimed
/// Kaneo account. Returns whether anything changed.
///
/// # Errors
///
/// Why it couldn't be stored.
async fn take_account(
    shared: &Arc<Shared>,
    item: &FleetItem,
    ours: Option<&Held>,
    kaneo_id: Option<KaneoAccountId>,
) -> Result<bool, String> {
    if matches!(item.key, ItemKey::Linear { .. }) {
        return Ok(false);
    }
    match meet_account(ours.map(|held| &held.stamp), &item.stamp) {
        Meet::Take => {}
        Meet::KeepNext => {
            let Some(ours) = ours else { return Ok(false) };
            let account = match &ours.place {
                Place::Linear(id) => id.to_string(),
                Place::Infisical(id) => id.to_string(),
                Place::Kaneo(id) => id.to_string(),
                Place::Row(_) | Place::Gone => return Ok(false),
            };
            let stamp = Stamp {
                revision: item.stamp.revision.saturating_add(1),
                ..ours.stamp
            };
            commit(shared, |sql| put(sql, &item.key, &stamp, Some(&account)))?;
            return Ok(true);
        }
        Meet::Keep | Meet::Mark | Meet::MarkAndTake => return Ok(false),
    }
    match (&item.key, &item.value) {
        (ItemKey::Infisical { .. }, _) => take_infisical(shared, item).await?,
        (ItemKey::Kaneo { .. }, _) => take_kaneo(shared, item, kaneo_id).await?,
        _ => return Ok(false),
    }
    Ok(true)
}

/// The local id an account `key` is filed under: the one of the account with
/// that name, else the one a stale stamp still names, else `None`.
fn account_id(shared: &Shared, key: &ItemKey) -> Result<Option<String>, String> {
    if let Some(account) = accounts(shared)
        .map_err(|_| "couldn't read accounts")?
        .into_iter()
        .find(|held| held.key == *key)
    {
        return Ok(Some(account.id));
    }
    let stale = shared
        .state
        .store()
        .read(|sql| stamp_of(sql, key))
        .map_err(|error| error.to_string())?;
    Ok(stale.and_then(|(_, account)| account))
}

/// Stores a received Infisical `item`, a tombstone removing the account,
/// without logging in.
///
/// # Errors
///
/// Why the keyring or the store refused.
async fn take_infisical(shared: &Arc<Shared>, item: &FleetItem) -> Result<(), String> {
    let ItemKey::Infisical {
        site_url,
        client_id,
    } = &item.key
    else {
        return Ok(());
    };
    let keyring = shared.integrations.keyring.quiet();
    let known: Option<InfisicalAccountId> = account_id(shared, &item.key)?
        .map(|id| id.parse())
        .transpose()
        .map_err(|_| "invalid account id")?;
    if item.stamp.deleted {
        let Some(id) = known else {
            return commit(shared, |sql| put(sql, &item.key, &item.stamp, None));
        };
        keyring
            .delete_prefix_and_commit(&keys::infisical_all(id), || {
                commit(shared, |sql| {
                    infisical::account::delete_rows(sql, id)?;
                    put(sql, &item.key, &item.stamp, None)
                })
                .map_err(|_| Failure::Internal)
            })
            .await
            .map_err(|failure| failure.to_string())?;
        infisical::account::forget_token(shared, id);
        return Ok(());
    }
    let Some(ItemValue::Infisical {
        label,
        added_at,
        client_secret,
    }) = &item.value
    else {
        return Err("the item holds no Machine Identity".to_owned());
    };
    let id = known.unwrap_or_else(|| InfisicalAccountId::from_uuid(uuid::Uuid::now_v7()));
    keyring
        .set_and_commit(
            &keys::infisical_client_secret(id),
            &format!("Infisical {label}"),
            &Secret::from(client_secret.expose().to_owned()),
            || {
                commit(shared, |sql| {
                    sql.execute(
                        "INSERT INTO infisical_accounts \
                         (id, label, site_url, client_id, checked_at, check_failure, added_at) \
                         VALUES (?1, ?2, ?3, ?4, NULL, NULL, ?5) ON CONFLICT (id) DO UPDATE SET \
                         label = excluded.label, checked_at = NULL, check_failure = NULL, \
                         added_at = excluded.added_at",
                        params![id.to_string(), label, site_url, client_id, added_at],
                    )?;
                    put(sql, &item.key, &item.stamp, Some(&id.to_string()))
                })
                .map_err(|_| Failure::Internal)
            },
        )
        .await
        .map_err(|failure| failure.to_string())?;
    infisical::account::forget_token(shared, id);
    Ok(())
}

/// Stores Kaneo `item` in `shared`, using the id `assigned` by its claim
/// when new, or removes the account for a tombstone. Returns the store result.
///
/// # Errors
///
/// Why the keyring or the store refused, or why the item isn't the account it
/// names.
async fn take_kaneo(
    shared: &Arc<Shared>,
    item: &FleetItem,
    assigned: Option<KaneoAccountId>,
) -> Result<(), String> {
    let ItemKey::Kaneo { address, user } = &item.key else {
        return Ok(());
    };
    let keyring = shared.integrations.keyring.quiet();
    let known: Option<KaneoAccountId> = account_id(shared, &item.key)?
        .map(|id| id.parse())
        .transpose()
        .map_err(|_| "invalid account id")?;
    if item.stamp.deleted {
        let Some(id) = known else {
            return commit(shared, |sql| put(sql, &item.key, &item.stamp, None));
        };
        return keyring
            .delete_prefix_and_commit(&kaneo_family(id), || {
                commit(shared, |sql| {
                    kaneo::accounts::delete_rows(sql, id)?;
                    put(sql, &item.key, &item.stamp, None)
                })
                .map_err(|_| Failure::Internal)
            })
            .await
            .map_err(|failure| failure.to_string());
    }
    let Some(ItemValue::Kaneo {
        account,
        credential_kind,
        credential,
    }) = &item.value
    else {
        return Err("the item holds no Kaneo account".to_owned());
    };
    if account.address != *address || account.user.id != *user {
        return Err("the item holds another account than it names".to_owned());
    }
    let id = known
        .or(assigned)
        .unwrap_or_else(|| KaneoAccountId::from_uuid(uuid::Uuid::now_v7()));
    let info = KaneoAccountInfo {
        id,
        ..(**account).clone()
    };
    store_kaneo(shared, &keyring, &info, *credential_kind, credential, item)
        .await
        .map_err(|failure| failure.to_string())
}

/// Keeps `info`'s account with its `credential` of `kind` and the stamp of
/// `item`, and forgets credentials it had for other endpoints.
///
/// # Errors
///
/// Returns keyring or storage failures, leaving the account as it was.
async fn store_kaneo(
    shared: &Shared,
    keyring: &Keyring,
    info: &KaneoAccountInfo,
    kind: KaneoCredentialKind,
    credential: &SecretValue,
    item: &FleetItem,
) -> Result<(), Failure> {
    let key = kaneo_key(info.id, &info.api_address);
    keyring
        .set_and_commit(
            &key,
            "Kaneo",
            &Secret::from(credential.expose().to_owned()),
            || {
                kaneo::accounts::save(shared, info, kind, |sql| {
                    put(sql, &item.key, &item.stamp, Some(&info.id.to_string()))
                })
            },
        )
        .await?;
    if let Err(error) = keyring
        .delete_prefix_except(&kaneo_family(info.id), &key)
        .await
    {
        tracing::warn!(%error, "couldn't remove obsolete Kaneo endpoint credentials");
    }
    Ok(())
}

/// Returns whether the row `name` held as `ours` has the `received` value;
/// `false` when nothing is held or nothing was received.
///
/// # Errors
///
/// When the value held here can't be read.
async fn same_row(
    shared: &Shared,
    ours: Option<&Held>,
    name: &str,
    received: Option<&SecretValue>,
) -> Result<bool, String> {
    let Some(Place::Row(place)) = ours.map(|held| &held.place) else {
        return Ok(false);
    };
    let held = shared
        .integrations
        .keyring
        .quiet()
        .get(&place.key(name))
        .await
        .map_err(|_| "the value held here couldn't be read")?;
    Ok(held
        .as_ref()
        .and_then(Secret::as_str)
        .is_some_and(|held| received.is_some_and(|value| value.expose() == held)))
}

/// Keeps our version of the row `key` at the next revision, `stamp`: the
/// Machine's `own` row moves to the shared place and name `to`, and a row
/// already there only takes the stamp.
///
/// # Errors
///
/// Why the keyring or the store refused.
async fn keep_row_next(
    shared: &Shared,
    own: Option<RowPlace>,
    to: (&RowPlace, &str),
    key: &ItemKey,
    stamp: &Stamp,
) -> Result<(), String> {
    match own {
        Some(own) => share_own(shared, &own, to.0, to.1, key, stamp).await,
        None => commit(shared, |sql| put(sql, key, stamp, None)),
    }
}

/// Applies a received row `item` over `ours`. Returns whether anything
/// changed.
///
/// # Errors
///
/// Why it couldn't be read or stored.
async fn take_row(
    shared: &Shared,
    me: MachineKey,
    item: &FleetItem,
    ours: Option<&Held>,
) -> Result<bool, String> {
    let Some((shared_place, name)) = RowPlace::shared(&item.key) else {
        return Ok(false);
    };
    valid_env_name(&name).map_err(|_| "its name isn't a variable's".to_owned())?;
    let received = match (&item.value, item.stamp.deleted) {
        (Some(ItemValue::Row { value, updated_at }), false) => Some((value, updated_at.as_str())),
        (_, true) => None,
        _ => return Err("the item holds no Secret row".to_owned()),
    };
    let own = match ours.map(|held| &held.place) {
        Some(Place::Row(place @ RowPlace::Own(_))) => Some(place.clone()),
        _ => None,
    };
    let check_value =
        received.is_some() || (own.is_some() && ours.is_some_and(|held| held.stamp.revision == 0));
    let ours = if check_value {
        with_value(shared, ours, &name).await?
    } else {
        ours
    };
    let same = if received.is_none() {
        false
    } else {
        same_row(shared, ours, &name, received.map(|(value, _)| value)).await?
    };
    let met = meet_row(ours.map(|held| (&held.stamp, same)), &item.stamp, me);
    apply_row(
        shared,
        met,
        (&shared_place, &name),
        received,
        item,
        ours,
        own,
    )
    .await
}

/// `ours` while the keyring holds the value of its row `name`: a row whose
/// value is missing counts as not held. Anything but a row passes through.
///
/// # Errors
///
/// When the value couldn't be read.
async fn with_value<'a>(
    shared: &Shared,
    ours: Option<&'a Held>,
    name: &str,
) -> Result<Option<&'a Held>, String> {
    let Some(Place::Row(place)) = ours.map(|held| &held.place) else {
        return Ok(ours);
    };
    let value = shared
        .integrations
        .keyring
        .quiet()
        .get(&place.key(name))
        .await
        .map_err(|_| "the value held here couldn't be read")?;
    Ok(value.and(ours))
}

/// Does what `met` decided with the received row `item`, whose shared place
/// and name are `to`: `received` is its value and `updated_at`, `ours` what
/// is held here and `own` the Machine's own row, if that is what is held.
/// Returns whether anything changed.
///
/// # Errors
///
/// Why the keyring or the store refused.
async fn apply_row(
    shared: &Shared,
    met: Meet,
    to: (&RowPlace, &str),
    received: Option<(&SecretValue, &str)>,
    item: &FleetItem,
    ours: Option<&Held>,
    own: Option<RowPlace>,
) -> Result<bool, String> {
    let (shared_place, name) = to;
    match met {
        Meet::Keep => return Ok(false),
        Meet::Take => write_shared(shared, shared_place, name, received, item, own).await?,
        Meet::KeepNext => {
            let Some(ours) = ours else { return Ok(false) };
            let stamp = Stamp {
                revision: item.stamp.revision.saturating_add(1),
                ..ours.stamp
            };
            keep_row_next(shared, own, to, &item.key, &stamp).await?;
        }
        Meet::Mark => keep_here(shared, shared_place, name, &item.key, own.is_some()).await?,
        Meet::MarkAndTake => {
            keep_here(shared, shared_place, name, &item.key, own.is_some()).await?;
            write_shared(shared, shared_place, name, received, item, None).await?;
        }
    }
    Ok(true)
}

/// Stores the `received` value and its `updated_at` as the shared row `name`
/// at `place`, or with `None` removes it, and files `item`'s stamp. `own` is
/// the Machine's own row that becomes this one, which is removed.
///
/// # Errors
///
/// Why the keyring or the store refused.
async fn write_shared(
    shared: &Shared,
    place: &RowPlace,
    name: &str,
    received: Option<(&SecretValue, &str)>,
    item: &FleetItem,
    own: Option<RowPlace>,
) -> Result<(), String> {
    let keyring = shared.integrations.keyring.quiet();
    let label = format!("Secret {name}");
    let commit_row = |sql: &Transaction<'_>, value: Option<(u32, &str)>| {
        match value {
            Some((length, updated_at)) => {
                rows::upsert(sql, place, name, length, updated_at, false)?;
            }
            None => rows::remove(sql, place, name)?,
        }
        if let Some(own) = &own {
            rows::remove(sql, own, name)?;
        }
        put(sql, &item.key, &item.stamp, None)?;
        if let Some(own) = &own {
            super::record_source(sql, &item.key, &own.key(name))?;
        }
        Ok(())
    };
    match received {
        Some((value, updated_at)) => {
            let secret = Secret::from(value.expose().to_owned());
            let length = rows::length(&secret);
            keyring
                .set_and_commit(&place.key(name), &label, &secret, || {
                    commit(shared, |sql| commit_row(sql, Some((length, updated_at))))
                        .map_err(|_| Failure::Internal)
                })
                .await
        }
        None => {
            keyring
                .delete_and_commit(&place.key(name), &label, || {
                    commit(shared, |sql| commit_row(sql, None)).map_err(|_| Failure::Internal)
                })
                .await
        }
    }
    .map_err(|failure| failure.to_string())?;
    if let Some(own) = &own {
        forget_value(&keyring, &own.key(name)).await;
    }
    Ok(())
}

/// Makes the Machine's own row `name` at `own` the shared one at `place`,
/// filed under `key` with `stamp`.
///
/// # Errors
///
/// Why the keyring or the store refused.
async fn share_own(
    shared: &Shared,
    own: &RowPlace,
    place: &RowPlace,
    name: &str,
    key: &ItemKey,
    stamp: &Stamp,
) -> Result<(), String> {
    let keyring = shared.integrations.keyring.quiet();
    let value = keyring
        .get(&own.key(name))
        .await
        .map_err(|failure| failure.to_string())?
        .ok_or_else(|| "the row has no value".to_owned())?;
    let updated_at =
        rows::updated_at(shared, own, name).ok_or_else(|| "the row is gone".to_owned())?;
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
async fn forget_value(keyring: &Keyring, key: &Key) {
    if let Err(error) = keyring.delete(key).await {
        tracing::warn!(%error, "couldn't remove a moved row's old value");
    }
}

/// Keeps the value this Machine typed as its own row, marked "Only on this
/// Machine". `already_own` says the row already sits there and only takes the
/// mark; otherwise it is copied out of the shared row at `place`, into each
/// place of this Machine that row covers, and `key`'s stamp is dropped.
///
/// # Errors
///
/// Why the keyring or the store refused.
async fn keep_here(
    shared: &Shared,
    place: &RowPlace,
    name: &str,
    key: &ItemKey,
    already_own: bool,
) -> Result<(), String> {
    let own = place.own_places(shared);
    if own.is_empty() {
        tracing::warn!(
            kind = key.kind(),
            "a losing typed row has no Project here to keep its copy"
        );
    }
    if already_own {
        return commit(shared, |sql| {
            own.iter()
                .try_for_each(|own| rows::mark(sql, own, name, true))
        });
    }
    let keyring = shared.integrations.keyring.quiet();
    let value = keyring
        .get(&place.key(name))
        .await
        .map_err(|failure| failure.to_string())?
        .ok_or_else(|| "the row has no value".to_owned())?;
    let updated_at =
        rows::updated_at(shared, place, name).ok_or_else(|| "the row is gone".to_owned())?;
    for own in own {
        if rows::updated_at(shared, &own, name).is_some() {
            continue;
        }
        keyring
            .set_and_commit(&own.key(name), &format!("Secret {name}"), &value, || {
                commit(shared, |sql| {
                    rows::upsert(sql, &own, name, rows::length(&value), &updated_at, true)
                })
                .map_err(|_| Failure::Internal)
            })
            .await
            .map_err(|failure| failure.to_string())?;
    }
    commit(shared, |sql| {
        rows::remove(sql, place, name)?;
        sql.execute("DELETE FROM fleet_items WHERE item = ?1", [key.to_text()])?;
        Ok(())
    })?;
    forget_value(&keyring, &place.key(name)).await;
    Ok(())
}

/// After an exchange of `shared` as `me`, makes the Fleet's what is left at
/// `revision` 0: each such item is stamped 1, and an own row moves to where
/// shared rows are. The first one since the daemon started is told to the
/// apps.
pub(in crate::fleet) async fn raise(shared: &Arc<Shared>, me: MachineKey) {
    let lock = shared.fleet.items.lock().await;
    if super::me(shared) != Some(me) {
        return;
    }
    let held = match held(shared, me) {
        Ok(held) => held,
        Err(error) => {
            tracing::warn!(%error, "couldn't read what this Machine shares");
            return;
        }
    };
    let mut raised = !shared
        .fleet
        .synced
        .swap(true, std::sync::atomic::Ordering::Relaxed);
    for (key, item) in held {
        if item.stamp.revision != 0
            || (matches!(key, ItemKey::Linear { .. })
                && item.stamp.fresh == super::linear::INSTALLING_FRESH)
            || crate::state::lock(&shared.fleet.pending_items).contains_key(&key)
        {
            continue;
        }
        let stamp = Stamp {
            revision: 1,
            ..item.stamp
        };
        let done = match &item.place {
            Place::Linear(id) => {
                commit(shared, |sql| put(sql, &key, &stamp, Some(&id.to_string())))
            }
            Place::Infisical(id) => {
                commit(shared, |sql| put(sql, &key, &stamp, Some(&id.to_string())))
            }
            Place::Kaneo(id) => commit(shared, |sql| put(sql, &key, &stamp, Some(&id.to_string()))),
            Place::Row(own @ RowPlace::Own(_)) => match RowPlace::shared(&key) {
                Some((place, name)) => share_own(shared, own, &place, &name, &key, &stamp).await,
                None => continue,
            },
            Place::Row(_) | Place::Gone => commit(shared, |sql| put(sql, &key, &stamp, None)),
        };
        match done {
            Ok(()) => raised = true,
            Err(reason) => {
                tracing::warn!(kind = key.kind(), %reason, "couldn't share an item");
            }
        }
    }
    drop(lock);
    if raised {
        publish(shared);
    }
}

/// Applies Kaneo `item` from `me` to `shared` in reconnect lock order and
/// resets its progress and call budget after a credential replacement.
/// Checks `sender` under the items lock and returns whether it changed.
/// # Errors
/// Returns removal, read or write failures.
async fn take_kaneo_serialized(
    shared: &Arc<Shared>,
    me: MachineKey,
    sender: Option<MachineKey>,
    item: &FleetItem,
) -> Result<bool, String> {
    let ItemKey::Kaneo { address, user } = &item.key else {
        return Ok(false);
    };
    let mut claim = kaneo::connect::claim(shared, address, user).await;
    let lane = kaneo::call::lane(shared, claim.id);
    let mut budget = lane.lock().await;
    let guard = shared.fleet.items.lock().await;
    if super::me(shared) != Some(me) || !super::admits_sender(shared, sender) {
        return Err("no longer a member".into());
    }
    let outcome = match held(shared, me) {
        Ok(held) => take_account(shared, item, held.get(&item.key), Some(claim.id)).await,
        Err(_) => Err("couldn't read accounts".to_owned()),
    };
    if matches!(outcome, Ok(true)) {
        *claim.progress = kaneo::sync::Progress::default();
        *budget = ensemblr_kaneo::pacing::Pacer::new();
    }
    drop(guard);
    if matches!(outcome, Ok(true)) {
        publish(shared);
        crate::fleet::share_soon(shared);
    }
    if outcome.is_err() {
        tracing::warn!("couldn't take in a shared Kaneo account");
    }
    outcome
}
