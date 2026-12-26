//! What a Machine takes from a received list of Issue links (ADR 0276): the
//! whole list, ordered as an account is and stored without the keyring.

use ensemblr_core::fleet::MachineKey;
use ensemblr_core::fleet::sync::{ItemKey, Meet, meet_account};
use ensemblr_protocol::{FleetItem, ItemValue};

use super::take::keep_next;
use super::{commit, held, put};
use crate::integrations::links;
use crate::shared::Shared;

/// Applies the received pick `item` in `shared` as `me`: it replaces the one
/// held here when its version is newer. One held here that can't be read is
/// left alone, so nobody loses it unseen: the user replaces it. The caller holds
/// the items lock. Returns whether anything changed.
///
/// # Errors
///
/// When the item is no pick its tracker can keep, the one here can't be read,
/// or the store refuses.
pub(super) fn take_links(
    shared: &Shared,
    me: MachineKey,
    item: &FleetItem,
) -> Result<bool, String> {
    let ItemKey::IssueLinks { tracker, .. } = &item.key else {
        return Ok(false);
    };
    let received = match &item.value {
        Some(ItemValue::IssueLinks { links })
            if !item.stamp.deleted && links.as_ref().is_none_or(|links| tracker.accepts(links)) =>
        {
            links.as_deref()
        }
        _ => return Err("the item holds no Issue links".to_owned()),
    };
    let ours = held(shared, me)
        .map_err(|error| error.to_string())?
        .remove(&item.key);
    let met = meet_account(ours.as_ref().map(|held| &held.stamp), &item.stamp);
    if met == Meet::Keep {
        return Ok(false);
    }
    shared
        .state
        .store()
        .read(|sql| links::shared_pick(sql, &item.key))
        .map_err(|_| "the links picked here can't be read")?;
    match ours {
        Some(ours) if met == Meet::KeepNext => keep_next(shared, &ours, item)?,
        _ => commit(shared, |sql| {
            links::write_shared(sql, &item.key, received, item.stamp.fresh)?;
            put(sql, &item.key, &item.stamp, None)
        })?,
    }
    Ok(true)
}
