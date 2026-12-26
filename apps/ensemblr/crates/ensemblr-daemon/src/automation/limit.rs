//! This Environment's own limit on pickups, one number for every Project
//! (ADR 0275), kept in `local_settings`.

use ensemblr_core::automation::pickup::PickupLimit;

use crate::store::{Store, StoreError, local_setting, put_local_setting};

/// `local_settings`' key for the limit.
const KEY: &str = "automations.limit";

/// The limit set here; `None` when each block's `max_active` holds.
///
/// # Errors
///
/// A [`StoreError`] when the read fails or the value isn't a limit.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "the pickup engine and the host answer read it")
)]
pub(crate) fn limit(store: &Store) -> Result<Option<PickupLimit>, StoreError> {
    let Some(text) = store.read(|connection| local_setting(connection, KEY))? else {
        return Ok(None);
    };
    text.parse()
        .ok()
        .and_then(PickupLimit::new)
        .map(Some)
        .ok_or_else(|| StoreError::Encode(format!("a pickup limit from {text:?}")))
}

/// Sets the limit, or clears it with `None`.
///
/// # Errors
///
/// A [`StoreError`] when the write fails.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "`SetLimit` writes it once it is answered")
)]
pub(crate) fn set_limit(store: &mut Store, limit: Option<PickupLimit>) -> Result<(), StoreError> {
    let value = limit.map(|limit| limit.get().to_string());
    store.local(|sql| put_local_setting(sql, KEY, value.as_deref()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_limit_is_kept_until_it_is_cleared() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("store.sqlite");
        let mut store = Store::open(&path).unwrap();
        assert_eq!(limit(&store).unwrap(), None);

        set_limit(&mut store, PickupLimit::new(6)).unwrap();
        drop(store);
        let mut store = Store::open(&path).unwrap();
        assert_eq!(limit(&store).unwrap(), PickupLimit::new(6));

        set_limit(&mut store, None).unwrap();
        assert_eq!(limit(&store).unwrap(), None);
    }
}
