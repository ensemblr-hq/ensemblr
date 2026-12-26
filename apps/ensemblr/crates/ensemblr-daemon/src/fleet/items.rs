//! What this Machine shares with its Fleet (ADR 0259, 0276): the accounts,
//! Secret rows and Issue links it holds as items, what it takes from a received one, and what
//! leaving forgets.
//!
//! An item's stamp is in `fleet_items`, a tombstone's too. A shared row sits
//! under `fleet_app` or under a Project's `origin`; what a Machine had before
//! it shared anything has no stamp and travels at `revision` 0 from where it
//! is. A repository's Issue links are in `issue_links` and are no secret.
//! Every other value is in the keyring only, and everything here reaches it through
//! [`Keyring::quiet`](crate::integrations::keyring::Keyring::quiet), so no
//! other Machine's call puts up a prompt.
//!
//! `Fleet::items` is held over a keyring write and its transaction, and never
//! over a network call.

mod defer;
mod leave;
mod linear;
mod links;
mod take;
#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use ensemblr_core::fleet::MachineKey;
use ensemblr_core::fleet::sync::{ItemKey, Stamp, compare};
use ensemblr_core::integrations::{
    InfisicalAccountId, KaneoAccountId, LinearAccountId, SecretScope,
};
use ensemblr_protocol::{FleetItem, ItemValue, KaneoAccountState, SecretValue};
use ensemblr_secrets::Key;
use rusqlite::{Connection, OptionalExtension as _, Transaction, params};

pub(super) use leave::{forget, leftovers};
pub(super) use take::{raise, take_in};

use crate::integrations::keyring::{Keyring, kaneo_key};
use crate::integrations::local::keys;
use crate::integrations::secrets::rows::{self, Place as RowPlace};
use crate::integrations::{
    feed, infisical, kaneo, linear as tracker, links as issue_links, trackers,
};
use crate::shared::Shared;
use crate::store::StoreError;

/// Where this Machine holds an item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Place {
    /// A Linear organization.
    Linear(LinearAccountId),
    /// An Infisical account.
    Infisical(InfisicalAccountId),
    /// A Kaneo account.
    Kaneo(KaneoAccountId),
    /// A Secret row: shared, or still the Machine's own.
    Row(RowPlace),
    /// The Issue links picked for a repository, which its key alone names.
    Links,
    /// Nowhere: the stamp is a tombstone.
    Gone,
}

impl Place {
    /// The local id of the account here, as `fleet_items` keeps it; `None`
    /// for a row, Issue links and a tombstone.
    fn account(&self) -> Option<String> {
        match self {
            Self::Linear(id) => Some(id.to_string()),
            Self::Infisical(id) => Some(id.to_string()),
            Self::Kaneo(id) => Some(id.to_string()),
            Self::Row(_) | Self::Links | Self::Gone => None,
        }
    }
}

/// One item this Machine holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Held {
    /// Which version it is.
    pub(crate) stamp: Stamp,
    /// Where it is.
    pub(crate) place: Place,
    /// Whether it still works: `false` for an account that is Reconnect
    /// required, which is offered to no member.
    pub(crate) usable: bool,
}

/// This Machine's key while it is a member of a Fleet, else `None`. Read from
/// the list of `shared`, so it needs no keyring.
pub(crate) fn me(shared: &Shared) -> Option<MachineKey> {
    let list = shared.fleet.list();
    if list.members.is_empty() {
        return None;
    }
    let key = shared
        .fleet
        .secret()
        .map(|secret| secret.public())
        .or_else(|| {
            let environment = crate::environment::facts(shared).environment;
            list.members
                .values()
                .find(|member| member.environment == environment)
                .map(|member| member.key)
        })?;
    (!list.removed.contains_key(&key)).then_some(key)
}

/// The stamp `fleet_items` holds for `key`, with the account id beside it.
///
/// # Errors
///
/// When the table can't be read or the stamp isn't one.
fn stamp_of(
    sql: &Connection,
    key: &ItemKey,
) -> Result<Option<(Stamp, Option<String>)>, StoreError> {
    let row = sql
        .query_row(
            "SELECT stamp, account FROM fleet_items WHERE item = ?1",
            [key.to_text()],
            |row| Ok((row.get::<_, String>(0)?, row.get::<_, Option<String>>(1)?)),
        )
        .optional()?;
    row.map(|(stamp, account)| {
        let stamp =
            serde_json::from_str(&stamp).map_err(|error| StoreError::Encode(error.to_string()))?;
        Ok((stamp, account))
    })
    .transpose()
}

/// Files `stamp` for `key`, and the local id of the `account` it names.
///
/// # Errors
///
/// When the table can't be written.
fn put(
    sql: &Transaction<'_>,
    key: &ItemKey,
    stamp: &Stamp,
    account: Option<&str>,
) -> Result<(), StoreError> {
    let stamp =
        serde_json::to_string(stamp).map_err(|error| StoreError::Encode(error.to_string()))?;
    sql.execute(
        "INSERT INTO fleet_items (item, stamp, account) VALUES (?1, ?2, ?3) \
         ON CONFLICT (item) DO UPDATE SET stamp = excluded.stamp, account = CASE WHEN ?4 THEN COALESCE(excluded.account, fleet_items.account) ELSE excluded.account END",
        params![key.to_text(), stamp, account, key.is_row()],
    )?;
    Ok(())
}

/// A change the user made to a shared item: a connect, a disconnect, a set or
/// a delete, or Issue links picked or dropped.
#[derive(Debug, Clone)]
pub(crate) struct Change {
    /// What changed.
    pub(crate) key: ItemKey,
    /// This Machine, from [`me`]; `None` outside a Fleet, where nothing is
    /// stamped.
    pub(crate) me: Option<MachineKey>,
    /// Whether it was disconnected or deleted.
    pub(crate) deleted: bool,
    /// The credential's age, or when Issue links were picked
    /// ([`Stamp::fresh`]); 0 for a row.
    pub(crate) fresh: i64,
    /// Whether this change replaces an item already held before it was stamped.
    pub(crate) existing: bool,
}

impl Change {
    /// Stamps this change at the next `revision`, in the transaction `sql`
    /// that makes it. `account` is the local id of the account it leaves.
    ///
    /// # Errors
    ///
    /// When the stamps can't be read or written.
    pub(crate) fn record(
        &self,
        sql: &Transaction<'_>,
        account: Option<&str>,
    ) -> Result<(), StoreError> {
        let Some(me) = self.me else {
            return Ok(());
        };
        let revision = stamp_of(sql, &self.key)?.map_or(u64::from(self.existing), |(stamp, _)| {
            stamp.revision.max(u64::from(self.existing))
        });
        let stamp = Stamp {
            revision: revision.saturating_add(1),
            deleted: self.deleted,
            renewal: 0,
            fresh: self.fresh,
            by: me,
        };
        put(sql, &self.key, &stamp, account)
    }
}

/// Whether `sql` holds a stamp for `key`, a tombstone's too.
///
/// # Errors
///
/// When the table can't be read.
pub(crate) fn stamped(sql: &Connection, key: &ItemKey) -> Result<bool, StoreError> {
    Ok(stamp_of(sql, key)?.is_some())
}

/// Every stamp, by item.
///
/// # Errors
///
/// When the table can't be read.
fn stamps(shared: &Shared) -> Result<BTreeMap<ItemKey, (Stamp, Option<String>)>, StoreError> {
    shared.state.store().read(|sql| {
        let mut statement = sql.prepare("SELECT item, stamp, account FROM fleet_items")?;
        let rows = statement.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, Option<String>>(2)?,
            ))
        })?;
        let mut stamps = BTreeMap::new();
        for row in rows {
            let (item, stamp, account) = row?;
            {
                let key = ItemKey::from_text(&item)
                    .ok_or_else(|| StoreError::Encode("invalid item key".into()))?;
                let stamp = serde_json::from_str(&stamp)
                    .map_err(|error| StoreError::Encode(error.to_string()))?;
                stamps.insert(key, (stamp, account));
            }
        }
        Ok(stamps)
    })
}

/// An account this Machine has, whether shared or not.
struct Account {
    /// What it is named by.
    key: ItemKey,
    /// Its local id, as `fleet_items` keeps it.
    id: String,
    /// Where it is.
    place: Place,
    /// Its credential's age.
    fresh: i64,
    /// Whether it still works, as [`Held::usable`].
    usable: bool,
}

/// The age of a Kaneo credential that expires at `expires_at`: an API key,
/// which doesn't expire, beats a session.
pub(crate) fn kaneo_fresh(expires_at: Option<i64>) -> i64 {
    expires_at.unwrap_or(i64::MAX)
}

/// Returns the Linear, Infisical and Kaneo accounts of `shared`.
/// # Errors
/// Returns failed account reads and decoding errors.
fn accounts(shared: &Shared) -> Result<Vec<Account>, StoreError> {
    let infisical = infisical::account::try_identities(shared)?
        .into_iter()
        .map(|identity| Account {
            key: ItemKey::Infisical {
                site_url: identity.site_url,
                client_id: identity.client_id,
            },
            id: identity.id.to_string(),
            place: Place::Infisical(identity.id),
            fresh: identity.added_at,
            usable: true,
        });
    let kaneo = kaneo::accounts::try_all(shared)?
        .into_iter()
        .map(|account| Account {
            id: account.id.to_string(),
            place: Place::Kaneo(account.id),
            fresh: kaneo_fresh(account.expires_at),
            usable: account.state != KaneoAccountState::ReconnectRequired,
            key: ItemKey::Kaneo {
                address: account.address,
                user: account.user.id,
            },
        });
    let linear = crate::integrations::linear::accounts::try_all(shared)?
        .into_iter()
        .map(|row| Account {
            key: ItemKey::Linear {
                organization: row.organization.as_str().to_owned(),
            },
            id: row.id.to_string(),
            place: Place::Linear(row.id),
            fresh: row.access_expires_at,
            usable: !row.reconnect,
        });
    Ok(infisical.chain(kaneo).chain(linear).collect())
}

/// Everything this Machine, whose key is `me`, holds as an item. A stamp
/// whose value is gone ([`leftovers`]) is no item, and neither is a row
/// marked "Only on this Machine", nor an account that was Reconnect required
/// before it was shared. Issue links picked before their repository had an
/// `origin` are filed under it first. The caller holds the items lock.
///
/// # Errors
///
/// When the tables can't be read, or the links not moved.
pub(crate) fn held(shared: &Shared, me: MachineKey) -> Result<BTreeMap<ItemKey, Held>, StoreError> {
    issue_links::settle(shared, Some(me))?;
    let stamps = stamps(shared)?;
    let accounts = accounts(shared)?;
    let rows = rows::all(shared)?;
    let picks = issue_links::shareable(shared)?;
    let mut held = BTreeMap::new();
    for (key, (stamp, account)) in &stamps {
        let place = if stamp.deleted {
            Some((Place::Gone, true))
        } else if key.is_row() {
            RowPlace::shared(key)
                .filter(|(place, name)| rows.iter().any(|row| row.is(place, name)))
                .map(|(place, _)| (Place::Row(place), true))
        } else if matches!(key, ItemKey::IssueLinks { .. }) {
            picks
                .iter()
                .any(|(picked, _)| picked == key)
                .then_some((Place::Links, true))
        } else {
            accounts
                .iter()
                .find(|held| Some(&held.id) == account.as_ref())
                .map(|held| (held.place.clone(), held.usable))
        };
        if let Some((place, usable)) = place {
            held.insert(
                key.clone(),
                Held {
                    stamp: *stamp,
                    place,
                    usable,
                },
            );
        }
    }
    let unshared = |fresh| Stamp {
        revision: 0,
        deleted: false,
        renewal: 0,
        fresh,
        by: me,
    };
    for account in accounts {
        if account.usable {
            held.entry(account.key).or_insert(Held {
                stamp: unshared(account.fresh),
                place: account.place,
                usable: true,
            });
        }
    }
    for (key, picked_at) in picks {
        held.entry(key).or_insert(Held {
            stamp: unshared(picked_at),
            place: Place::Links,
            usable: true,
        });
    }
    let mut places = HashMap::new();
    for row in rows {
        let Some(scope) = row.unshared_scope() else {
            continue;
        };
        let place = places
            .entry(scope)
            .or_insert_with(|| RowPlace::of_scope(shared, scope));
        if let Some(key) = place.as_ref().and_then(|place| place.item(&row.name)) {
            held.entry(key).or_insert(Held {
                stamp: unshared(0),
                place: Place::Row(row.place),
                usable: true,
            });
        }
    }
    Ok(held)
}

/// Reads the Linear account `id` of `shared` with its tokens from `keyring`,
/// storing the configured client id in a row from before it was kept. `None`
/// when there is no such account or it lacks a token or a client id.
///
/// # Errors
///
/// When the store or the keyring refuses.
async fn linear_value(
    shared: &Shared,
    id: LinearAccountId,
    keyring: &Keyring,
) -> Result<Option<ItemValue>, String> {
    let row = tracker::accounts::try_all(shared)
        .map_err(|_| UNREADABLE)?
        .into_iter()
        .find(|row| row.id == id);
    let Some(row) = row else { return Ok(None) };
    let known = row.client_id.is_some();
    let Some(client_id) = row.client_id.or_else(|| tracker::client_id(shared)) else {
        return Ok(None);
    };
    let pair = tracker::tokens::pair(keyring, id)
        .await
        .map_err(|_| UNREADABLE)?;
    let (Some(access), Some(refresh)) = (pair.access, pair.refresh) else {
        return Ok(None);
    };
    if !known {
        commit(shared, |sql| {
            sql.execute(
                "UPDATE linear_accounts SET client_id = ?2 WHERE id = ?1",
                params![id.to_string(), client_id],
            )?;
            Ok(())
        })?;
    }
    Ok(Some(ItemValue::Linear {
        organization_name: row.organization_name,
        url_key: row.url_key,
        viewer_id: row.viewer_id,
        viewer_name: row.viewer_name,
        client_id,
        access_expires_at: row.access_expires_at,
        access_token: SecretValue::new(access.expose().to_owned()),
        refresh_token: SecretValue::new(refresh.expose().to_owned()),
    }))
}

/// Why an item whose value the store or the keyring refused is left out.
const UNREADABLE: &str = "its value couldn't be read";

/// Reads the value of the item `key` that `shared` holds at `place`; `None`
/// when there is none, as for a tombstone. An item without its value isn't
/// offered. An account takes any received version that has one; a row takes
/// the same version or a higher one, and no lower one.
///
/// # Errors
///
/// When the store or the keyring refuses, which never counts as no value.
async fn value_of(
    shared: &Shared,
    key: &ItemKey,
    place: &Place,
) -> Result<Option<ItemValue>, String> {
    let keyring = shared.integrations.keyring.quiet();
    let value = match (key, place) {
        (_, Place::Linear(id)) => return linear_value(shared, *id, &keyring).await,
        (ItemKey::AppRow { name } | ItemKey::ProjectRow { name, .. }, Place::Row(place)) => {
            let updated_at = rows::updated_at(shared, place, name).map_err(|_| UNREADABLE)?;
            let value = read(&keyring, &place.key(name)).await?;
            value
                .zip(updated_at)
                .map(|(value, updated_at)| ItemValue::Row { value, updated_at })
        }
        (key, Place::Links) => shared
            .state
            .store()
            .read(|sql| issue_links::shared_pick(sql, key))
            .map_err(|_| UNREADABLE)?
            .map(|links| ItemValue::IssueLinks { links }),
        (_, Place::Infisical(id)) => {
            let secret = read(&keyring, &keys::infisical_client_secret(*id)).await?;
            infisical::account::try_identities(shared)
                .map_err(|_| UNREADABLE)?
                .into_iter()
                .find(|identity| identity.id == *id)
                .zip(secret)
                .map(|(identity, client_secret)| ItemValue::Infisical {
                    label: identity.label,
                    added_at: identity.added_at,
                    client_secret,
                })
        }
        (_, Place::Kaneo(id)) => {
            let account = kaneo::accounts::try_all(shared)
                .map_err(|_| UNREADABLE)?
                .into_iter()
                .find(|account| account.id == *id);
            let Some(account) = account else {
                return Ok(None);
            };
            let credential_kind = kaneo::accounts::kind(shared, *id).map_err(|_| UNREADABLE)?;
            read(&keyring, &kaneo_key(*id, &account.api_address))
                .await?
                .map(|credential| ItemValue::Kaneo {
                    account: Box::new(account),
                    credential_kind,
                    credential,
                })
        }
        _ => None,
    };
    Ok(value)
}

/// The text `keyring` holds under `key`; `None` when there is none or it isn't
/// text.
///
/// # Errors
///
/// When the keyring refuses.
async fn read(keyring: &Keyring, key: &Key) -> Result<Option<SecretValue>, String> {
    let secret = keyring.get(key).await.map_err(|_| UNREADABLE)?;
    Ok(secret
        .as_ref()
        .and_then(ensemblr_secrets::Secret::as_str)
        .map(|text| SecretValue::new(text.to_owned())))
}

/// What `shared` offers the Fleet as `me`: what it holds, without an account
/// that is Reconnect required and without an item whose value is gone. The
/// names of the rows whose value is gone come beside it, so a member with a
/// row of its own holds that back until it has heard the Fleet's.
///
/// # Errors
///
/// When the tables can't be read.
async fn offered(
    shared: &Shared,
    me: MachineKey,
) -> Result<(BTreeMap<ItemKey, Held>, Vec<ItemKey>), StoreError> {
    let mut offered = BTreeMap::new();
    let mut without_value = Vec::new();
    for (key, item) in held(shared, me)? {
        if !item.usable {
            continue;
        }
        if item.stamp.deleted || !matches!(value_of(shared, &key, &item.place).await, Ok(None)) {
            offered.insert(key, item);
        } else if key.is_row() {
            without_value.push(key);
        }
    }
    Ok((offered, without_value))
}

/// The items `keys` name from `held` on `shared`, with no value for a
/// tombstone, and the names of those that are gone or couldn't be read.
async fn pack(
    shared: &Shared,
    held: &BTreeMap<ItemKey, Held>,
    keys: &[ItemKey],
) -> (Vec<FleetItem>, Vec<ItemKey>) {
    let mut items = Vec::new();
    let mut left_out = Vec::new();
    for key in keys {
        let Some(item) = held.get(key) else {
            left_out.push(key.clone());
            continue;
        };
        let value = value_of(shared, key, &item.place).await.unwrap_or_default();
        if value.is_none() && !item.stamp.deleted {
            tracing::warn!(kind = key.kind(), "a shared item's value couldn't be read");
            left_out.push(key.clone());
            continue;
        }
        items.push(FleetItem {
            key: key.clone(),
            stamp: item.stamp,
            value,
        });
    }
    (items, left_out)
}

/// Returns the stamps to offer from `shared` as `me`, and a snapshot of its
/// unshared rows for this exchange's Give. A simultaneous exchange may mark
/// them before Give; the other side must still see the offered values.
///
/// # Errors
///
/// When the tables can't be read.
pub(super) async fn offer(
    shared: &Shared,
    me: MachineKey,
) -> Result<(Vec<(ItemKey, Stamp)>, Vec<FleetItem>), StoreError> {
    let _items = shared.fleet.items.lock().await;
    let (offered, _) = offered(shared, me).await?;
    let unshared = offered
        .iter()
        .filter(|(key, item)| key.is_row() && item.stamp.revision == 0)
        .map(|(key, _)| key.clone())
        .collect::<Vec<_>>();
    let (pending, _) = pack(shared, &offered, &unshared).await;
    Ok((
        offered
            .into_iter()
            .map(|(key, item)| (key, item.stamp))
            .collect(),
        pending,
    ))
}

/// What one side of an exchange answers the other with.
#[derive(Debug, Default)]
pub(super) struct Answer {
    /// The items to send.
    pub(super) items: Vec<FleetItem>,
    /// The names to ask for.
    pub(super) want: Vec<ItemKey>,
    /// The names of items whose value couldn't be read.
    pub(super) left_out: Vec<ItemKey>,
}

/// The answer of `shared`, as `me`, to `caller`, which holds `theirs`: the
/// items it lacks or holds older, and the names of those it has newer.
///
/// # Errors
///
/// When the tables can't be read or `caller` is no longer a member.
pub(super) async fn answer(
    shared: &Shared,
    me: MachineKey,
    caller: Option<MachineKey>,
    theirs: Vec<(ItemKey, Stamp)>,
) -> Result<Answer, String> {
    let _items = shared.fleet.items.lock().await;
    still_members(shared, me, caller)?;
    let (offered, mut left_out) = offered(shared, me)
        .await
        .map_err(|error| error.to_string())?;
    let ours = offered
        .iter()
        .map(|(key, held)| (key.clone(), held.stamp))
        .collect();
    let comparison = compare(&theirs.into_iter().collect(), &ours);
    let (items, unread) = pack(shared, &offered, &comparison.send).await;
    left_out.extend(unread);
    Ok(Answer {
        items,
        want: comparison.ask,
        left_out,
    })
}

/// What `member` asked `shared`, as `me`, for by `keys`, using `pending` for
/// rows offered before a simultaneous first exchange marked them.
///
/// # Errors
///
/// When the tables can't be read or `member` is no longer one.
pub(super) async fn give(
    shared: &Shared,
    me: MachineKey,
    member: Option<MachineKey>,
    keys: &[ItemKey],
    pending: Vec<FleetItem>,
) -> Result<Answer, String> {
    let _items = shared.fleet.items.lock().await;
    still_members(shared, me, member)?;
    let (offered, mut left_out) = offered(shared, me)
        .await
        .map_err(|error| error.to_string())?;
    let mut items: Vec<_> = pending
        .into_iter()
        .filter(|item| keys.contains(&item.key))
        .collect();
    let live = keys
        .iter()
        .filter(|key| !items.iter().any(|item| item.key == **key))
        .cloned()
        .collect::<Vec<_>>();
    let (packed, unread) = pack(shared, &offered, &live).await;
    items.extend(packed);
    left_out.extend(unread);
    Ok(Answer {
        items,
        want: Vec::new(),
        left_out,
    })
}

/// Runs `work` in one transaction of the local tables of `shared`.
///
/// # Errors
///
/// What the store said.
fn commit(
    shared: &Shared,
    work: impl FnOnce(&Transaction<'_>) -> Result<(), StoreError>,
) -> Result<(), String> {
    shared
        .state
        .store()
        .local(work)
        .map_err(|error| error.to_string())
}

/// The prefix of every credential of the Kaneo account `id`.
pub(crate) fn kaneo_family(id: KaneoAccountId) -> Key {
    Key::new(format!("kaneo:{id}:credential"))
}

/// Tells the apps that the accounts, rows and Issue links changed.
pub(crate) fn publish(shared: &Arc<Shared>) {
    feed::changed(shared);
    feed::linear_changed(shared, None);
    trackers::changed(shared);
}

/// Whether `scope` of `shared` is shared with the Fleet, and where its shared
/// rows are: `None` outside a Fleet, for a Workspace's rows, and for a Project
/// with no usable `origin`.
pub(crate) fn shared_place(shared: &Shared, scope: SecretScope) -> Option<RowPlace> {
    me(shared)?;
    RowPlace::of_scope(shared, scope)
}

/// Returns `key`'s current version from `shared`, including a tombstone.
/// # Errors
/// Returns a storage failure.
pub(crate) fn version(shared: &Shared, key: &ItemKey) -> Result<Option<Stamp>, StoreError> {
    shared
        .state
        .store()
        .read(|sql| Ok(stamp_of(sql, key)?.map(|(stamp, _)| stamp)))
}

/// Records a refresh of `key` for `account` by `me` at `fresh` in `sql`.
/// Revision stays unchanged, so a refresh cannot beat a disconnect.
/// # Errors
/// Returns a storage failure.
pub(crate) fn renew(
    sql: &Transaction<'_>,
    key: &ItemKey,
    account: LinearAccountId,
    me: MachineKey,
    fresh: i64,
) -> Result<(), StoreError> {
    let held = stamp_of(sql, key)?.map_or(
        Stamp {
            revision: 0,
            deleted: false,
            renewal: 0,
            fresh,
            by: me,
        },
        |(stamp, _)| stamp,
    );
    put(
        sql,
        key,
        &Stamp {
            renewal: held.renewal.saturating_add(1),
            fresh,
            by: me,
            ..held
        },
        Some(&account.to_string()),
    )
}

/// Checks that this Machine is still the member `me` of `shared`'s Fleet and
/// `other` still another; tests that play both sides name no other. The caller
/// holds the items lock, which a removal takes too.
///
/// # Errors
///
/// When either was removed.
fn still_members(shared: &Shared, me: MachineKey, other: Option<MachineKey>) -> Result<(), String> {
    let members = shared.fleet.list().members;
    if self::me(shared) == Some(me) && other.is_none_or(|other| members.contains_key(&other)) {
        Ok(())
    } else {
        Err("a member was removed".to_owned())
    }
}

/// Records the keyring `source` left by moving row `key` in transaction `sql`.
/// # Errors
/// Returns a storage or cleanup-metadata decoding failure.
pub(crate) fn record_source(
    sql: &Transaction<'_>,
    key: &ItemKey,
    source: &Key,
) -> Result<(), StoreError> {
    let previous = stamp_of(sql, key)?.and_then(|(_, account)| account);
    let mut sources: Vec<String> = previous
        .map(|text| serde_json::from_str(&text))
        .transpose()
        .map_err(|_| StoreError::Encode("invalid row cleanup metadata".into()))?
        .unwrap_or_default();
    if !sources.iter().any(|key| key == source.as_str()) {
        sources.push(source.as_str().to_owned());
    }
    let encoded = serde_json::to_string(&sources)
        .map_err(|_| StoreError::Encode("invalid row cleanup metadata".into()))?;
    sql.execute(
        "UPDATE fleet_items SET account = ?2 WHERE item = ?1",
        params![key.to_text(), encoded],
    )?;
    Ok(())
}
