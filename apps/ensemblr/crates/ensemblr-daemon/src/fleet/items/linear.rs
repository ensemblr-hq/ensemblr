//! Applying shared Linear authorizations without taking the refresh lock.

use std::sync::Arc;

use ensemblr_core::fleet::{
    MachineKey,
    sync::{ItemKey, Meet},
};
use ensemblr_core::integrations::{LinearAccountId, LinearOrganizationId};
use ensemblr_protocol::{Failure, FleetItem, ItemValue};
use ensemblr_secrets::Secret;
use rusqlite::params;

use super::{commit, held, put};
use crate::integrations::{linear::accounts, local::keys};
use crate::shared::Shared;

/// The age of a received authorization whose keyring installation has not committed.
pub(super) const INSTALLING_FRESH: i64 = i64::MIN;

/// Applies `item` from the Fleet of `me` to `shared`. A replacement blocked
/// by a reader continues on its own task; Exchange never waits for it. `sender`
/// is checked again under the items lock. Returns whether the item changed.
/// # Errors
/// Returns failed reads, writes or an authorization still pending.
pub(super) async fn receive(
    shared: &Arc<Shared>,
    me: MachineKey,
    sender: Option<MachineKey>,
    item: FleetItem,
) -> Result<bool, String> {
    let ItemKey::Linear { organization } = &item.key else {
        return Ok(false);
    };
    let organization = LinearOrganizationId::new(organization.clone());
    let id = local_id(shared, &organization)?;
    {
        let _items = shared.fleet.items.lock().await;
        if super::me(shared) != Some(me) || !super::admits_sender(shared, sender) {
            return Err("a member was removed".into());
        }
        let held = held(shared, me).map_err(|_| "couldn't read items")?;
        if ensemblr_core::fleet::sync::meet_account(
            held.get(&item.key)
                .map(|held| &held.stamp)
                .filter(|stamp| stamp.fresh != INSTALLING_FRESH),
            &item.stamp,
        ) != Meet::Take
        {
            return take(shared, me, &item, id, false).await;
        }
        *crate::state::lock(&shared.fleet.pending_items)
            .entry(item.key.clone())
            .or_default() += 1;
    }
    let pending = Pending {
        shared: Arc::clone(shared),
        key: item.key.clone(),
    };
    let same_connection = same_connection(shared, &item, id)?;
    if same_connection {
        return apply(shared, me, sender, item, id, true).await;
    }
    if let Ok(_connecting) = shared.integrations.linear.connecting.try_lock() {
        let id = local_id(shared, &organization)?;
        if let Ok(_guard) = accounts::credentials(shared, id).try_write_owned() {
            return apply(shared, me, sender, item, id, false).await;
        }
    }
    let applying = Arc::clone(shared);
    let task = tokio::spawn(async move {
        let _pending = pending;
        let _connecting = applying.integrations.linear.connecting.lock().await;
        let Ok(id) = local_id(&applying, &organization) else {
            tracing::warn!("couldn't read a deferred Linear account");
            return;
        };
        let _guard = accounts::credentials(&applying, id).write_owned().await;
        if apply(&applying, me, sender, item, id, false).await.is_err() {
            tracing::warn!("couldn't take in a deferred Linear account");
        }
    });
    shared.state.keep_task(task.abort_handle());
    Err("a received authorization is not yet applied".into())
}

/// Returns the id of `organization` on `shared`, allocating one if absent.
/// # Errors
/// Returns failed account reads and decoding errors.
fn local_id(
    shared: &Shared,
    organization: &LinearOrganizationId,
) -> Result<LinearAccountId, String> {
    let rows = accounts::try_all(shared).map_err(|_| "couldn't read Linear accounts")?;
    Ok(rows
        .into_iter()
        .find(|row| row.organization == *organization)
        .map_or_else(
            || LinearAccountId::from_uuid(uuid::Uuid::now_v7()),
            |row| row.id,
        ))
}

/// Whether `item` renews the same identity and revision held as `id` in
/// `shared`. Independent first sign-ins may share revision zero but not a viewer.
/// # Errors
/// Returns failed account or stamp reads.
fn same_connection(shared: &Shared, item: &FleetItem, id: LinearAccountId) -> Result<bool, String> {
    let Some(ItemValue::Linear {
        viewer_id,
        client_id,
        ..
    }) = &item.value
    else {
        return Ok(false);
    };
    let same_identity = accounts::try_all(shared)
        .map_err(|_| "couldn't read Linear accounts")?
        .into_iter()
        .find(|row| row.id == id)
        .is_some_and(|row| {
            row.viewer_id == *viewer_id
                && row
                    .client_id
                    .or_else(|| crate::integrations::linear::client_id(shared))
                    .as_ref()
                    == Some(client_id)
        });
    let version = super::version(shared, &item.key).map_err(|_| "couldn't read account stamp")?;
    Ok(same_identity
        && version.is_some_and(|stamp| {
            stamp.revision == item.stamp.revision && !stamp.deleted && !item.stamp.deleted
        }))
}

/// Compares and stores `item` as `id` on `shared` in the Fleet of `me`.
/// `tokens_only` allows a renewal while an account's credentials are read.
/// Returns whether it changed, after checking `sender` still belongs.
/// # Errors
/// Returns removal, failed reads or writes.
async fn apply(
    shared: &Arc<Shared>,
    me: MachineKey,
    sender: Option<MachineKey>,
    item: FleetItem,
    id: LinearAccountId,
    tokens_only: bool,
) -> Result<bool, String> {
    let guard = shared.fleet.items.lock().await;
    if super::me(shared) != Some(me) || !super::admits_sender(shared, sender) {
        return Err("no longer a member".into());
    }
    let ItemKey::Linear { organization } = &item.key else {
        return Ok(false);
    };
    if accounts::try_all(shared)
        .map_err(|_| "couldn't read Linear accounts")?
        .into_iter()
        .find(|row| row.organization.as_str() == organization)
        .is_some_and(|row| row.id != id)
    {
        return Err("the account changed".into());
    }
    let result = take(shared, me, &item, id, tokens_only).await;
    drop(guard);
    match &result {
        Ok(true) => {
            super::publish(shared);
            crate::fleet::share_soon(shared);
        }
        Ok(false) => {}
        Err(_) => tracing::warn!("couldn't take in a shared Linear account"),
    }
    result
}

/// Stores `item` as `id` after comparing it to `shared`'s current version
/// for `me`. `tokens_only` refuses an authorization replacement.
/// # Errors
/// Returns a keyring or database failure without any secret.
async fn take(
    shared: &Arc<Shared>,
    me: MachineKey,
    item: &FleetItem,
    id: LinearAccountId,
    tokens_only: bool,
) -> Result<bool, String> {
    let held = held(shared, me).map_err(|_| "couldn't read items")?;
    let ours = held
        .get(&item.key)
        .map(|held| &held.stamp)
        .filter(|stamp| stamp.fresh != INSTALLING_FRESH);
    if tokens_only && !same_connection(shared, item, id)? {
        return Ok(false);
    }
    match ensemblr_core::fleet::sync::meet_account(ours, &item.stamp) {
        Meet::KeepNext => {
            let Some(ours) = ours else { return Ok(false) };
            commit(shared, |sql| {
                put(
                    sql,
                    &item.key,
                    &ensemblr_core::fleet::sync::Stamp {
                        revision: item.stamp.revision.saturating_add(1),
                        ..*ours
                    },
                    Some(&id.to_string()),
                )
            })?;
            return Ok(true);
        }
        Meet::Take => {}
        _ => return Ok(false),
    }
    if item.stamp.deleted {
        forget(shared, item, id).await?;
    } else {
        store(shared, item, id, tokens_only).await?;
    }
    Ok(true)
}

/// Removes `item`'s account `id` and its secrets from `shared`.
/// # Errors
/// Returns a keyring or storage failure without secrets.
async fn forget(shared: &Arc<Shared>, item: &FleetItem, id: LinearAccountId) -> Result<(), String> {
    shared
        .integrations
        .keyring
        .quiet()
        .delete_prefix_and_commit(&keys::linear_all(id), || {
            commit(shared, |sql| {
                accounts::delete_rows(sql, id)?;
                put(sql, &item.key, &item.stamp, None)
            })
            .map_err(|_| Failure::Internal)
        })
        .await
        .map_err(|_| "couldn't remove account")?;
    crate::integrations::linear::sync::forget(shared, id);
    Ok(())
}

/// Returns the identity `item` describes, filed locally as `id`.
/// # Errors
/// Returns a refusal if the item is not a complete Linear account.
fn identity(item: &FleetItem, id: LinearAccountId) -> Result<accounts::Row, String> {
    let ItemKey::Linear { organization } = &item.key else {
        return Err("not a Linear account".into());
    };
    let Some(ItemValue::Linear {
        organization_name,
        url_key,
        viewer_id,
        viewer_name,
        client_id,
        access_expires_at,
        ..
    }) = &item.value
    else {
        return Err("missing tokens".into());
    };
    Ok(accounts::Row {
        id,
        organization: LinearOrganizationId::new(organization.clone()),
        organization_name: organization_name.clone(),
        url_key: url_key.clone(),
        viewer_id: viewer_id.clone(),
        viewer_name: viewer_name.clone(),
        access_expires_at: *access_expires_at,
        reconnect: false,
        waiting: false,
        client_id: Some(client_id.clone()),
    })
}

/// Stores `item` as `id` in `shared`, preserving identity for `tokens_only`.
/// # Errors
/// Returns a keyring, item or storage failure without secrets.
async fn store(
    shared: &Arc<Shared>,
    item: &FleetItem,
    id: LinearAccountId,
    tokens_only: bool,
) -> Result<(), String> {
    let row = identity(item, id)?;
    let Some(ItemValue::Linear {
        access_token,
        refresh_token,
        ..
    }) = &item.value
    else {
        return Err("missing tokens".into());
    };
    let previous = accounts::try_all(shared)
        .map_err(|_| "couldn't read Linear accounts")?
        .into_iter()
        .find(|held| held.id == id);
    let replacing_viewer = previous
        .as_ref()
        .is_some_and(|held| held.viewer_id != row.viewer_id);
    let keyring = shared.integrations.keyring.quiet();
    let missing = previous.is_none();
    commit(shared, |sql| {
        if missing {
            accounts::save(sql, &row)?;
            put(
                sql,
                &item.key,
                &ensemblr_core::fleet::sync::Stamp {
                    revision: 0,
                    renewal: 0,
                    fresh: INSTALLING_FRESH,
                    ..item.stamp
                },
                Some(&id.to_string()),
            )?;
        }
        sql.execute(
            "UPDATE linear_accounts SET state = 'reconnect_required' WHERE id = ?1",
            [id.to_string()],
        )?;
        Ok(())
    })?;
    keyring
        .set_pair_and_commit(
            [
                (
                    &keys::linear_refresh(id),
                    &Secret::from(refresh_token.expose().to_owned()),
                ),
                (
                    &keys::linear_access(id),
                    &Secret::from(access_token.expose().to_owned()),
                ),
            ],
            "Linear tokens",
            || {
                save(shared, &row, item, tokens_only, replacing_viewer)
                    .map_err(|_| Failure::Internal)
            },
        )
        .await
        .map_err(|_| "couldn't store account")?;
    if replacing_viewer {
        crate::integrations::linear::sync::forget(shared, id);
    }
    Ok(())
}

/// Commits `row` and `item`'s stamp in `shared`, keeping only token metadata
/// for `tokens_only` and clearing stale caches when `replacing_viewer`.
/// # Errors
/// Returns a storage failure without secrets.
fn save(
    shared: &Shared,
    row: &accounts::Row,
    item: &FleetItem,
    tokens_only: bool,
    replacing_viewer: bool,
) -> Result<(), String> {
    commit(shared, |sql| {
        if tokens_only {
            sql.execute("UPDATE linear_accounts SET access_expires_at = ?2, state = 'connected', client_id = ?3 WHERE id = ?1", params![row.id.to_string(), row.access_expires_at, row.client_id])?;
        } else {
            if replacing_viewer {
                accounts::delete_rows(sql, row.id)?;
            }
            accounts::save(sql, row)?;
        }
        put(sql, &item.key, &item.stamp, Some(&row.id.to_string()))
    })
}

/// Counts an authorization as pending through its apply or cancellation.
struct Pending {
    shared: Arc<Shared>,
    key: ItemKey,
}

impl Drop for Pending {
    /// Removes this pending receipt from the Machine's in-memory count.
    fn drop(&mut self) {
        let mut pending = crate::state::lock(&self.shared.fleet.pending_items);
        if let Some(count) = pending.get_mut(&self.key) {
            *count -= 1;
            if *count == 0 {
                pending.remove(&self.key);
            }
        }
    }
}
