//! What a Machine takes from a received item, and what it makes the Fleet's
//! once an exchange has completed (ADR 0259).

use std::collections::BTreeSet;
use std::sync::Arc;

use ensemblr_core::fleet::MachineKey;
use ensemblr_core::fleet::sync::{ItemKey, Meet, Stamp, meet_account, meet_row};
use ensemblr_core::integrations::{InfisicalAccountId, KaneoAccountId, valid_env_name};
use ensemblr_kaneo::pacing::Pacer;
use ensemblr_protocol::{
    Failure, FleetItem, ItemValue, KaneoAccountInfo, KaneoCredentialKind, SecretValue,
};
use ensemblr_secrets::{Key, Secret};
use rusqlite::{Transaction, params};
use tokio::sync::OwnedMutexGuard;

use super::defer::{Pending, defer};
use super::{
    Held, Place, accounts, commit, held, kaneo_family, publish, put, read, stamp_of, still_members,
    value_of,
};
use crate::integrations::kaneo::connect::Claim;
use crate::integrations::keyring::{Keyring, kaneo_key};
use crate::integrations::local::keys;
use crate::integrations::secrets::rows::{self, Place as RowPlace};
use crate::integrations::{infisical, kaneo};
use crate::shared::Shared;

/// What came of the items received in one exchange.
#[derive(Debug, Default)]
pub(in crate::fleet) struct TakenIn {
    /// Whether anything changed here.
    changed: bool,
    /// The names of those that couldn't be applied, or not yet.
    pub(in crate::fleet) left_out: Vec<ItemKey>,
}

impl TakenIn {
    /// Notes how the item `key` went: whether it changed anything, or the
    /// reason it was left out, which names no name and no value.
    fn note(&mut self, key: ItemKey, taken: Result<bool, String>) {
        match taken {
            Ok(changed) => self.changed |= changed,
            Err(reason) => {
                tracing::warn!(kind = key.kind(), %reason, "couldn't take in a shared item");
                self.left_out.push(key);
            }
        }
    }
}

/// Takes in the `items` that `sender` sent `shared`, whose key is `me`,
/// comparing each against what is held at that moment. One that can't be
/// stored keeps its old stamp, so the next exchange brings it again, and holds
/// up no other. A change is passed on to the members.
///
/// # Errors
///
/// When this Machine or `sender` is no longer a member.
pub(in crate::fleet) async fn take_in(
    shared: &Arc<Shared>,
    me: MachineKey,
    sender: Option<MachineKey>,
    items: Vec<FleetItem>,
) -> Result<TakenIn, String> {
    let mut taken = TakenIn::default();
    let (queued, items): (Vec<_>, Vec<_>) = items
        .into_iter()
        .partition(|item| matches!(item.key, ItemKey::Linear { .. } | ItemKey::Kaneo { .. }));
    for item in queued {
        let key = item.key.clone();
        let outcome = if matches!(key, ItemKey::Linear { .. }) {
            super::linear::receive(shared, me, sender, item).await
        } else {
            receive_kaneo(shared, me, sender, item).await
        };
        taken.note(key, outcome);
    }
    {
        let _items = shared.fleet.items.lock().await;
        still_members(shared, me, sender)?;
        for item in items {
            let outcome = if item.key.is_row() {
                take_row(shared, me, &item).await
            } else if matches!(item.key, ItemKey::IssueLinks { .. }) {
                super::links::take_links(shared, me, &item).await
            } else {
                take_account(shared, me, &item, None).await
            };
            taken.note(item.key, outcome);
        }
    }
    if taken.changed {
        publish(shared);
        crate::fleet::share_soon(shared);
    }
    Ok(taken)
}

/// What a received account or list of Issue links comes to here.
pub(super) enum Met {
    /// What is held here stays; whether it took a new stamp.
    Kept(bool),
    /// The received version is to be stored under this stamp.
    Taken(Stamp),
}

/// Decides between the received account or Issue links `item` and what `shared` holds as
/// `me`, and files the next stamp when ours is kept over the Fleet's. The
/// caller holds the items lock.
///
/// # Errors
///
/// When the store or the keyring refuses.
pub(super) async fn meet(shared: &Shared, me: MachineKey, item: &FleetItem) -> Result<Met, String> {
    let mut held = held(shared, me).map_err(|_| "couldn't read what is held here")?;
    let Some(ours) = held.remove(&item.key) else {
        return Ok(Met::Taken(received(item.stamp)));
    };
    let value = if ours.stamp.deleted || item.stamp.deleted {
        None
    } else {
        value_of(shared, &item.key, &ours.place).await?
    };
    if let Some(stamp) = out_of_order(&ours, value.as_ref(), item) {
        return Ok(Met::Taken(stamp));
    }
    let next = |stamp: Stamp| stamp.revision.saturating_add(1);
    match meet_account(Some(&ours.stamp), &item.stamp) {
        Meet::Take => Ok(Met::Taken(received(item.stamp))),
        Meet::KeepNext => {
            let stamp = Stamp {
                revision: next(item.stamp),
                ..ours.stamp
            };
            let account = ours.place.account();
            commit(shared, |sql| {
                put(sql, &item.key, &stamp, account.as_deref())
            })?;
            Ok(Met::Kept(true))
        }
        Meet::Keep | Meet::Mark | Meet::MarkAndTake => Ok(Met::Kept(false)),
    }
}

/// `stamp` as a taken account or list of Issue links is filed: at `revision` 1
/// at least, as [`raise`] stamps its sender's.
///
/// # Remarks
///
/// Only what a Machine had before it shared anything is at 0, where it outlives
/// the Fleet's removal of it. A copy left there by an exchange that broke off
/// would read as this Machine's own and bring back what the sender has removed
/// since.
fn received(stamp: Stamp) -> Stamp {
    Stamp {
        revision: stamp.revision.max(1),
        ..stamp
    }
}

/// The stamp under which the received account `item` replaces `ours`, whose
/// secret is `value`, when the stamps' order alone doesn't decide; `None` when
/// it does. `value` counts only where neither side is a tombstone.
///
/// An account that is Reconnect required gives way to a received one with
/// another credential, whatever the revisions say: that is how signing in on
/// a Machine that never got the refused one repairs the Fleet. With the same
/// credential only the stamps decide, so two members that hold one refused
/// pair don't raise each other's renewal. An account without its secret
/// takes any other version that has one, ahead of its own where either was
/// never shared. One that was refused before it was shared takes any shared
/// version. A tombstone on either side is left to the stamps' order.
///
/// # Remarks
///
/// A repair isn't an act of the user, so a received version that doesn't
/// already win is stored at the held revision with the next renewal (1 where
/// neither was shared). A higher revision would beat a disconnect that hadn't
/// arrived yet (ADR 0259).
fn out_of_order(ours: &Held, value: Option<&ItemValue>, item: &FleetItem) -> Option<Stamp> {
    if ours.stamp.deleted || item.stamp.deleted {
        return None;
    }
    if !ours.usable && ours.stamp.revision == 0 && item.stamp.revision > 0 {
        return Some(item.stamp);
    }
    let empty = value.is_none();
    let unshared = ours.stamp.revision == 0 || item.stamp.revision == 0;
    let repairs =
        !ours.usable && value.and_then(credential) != item.value.as_ref().and_then(credential);
    if !(repairs || (empty && unshared)) {
        return empty.then_some(item.stamp);
    }
    if item.stamp.revision > 0 && item.stamp > ours.stamp {
        return Some(item.stamp);
    }
    Some(Stamp {
        revision: ours.stamp.revision.max(1),
        renewal: ours.stamp.renewal.max(item.stamp.renewal).saturating_add(1),
        ..item.stamp
    })
}

/// The secret of `value` that says which authorization it is: Linear's
/// refresh token, Kaneo's key or session. `None` for any other value.
fn credential(value: &ItemValue) -> Option<&str> {
    match value {
        ItemValue::Linear { refresh_token, .. } => Some(refresh_token.expose()),
        ItemValue::Kaneo { credential, .. } => Some(credential.expose()),
        _ => None,
    }
}

/// Applies the Infisical or Kaneo account `item` in `shared` as `me`, using
/// `kaneo_id` for a claimed Kaneo account. Returns whether anything changed.
///
/// # Errors
///
/// Why it couldn't be read or stored.
async fn take_account(
    shared: &Arc<Shared>,
    me: MachineKey,
    item: &FleetItem,
    kaneo_id: Option<KaneoAccountId>,
) -> Result<bool, String> {
    let stamp = match meet(shared, me, item).await? {
        Met::Kept(changed) => return Ok(changed),
        Met::Taken(stamp) => stamp,
    };
    let item = FleetItem {
        stamp,
        ..item.clone()
    };
    if matches!(item.key, ItemKey::Kaneo { .. }) {
        take_kaneo(shared, &item, kaneo_id).await?;
    } else {
        take_infisical(shared, &item).await?;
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

/// Applies a received row `item` in `shared` as `me`, over what is held here.
/// A row whose value is missing here takes the same version or a higher one
/// that has it, and an unshared one a tombstone too. It takes no lower one: a
/// member that is away may have the Fleet's value, which would then replace
/// one typed on a Machine that joined meanwhile. Returns whether anything
/// changed.
///
/// # Errors
///
/// Why it couldn't be read or stored.
async fn take_row(shared: &Shared, me: MachineKey, item: &FleetItem) -> Result<bool, String> {
    let held = held(shared, me).map_err(|error| error.to_string())?;
    let ours = held.get(&item.key);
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
    let value = match ours.map(|held| &held.place) {
        Some(Place::Row(place)) => {
            read(&shared.integrations.keyring.quiet(), &place.key(&name)).await?
        }
        _ => None,
    };
    let ours = ours.filter(|held| {
        value.is_some()
            || held.stamp.deleted
            || item.stamp.revision < held.stamp.revision
            || (received.is_none() && held.stamp.revision > 0)
    });
    let same = received.is_some_and(|(received, _)| Some(received) == value.as_ref());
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
        Meet::Mark => keep_here(shared, shared_place, name, own.is_some()).await?,
        Meet::MarkAndTake => {
            keep_here(shared, shared_place, name, own.is_some()).await?;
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
async fn forget_value(keyring: &Keyring, key: &Key) {
    if let Err(error) = keyring.delete(key).await {
        tracing::warn!(%error, "couldn't remove a moved row's old value");
    }
}

/// Keeps the value this Machine typed as its own row, marked "Only on this
/// Machine". `already_own` says the row already sits there and only takes the
/// mark; otherwise it is copied out of the shared row at `place`, into each
/// place of this Machine that row covers. The shared row and its stamp stay
/// for the received version to replace, and with them the old keys still to
/// delete.
///
/// # Errors
///
/// Why the keyring or the store refused.
async fn keep_here(
    shared: &Shared,
    place: &RowPlace,
    name: &str,
    already_own: bool,
) -> Result<(), String> {
    let own = place.own_places(shared);
    if own.is_empty() {
        tracing::warn!("a losing typed row has no Project here to keep its copy");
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
    let updated_at = rows::updated_at(shared, place, name)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| "the row is gone".to_owned())?;
    for own in own {
        let held = rows::updated_at(shared, &own, name).map_err(|error| error.to_string())?;
        if held.is_some() {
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
    Ok(())
}

/// After an exchange of `shared` as `me`, makes the Fleet's what is left at
/// `revision` 0: each such item is stamped 1, and an own row moves to where
/// shared rows are. An item among `left_out`, one that still waits to be
/// applied, one that no longer works and one without its value stay as they
/// are: the Fleet's version may not have been heard, and it is met as a
/// joining Machine's only from 0. The first one since the daemon started is
/// told to the apps.
pub(in crate::fleet) async fn raise(
    shared: &Arc<Shared>,
    me: MachineKey,
    left_out: &BTreeSet<ItemKey>,
) {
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
            || !item.usable
            || left_out.contains(&key)
            || crate::state::lock(&shared.fleet.pending_items).contains_key(&key)
            || !matches!(value_of(shared, &key, &item.place).await, Ok(Some(_)))
        {
            continue;
        }
        let stamp = Stamp {
            revision: 1,
            ..item.stamp
        };
        let done = match &item.place {
            Place::Row(own @ RowPlace::Own(_)) => match RowPlace::shared(&key) {
                Some((place, name)) => share_own(shared, own, &place, &name, &key, &stamp).await,
                None => continue,
            },
            place => commit(shared, |sql| {
                put(sql, &key, &stamp, place.account().as_deref())
            }),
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

/// Applies Kaneo `item` from the Fleet of `me` to `shared` in reconnect lock
/// order, without waiting for a lane: a sync holds the account's for as long
/// as it runs. A replacement that finds one busy continues on its own task.
/// What is held here wins at once. `sender` is checked again under the items
/// lock. Returns whether anything changed.
///
/// # Errors
///
/// Returns removal, read or write failures, or an account still pending.
async fn receive_kaneo(
    shared: &Arc<Shared>,
    me: MachineKey,
    sender: Option<MachineKey>,
    item: FleetItem,
) -> Result<bool, String> {
    let ItemKey::Kaneo { address, user } = item.key.clone() else {
        return Ok(false);
    };
    let pending = {
        let _items = shared.fleet.items.lock().await;
        still_members(shared, me, sender)?;
        if let Met::Kept(changed) = meet(shared, me, &item).await? {
            return Ok(changed);
        }
        Pending::new(shared, &item.key)
    };
    if let Some(claim) = kaneo::connect::try_claim(shared, &address, &user)
        && let Ok(budget) = kaneo::call::lane(shared, claim.id).try_lock_owned()
    {
        return apply_kaneo(shared, me, sender, &item, claim, budget).await;
    }
    let applying = Arc::clone(shared);
    defer(shared, pending, async move {
        let claim = kaneo::connect::claim(&applying, &address, &user).await;
        let budget = kaneo::call::lane(&applying, claim.id).lock_owned().await;
        apply_kaneo(&applying, me, sender, &item, claim, budget).await
    })
}

/// Compares and stores Kaneo `item` on `shared` in the Fleet of `me`, under
/// the account's `claim` and call `budget`, and resets its progress and budget
/// after a change. Checks `sender` still belongs. Returns whether it changed.
///
/// # Errors
///
/// Returns removal, read or write failures.
async fn apply_kaneo(
    shared: &Arc<Shared>,
    me: MachineKey,
    sender: Option<MachineKey>,
    item: &FleetItem,
    mut claim: Claim<'_>,
    mut budget: OwnedMutexGuard<Pacer>,
) -> Result<bool, String> {
    let _items = shared.fleet.items.lock().await;
    still_members(shared, me, sender)?;
    let changed = take_account(shared, me, item, Some(claim.id)).await?;
    if changed {
        *claim.progress = kaneo::sync::Progress::default();
        *budget = Pacer::new();
    }
    Ok(changed)
}
