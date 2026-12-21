//! Applying shared Linear authorizations without taking the refresh lock.

use std::sync::Arc;

use ensemblr_core::fleet::MachineKey;
use ensemblr_core::fleet::sync::ItemKey;
use ensemblr_core::integrations::{LinearAccountId, LinearOrganizationId};
use ensemblr_linear::Token;
use ensemblr_protocol::{Failure, FleetItem, ItemValue};
use rusqlite::params;

use super::take::{Met, meet};
use super::{commit, put, still_members};
use crate::integrations::linear::{accounts, tokens};
use crate::integrations::local::keys;
use crate::shared::Shared;

/// Applies `item` from the Fleet of `me` to `shared`. A replacement blocked
/// by a reader continues on its own task; Exchange never waits for it. `sender`
/// is checked again under the items lock. What is held here wins at once, with
/// no wait for a reader. Returns whether the item changed.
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
        still_members(shared, me, sender)?;
        if let Met::Kept(changed) = meet(shared, me, &item).await? {
            return Ok(changed);
        }
        *crate::state::lock(&shared.fleet.pending_items)
            .entry(item.key.clone())
            .or_default() += 1;
    }
    let pending = Pending {
        shared: Arc::clone(shared),
        key: item.key.clone(),
    };
    if same_connection(shared, &item, id)? {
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
        match apply(&applying, me, sender, item, id, false).await {
            Ok(true) => {
                super::publish(&applying);
                crate::fleet::share_soon(&applying);
            }
            Ok(false) => {}
            Err(_) => tracing::warn!("couldn't take in a deferred Linear account"),
        }
    });
    shared.state.keep_task(task.abort_handle());
    Err("it waits for a sync that uses the account".into())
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
    let _items = shared.fleet.items.lock().await;
    still_members(shared, me, sender)?;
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
    if tokens_only && !same_connection(shared, &item, id)? {
        return Err("the account changed".into());
    }
    let stamp = match meet(shared, me, &item).await? {
        Met::Kept(changed) => return Ok(changed),
        Met::Taken(stamp) => stamp,
    };
    let item = FleetItem { stamp, ..item };
    if item.stamp.deleted {
        forget(shared, &item, id).await?;
    } else {
        store(shared, &item, id, tokens_only).await?;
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
    let pair = tokens::Pair {
        access: Some(Token::new(access_token.expose().to_owned())),
        refresh: Some(Token::new(refresh_token.expose().to_owned())),
    };
    tokens::keep_pair(&shared.integrations.keyring.quiet(), id, &pair, || {
        save(shared, &row, item, tokens_only, replacing_viewer).map_err(|_| Failure::Internal)
    })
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
