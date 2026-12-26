//! Two Accounts that share Tasks, as the tests write them (ADR 0066, 0086).

use concierge_core::{AccountId, EmailAddress};
use concierge_store::{SharedEvent, Store};
use uuid::Uuid;

use super::own_after;

/// The id of Ada's Account.
pub(crate) const ADA: u128 = 0xa1;
/// The id of Bo's Account.
pub(crate) const BO: u128 = 0xb0;

/// The Account whose id is `n`, [`ADA`] or [`BO`].
pub(crate) fn account(n: u128) -> AccountId {
    AccountId::from_uuid(Uuid::from_u128(n))
}

/// The address of the Account whose id is `n`: Ada's, or else Bo's.
pub(crate) fn email(n: u128) -> EmailAddress {
    EmailAddress::parse(if n == ADA {
        "ada@example.com"
    } else {
        "bo@example.com"
    })
    .unwrap()
}

/// What one Machine wrote, as another Account's Machine receives it: the events
/// `from` recorded after the sequence number `after`, passed on as the Account
/// `owner`'s.
pub(crate) fn shared_from(from: &Store, owner: u128, after: u64) -> Vec<SharedEvent> {
    own_after(from, after, usize::MAX, usize::MAX)
        .unwrap()
        .into_iter()
        .map(|event| SharedEvent::new(event, account(owner), email(owner)))
        .collect()
}
