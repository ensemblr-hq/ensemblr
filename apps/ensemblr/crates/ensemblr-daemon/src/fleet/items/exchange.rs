//! One exchange between two members (ADR 0259): what is offered, what each
//! side answers with, and the one place a value enters a message.
//!
//! A value leaves this Machine at `revision` 1 or higher, and its stamp is in
//! the store before the message is sent ([`share`]). Whichever message is
//! lost, both sides then hold the same version, and an item at 0 is one no
//! other member has.

use std::collections::BTreeMap;
use std::sync::Arc;

use ensemblr_core::fleet::MachineKey;
use ensemblr_core::fleet::sync::{ItemKey, Stamp, compare};
use ensemblr_protocol::FleetItem;

use super::share::share;
use super::{Held, held, publish, still_members, value_of};
use crate::shared::Shared;
use crate::store::StoreError;

/// What `shared` offers the Fleet as `me`: what it holds, without an account
/// that is Reconnect required and without an item whose value is gone. The
/// names of the rows whose value is gone come beside it, so a member with a
/// row of its own holds that back until it has heard the Fleet's. With
/// `links_only` it offers the Issue links alone and reads no keyring.
///
/// # Errors
///
/// When the tables can't be read.
async fn offered(
    shared: &Shared,
    me: MachineKey,
    links_only: bool,
) -> Result<(BTreeMap<ItemKey, Held>, Vec<ItemKey>), StoreError> {
    let mut offered = BTreeMap::new();
    let mut without_value = Vec::new();
    for (key, item) in held(shared, me)? {
        if !item.usable || (links_only && !key.is_links()) {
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

/// The items to send, and what came of packing them.
#[derive(Debug, Default)]
struct Packed {
    /// The items, each at `revision` 1 or higher.
    items: Vec<FleetItem>,
    /// The names of those that are gone, or that couldn't be read or shared.
    left_out: Vec<ItemKey>,
    /// One of them was this Machine's own until now.
    shared: bool,
}

/// The items `keys` name from `held` on `shared`, with no value for a
/// tombstone. One this Machine has never shared is made the Fleet's first.
async fn pack(shared: &Shared, held: &BTreeMap<ItemKey, Held>, keys: &[ItemKey]) -> Packed {
    let mut packed = Packed::default();
    for key in keys {
        let item = match held.get(key) {
            Some(item) if item.stamp.revision == 0 => {
                let now = share(shared, key, item).await;
                packed.shared |= now.is_some();
                now
            }
            item => item.cloned(),
        };
        let Some(item) = item else {
            packed.left_out.push(key.clone());
            continue;
        };
        let value = value_of(shared, key, &item.place).await.unwrap_or_default();
        if value.is_none() && !item.stamp.deleted {
            tracing::warn!(kind = key.kind(), "a shared item's value couldn't be read");
            packed.left_out.push(key.clone());
            continue;
        }
        packed.items.push(FleetItem {
            key: key.clone(),
            stamp: item.stamp,
            value,
        });
    }
    packed
}

/// What opens an exchange.
#[derive(Debug, Default)]
pub(in crate::fleet) struct Offer {
    /// The name and stamp of every item this Machine can send, at `revision` 0
    /// for one it has never shared.
    pub(in crate::fleet) stamps: Vec<(ItemKey, Stamp)>,
    /// The names of the rows it has and can't send.
    pub(in crate::fleet) left_out: Vec<ItemKey>,
}

/// What `shared` offers a member as `me`: the Issue links alone with
/// `links_only`.
///
/// # Errors
///
/// When the tables can't be read.
pub(in crate::fleet) async fn offer(
    shared: &Shared,
    me: MachineKey,
    links_only: bool,
) -> Result<Offer, StoreError> {
    let _items = shared.fleet.items.lock().await;
    let (offered, left_out) = offered(shared, me, links_only).await?;
    Ok(Offer {
        stamps: offered
            .into_iter()
            .map(|(key, item)| (key, item.stamp))
            .collect(),
        left_out,
    })
}

/// What one side of an exchange answers the other with.
#[derive(Debug, Default)]
pub(in crate::fleet) struct Answer {
    /// The items to send.
    pub(in crate::fleet) items: Vec<FleetItem>,
    /// The names to ask for.
    pub(in crate::fleet) want: Vec<ItemKey>,
    /// The names of items whose value couldn't be read.
    pub(in crate::fleet) left_out: Vec<ItemKey>,
}

/// The answer of `shared`, as `me`, to what `caller` offers in `theirs`: the
/// items it lacks or holds older, and the names of those it has newer. With
/// `links_only` both are of the Issue links alone.
///
/// # Remarks
///
/// An item one side has and can't send is the Fleet's, perhaps at a higher
/// `revision` than anyone here knows. The other side's own stays at 0, so it
/// is still met as a joining Machine's when the Fleet's version arrives.
///
/// # Errors
///
/// When the tables can't be read or `caller` is no longer a member.
pub(in crate::fleet) async fn answer(
    shared: &Arc<Shared>,
    me: MachineKey,
    caller: Option<MachineKey>,
    theirs: Offer,
    links_only: bool,
) -> Result<Answer, String> {
    let turn = shared.fleet.items.lock().await;
    still_members(shared, me, caller)?;
    let (offered, mut left_out) = offered(shared, me, links_only)
        .await
        .map_err(|error| error.to_string())?;
    let ours = offered
        .iter()
        .map(|(key, held)| (key.clone(), held.stamp))
        .collect();
    let stamps: BTreeMap<ItemKey, Stamp> = theirs
        .stamps
        .into_iter()
        .filter(|(key, _)| !links_only || key.is_links())
        .collect();
    let mut comparison = compare(&stamps, &ours);
    let unshared = |stamps: &BTreeMap<ItemKey, Stamp>, key: &ItemKey| {
        stamps.get(key).is_some_and(|stamp| stamp.revision == 0)
    };
    comparison
        .send
        .retain(|key| !(unshared(&ours, key) && theirs.left_out.contains(key)));
    comparison
        .ask
        .retain(|key| !(unshared(&stamps, key) && left_out.contains(key)));
    let packed = pack(shared, &offered, &comparison.send).await;
    drop(turn);
    if packed.shared {
        publish(shared);
    }
    left_out.extend(packed.left_out);
    Ok(Answer {
        items: packed.items,
        want: comparison.ask,
        left_out,
    })
}

/// What `member` asked `shared`, as `me`, for by `keys`, as it is by now; with
/// `links_only` no more than the Issue links among them.
///
/// # Errors
///
/// When the tables can't be read or `member` is no longer one.
pub(in crate::fleet) async fn give(
    shared: &Arc<Shared>,
    me: MachineKey,
    member: Option<MachineKey>,
    keys: &[ItemKey],
    links_only: bool,
) -> Result<Vec<FleetItem>, String> {
    let turn = shared.fleet.items.lock().await;
    still_members(shared, me, member)?;
    let (offered, _) = offered(shared, me, links_only)
        .await
        .map_err(|error| error.to_string())?;
    let packed = pack(shared, &offered, keys).await;
    drop(turn);
    if packed.shared {
        publish(shared);
    }
    Ok(packed.items)
}
