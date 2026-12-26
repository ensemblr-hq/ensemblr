//! What a Machine takes from a received list of Issue links (ADR 0276): the
//! whole list, met as an account is and stored without the keyring.

use ensemblr_core::fleet::MachineKey;
use ensemblr_core::fleet::sync::ItemKey;
use ensemblr_protocol::{FleetItem, ItemValue};

use super::take::{Met, meet};
use super::{commit, put};
use crate::integrations::links;
use crate::shared::Shared;

/// Applies the received pick `item` in `shared` as `me`: its list replaces the
/// one held here, and a tombstone removes it. The caller holds the items lock.
/// Returns whether anything changed.
///
/// # Errors
///
/// When the item isn't a list its tracker can keep, or the store refuses.
pub(super) async fn take_links(
    shared: &Shared,
    me: MachineKey,
    item: &FleetItem,
) -> Result<bool, String> {
    let ItemKey::IssueLinks { tracker, .. } = &item.key else {
        return Ok(false);
    };
    let received = match (&item.value, item.stamp.deleted) {
        (Some(ItemValue::IssueLinks { links }), false) if tracker.accepts(links) => Some(links),
        (_, true) => None,
        _ => return Err("the item holds no list of Issue links".to_owned()),
    };
    let stamp = match meet(shared, me, item).await? {
        Met::Kept(changed) => return Ok(changed),
        Met::Taken(stamp) => stamp,
    };
    commit(shared, |sql| {
        links::write_shared(sql, &item.key, received.map(Vec::as_slice), stamp.fresh)?;
        put(sql, &item.key, &stamp, None)
    })?;
    Ok(true)
}
