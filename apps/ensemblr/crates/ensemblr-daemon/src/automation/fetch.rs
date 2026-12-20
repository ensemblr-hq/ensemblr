//! A fetch of a Project's automation checkout, with everything that follows
//! from it (ADR 0250): the declarations and settings it verified are cached
//! and kept in the store, an approved command it finds changed is
//! invalidated for good, a failed fetch's error is redacted and capped before
//! it is stored or published, and subscribers hear of every change.

use ensemblr_core::ProjectId;
use ensemblr_core::automation::state::{AutomationState, state_of};

use super::checkout::{self, CheckoutError};
use super::{Cached, store, view};
use crate::integrations::secrets::redact_project_text;
use crate::shared::Shared;

/// The most characters of a fetch's error that are stored and published.
pub(crate) const ERROR_MAX: usize = 2_000;

/// Fetches `project`'s checkout and caches what it declares, or the error;
/// the declaration stays as the last good fetch left it when this one fails.
/// Subscribers are told when what they show changed.
///
/// The caller holds the Project's gate and has seen none of its runs queued
/// or running.
///
/// # Arguments
///
/// * `shared` - the daemon's state.
/// * `project` - the Project.
///
/// # Errors
///
/// The [`CheckoutError`] of the fetch, its text already redacted and
/// capped.
pub(crate) async fn refresh(shared: &Shared, project: ProjectId) -> Result<(), CheckoutError> {
    let before = shared.automations.cached(shared, project);
    let fetched = match checkout::refresh(shared, project).await {
        Ok(refreshed) => checkout::adopt(shared, project, &refreshed.revision).await,
        Err(error) => Err(error),
    };
    let (result, invalidated) = match fetched {
        Ok(cached) => {
            shared.automations.put_cached(project, cached);
            (Ok(()), invalidate_changed(shared, project))
        }
        Err(error) => {
            let error = CheckoutError(safe(shared, project, &error.0).await);
            shared
                .automations
                .put_fetch_error(shared, project, Some(error.0.clone()));
            (Err(error), false)
        }
    };
    let after = shared.automations.cached(shared, project);
    if invalidated || shows_differently(&before, &after) {
        view::push(shared, project);
    }
    result
}

/// Whether what a list shows of `before` differs from `after`.
///
/// # Arguments
///
/// * `before` - the cache before a fetch.
/// * `after` - the cache after it.
///
/// # Returns
///
/// `true` when the declarations or the fetch error differ.
fn shows_differently(before: &Cached, after: &Cached) -> bool {
    before.declared != after.declared || before.fetch_error != after.fetch_error
}

/// `text` without the Project's secrets, at most [`ERROR_MAX`] characters.
///
/// # Arguments
///
/// * `shared` - the daemon's state.
/// * `project` - the Project whose secrets are taken out.
/// * `text` - a fetch's error.
///
/// # Returns
///
/// The redacted text, capped with an ellipsis when it was longer.
async fn safe(shared: &Shared, project: ProjectId, text: &str) -> String {
    let redacted = redact_project_text(shared, project, text).await;
    let mut capped: String = redacted.chars().take(ERROR_MAX).collect();
    if redacted.chars().count() > ERROR_MAX {
        capped.push('…');
    }
    capped
}

/// Records, for each automation the user turned on whose declared command
/// no longer matches the one they approved, that it changed: it stays off
/// until they turn it on again, even when the declaration is reverted.
/// Answers whether any was newly invalidated.
///
/// # Arguments
///
/// * `shared` - the daemon's state.
/// * `project` - the Project whose fetch just landed.
///
/// # Returns
///
/// `true` when at least one approval was newly invalidated.
fn invalidate_changed(shared: &Shared, project: ProjectId) -> bool {
    let Some(declared) = shared.automations.cached(shared, project).declared else {
        return false;
    };
    let mut store = shared.state.store();
    let Ok(enabled) = store::enabled(&store, project) else {
        return false;
    };
    let mut any = false;
    for (name, approved) in enabled {
        let Some(automation) = declared.get(&name) else {
            continue;
        };
        let state = state_of(
            automation.fingerprint(),
            Some(approved.fingerprint),
            approved.invalidated,
            false,
        );
        if state == AutomationState::Changed && !approved.invalidated {
            match store::invalidate(&mut store, project, name) {
                Ok(()) => any = true,
                Err(error) => {
                    tracing::warn!(%project, automation = %name, %error, "couldn't record that an approved command changed");
                }
            }
        }
    }
    any
}
