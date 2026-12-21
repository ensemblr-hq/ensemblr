//! What this Machine shares with its Fleet (ADR 0259): the accounts and
//! Secret rows it holds as items, what it takes from a received one, and what
//! leaving forgets.
//!
//! An item's stamp is in `fleet_items`, a tombstone's too. A shared row sits
//! under `fleet_app` or under a Project's `origin`; what a Machine had before
//! it shared anything has no stamp and travels at `revision` 0 from where it
//! is. Values are in the keyring only, and everything here reaches it through
//! [`Keyring::quiet`](crate::integrations::keyring::Keyring::quiet), so no
//! other Machine's call puts up a prompt.
//!
//! `Fleet::items` is held over a keyring write and its transaction, and never
//! over a network call.

mod leave;
mod linear;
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
#[cfg(test)]
pub(super) use take::apply;
pub(super) use take::{apply_complete, raise};

use crate::integrations::keyring::{Keyring, kaneo_key};
use crate::integrations::local::keys;
use crate::integrations::secrets::rows::{self, Place as RowPlace};
use crate::integrations::{feed, infisical, kaneo, trackers};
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
    /// Nowhere: the stamp is a tombstone.
    Gone,
}

/// One item this Machine holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Held {
    /// Which version it is.
    pub(crate) stamp: Stamp,
    /// Where it is.
    pub(crate) place: Place,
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
/// a delete.
#[derive(Debug, Clone)]
pub(crate) struct Change {
    /// What changed.
    pub(crate) key: ItemKey,
    /// This Machine, from [`me`]; `None` outside a Fleet, where nothing is
    /// stamped.
    pub(crate) me: Option<MachineKey>,
    /// Whether it was disconnected or deleted.
    pub(crate) deleted: bool,
    /// The credential's age ([`Stamp::fresh`]); 0 for a row.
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
    /// Whether it may be offered before it is shared.
    offered: bool,
}

/// The age of a Kaneo credential that expires at `expires_at`: an API key,
/// which doesn't expire, beats a session.
pub(crate) fn kaneo_fresh(expires_at: Option<i64>) -> i64 {
    expires_at.unwrap_or(i64::MAX)
}

/// Returns the Linear, Infisical and Kaneo accounts of `shared`. An account
/// that is Reconnect required is not offered before its first sync.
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
            offered: true,
        });
    let kaneo = kaneo::accounts::try_all(shared)?
        .into_iter()
        .map(|account| Account {
            id: account.id.to_string(),
            place: Place::Kaneo(account.id),
            fresh: kaneo_fresh(account.expires_at),
            offered: account.state != KaneoAccountState::ReconnectRequired,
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
            offered: !row.reconnect,
        });
    Ok(infisical.chain(kaneo).chain(linear).collect())
}

/// Everything this Machine, whose key is `me`, holds as an item. A stamp
/// whose value is gone ([`leftovers`]) is no item, and neither is a row
/// marked "Only on this Machine".
///
/// # Errors
///
/// When the tables can't be read.
pub(crate) fn held(shared: &Shared, me: MachineKey) -> Result<BTreeMap<ItemKey, Held>, StoreError> {
    let stamps = stamps(shared)?;
    let accounts = accounts(shared)?;
    let rows = rows::all(shared)?;
    let mut held = BTreeMap::new();
    for (key, (stamp, account)) in &stamps {
        let place = if stamp.deleted {
            Some(Place::Gone)
        } else if key.is_row() {
            RowPlace::shared(key)
                .filter(|(place, name)| rows.iter().any(|row| row.is(place, name)))
                .map(|(place, _)| Place::Row(place))
        } else {
            accounts
                .iter()
                .find(|held| Some(&held.id) == account.as_ref())
                .map(|held| held.place.clone())
        };
        if let Some(place) = place {
            held.insert(
                key.clone(),
                Held {
                    stamp: *stamp,
                    place,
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
        if account.offered {
            held.entry(account.key).or_insert(Held {
                stamp: unshared(account.fresh),
                place: account.place,
            });
        }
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
            });
        }
    }
    Ok(held)
}

/// Reads the Linear account `id` with its tokens from `keyring`, storing the
/// configured client id in a row from before it was kept. `None` when it can't
/// be had.
async fn linear_value(
    shared: &Shared,
    id: LinearAccountId,
    keyring: &Keyring,
) -> Option<ItemValue> {
    let row = crate::integrations::linear::accounts::get(shared, id)?;
    if row.reconnect {
        return None;
    }
    let client_id = row
        .client_id
        .clone()
        .or_else(|| crate::integrations::linear::client_id(shared))?;
    if row.client_id.is_none() {
        shared
            .state
            .store()
            .local(|sql| {
                sql.execute(
                    "UPDATE linear_accounts SET client_id = ?2 WHERE id = ?1",
                    params![id.to_string(), client_id],
                )?;
                Ok(())
            })
            .ok()?;
    }
    Some(ItemValue::Linear {
        organization_name: row.organization_name,
        url_key: row.url_key,
        viewer_id: row.viewer_id,
        viewer_name: row.viewer_name,
        client_id,
        access_expires_at: row.access_expires_at,
        access_token: read(keyring, &keys::linear_access(id)).await?,
        refresh_token: read(keyring, &keys::linear_refresh(id)).await?,
    })
}

/// Reads the value of the item `key` held at `place`; `None` when it can't be
/// had, so the item isn't sent.
async fn value_of(shared: &Shared, key: &ItemKey, place: &Place) -> Option<ItemValue> {
    let keyring = shared.integrations.keyring.quiet();
    match (key, place) {
        (_, Place::Linear(id)) => linear_value(shared, *id, &keyring).await,
        (ItemKey::AppRow { name } | ItemKey::ProjectRow { name, .. }, Place::Row(place)) => {
            let value = read(&keyring, &place.key(name)).await?;
            let updated_at = rows::updated_at(shared, place, name)?;
            Some(ItemValue::Row { value, updated_at })
        }
        (_, Place::Infisical(id)) => {
            let identity = infisical::account::identities(shared)
                .into_iter()
                .find(|identity| identity.id == *id)?;
            Some(ItemValue::Infisical {
                label: identity.label,
                added_at: identity.added_at,
                client_secret: read(&keyring, &keys::infisical_client_secret(*id)).await?,
            })
        }
        (_, Place::Kaneo(id)) => {
            let account = kaneo::accounts::get(shared, *id).ok()?;
            let credential_kind = kaneo::accounts::kind(shared, *id).ok()?;
            let credential = read(&keyring, &kaneo_key(*id, &account.api_address)).await?;
            Some(ItemValue::Kaneo {
                account: Box::new(account),
                credential_kind,
                credential,
            })
        }
        _ => None,
    }
}

/// The text `keyring` holds under `key`; `None` when there is none, it isn't
/// text, or the store refuses.
async fn read(keyring: &Keyring, key: &Key) -> Option<SecretValue> {
    let secret = keyring.get(key).await.ok().flatten()?;
    Some(SecretValue::new(secret.as_str()?.to_owned()))
}

/// Returns the items `keys` name from `held` on `shared`, with no value for a tombstone.
/// # Errors
/// Returns a missing item or unreadable value instead of omitting it.
async fn pack(
    shared: &Shared,
    held: &BTreeMap<ItemKey, Held>,
    keys: &[ItemKey],
) -> Result<Vec<FleetItem>, StoreError> {
    let mut items = Vec::new();
    for key in keys {
        let Some(item) = held.get(key) else {
            return Err(StoreError::Encode(
                "an offered item is no longer available".into(),
            ));
        };
        let value = if item.stamp.deleted {
            None
        } else {
            let Some(value) = value_of(shared, key, &item.place).await else {
                tracing::warn!(kind = key.kind(), "a shared item's value couldn't be read");
                return Err(StoreError::Encode("a shared value couldn't be read".into()));
            };
            Some(value)
        };
        items.push(FleetItem {
            key: key.clone(),
            stamp: item.stamp,
            value,
        });
    }
    Ok(items)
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
    let held = held(shared, me)?;
    let unshared = held
        .iter()
        .filter(|(key, item)| key.is_row() && item.stamp.revision == 0)
        .map(|(key, _)| key.clone())
        .collect::<Vec<_>>();
    let pending = pack(shared, &held, &unshared).await?;
    Ok((
        held.into_iter()
            .map(|(key, item)| (key, item.stamp))
            .collect(),
        pending,
    ))
}

/// The answer to a caller that holds `theirs`: the items it lacks or holds
/// older, and the names of those it has newer.
///
/// # Errors
///
/// When the tables can't be read.
pub(super) async fn answer(
    shared: &Shared,
    me: MachineKey,
    theirs: Vec<(ItemKey, Stamp)>,
) -> Result<(Vec<FleetItem>, Vec<ItemKey>), StoreError> {
    let _items = shared.fleet.items.lock().await;
    let held = held(shared, me)?;
    let ours = held
        .iter()
        .map(|(key, held)| (key.clone(), held.stamp))
        .collect();
    let comparison = compare(&theirs.into_iter().collect(), &ours);
    Ok((pack(shared, &held, &comparison.send).await?, comparison.ask))
}

/// Returns the items `keys` asks for from `shared` as `me`, using `pending`
/// for rows offered before a simultaneous first exchange marked them.
///
/// # Errors
///
/// When the tables can't be read.
pub(super) async fn give(
    shared: &Shared,
    me: MachineKey,
    keys: &[ItemKey],
    pending: Vec<FleetItem>,
) -> Result<Vec<FleetItem>, StoreError> {
    let _items = shared.fleet.items.lock().await;
    let held = held(shared, me)?;
    let live_keys = keys
        .iter()
        .filter(|key| !pending.iter().any(|item| item.key == **key))
        .cloned()
        .collect::<Vec<_>>();
    let mut given = pack(shared, &held, &live_keys).await?;
    for item in pending {
        if keys.contains(&item.key) {
            given.retain(|held| held.key != item.key);
            given.push(item);
        }
    }
    Ok(given)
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

/// Tells the apps that the accounts and rows changed.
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

/// Whether `sender` still belongs to `shared`'s Fleet; local test applications have none.
pub(super) fn admits_sender(shared: &Shared, sender: Option<MachineKey>) -> bool {
    sender.is_none_or(|sender| shared.fleet.list().members.contains_key(&sender))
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
