//! The models starred in the model picker (ADR 0144). Like the defaults,
//! a preference of this Machine: they live in the store's meta table and
//! never sync.

use concierge_core::StarredModels;
use concierge_protocol::{Failure, FailureKind, StarModel};

use crate::registry::{Shared, internal};
use crate::store::StoreHandle;

/// The meta key of the starred models: one `<harness word>/<model>` a
/// line, in the order starred.
const STARRED_KEY: &str = "starred_models";

/// The starred models; none from a store from before stars.
pub(crate) async fn read(store: &StoreHandle) -> Result<StarredModels, Failure> {
    let stored = store
        .meta(STARRED_KEY)
        .await
        .map_err(|error| internal(&error))?;
    Ok(StarredModels::from_stored(stored.as_deref()))
}

/// Puts `star` on its model or takes it off, and answers with the list.
///
/// # Errors
///
/// [`FailureKind::InvalidRequest`] for a model that isn't a Harness's word,
/// a slash and a model; the store's failure otherwise.
pub(crate) async fn set(shared: &Shared, star: StarModel) -> Result<StarredModels, Failure> {
    // Held across the read and the write, so two stars at once both land.
    let _writing = shared.defaults.lock().await;
    let next = read(&shared.store)
        .await?
        .with(&star.model, star.starred)
        .ok_or_else(|| {
            Failure::new(
                FailureKind::InvalidRequest,
                format!("{:?} isn't a Harness's model", star.model),
            )
        })?;
    shared
        .store
        .append_with_meta(Vec::new(), vec![(STARRED_KEY.to_owned(), next.stored())])
        .await
        .map_err(|error| internal(&error))?;
    Ok(next)
}
