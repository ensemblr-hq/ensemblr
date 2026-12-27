//! A fetch of a Project's automation checkout, with everything that follows
//! from it (ADR 0250): the declarations and settings it verified are kept in
//! the store together with the approvals that changed command invalidates,
//! and only then cached; a failed fetch's error is its operation, its branch
//! and its exit status, never git's own text; and subscribers hear of every
//! change.

use std::future::Future;
use std::pin::Pin;

use ensemblr_core::automation::pickup::PickupScope;
use ensemblr_core::{AutomationName, ProjectId};

use super::checkout::{self, CheckoutError, Verified};
use super::{Cached, store, view};
use crate::shared::Shared;

/// Fetches `project`'s checkout and caches what it declares, or the error;
/// the declaration stays as the last good fetch left it when this one fails.
/// The verified settings and every approval whose command they no longer
/// declare are committed in one transaction, and the cache is published only
/// after it: a store that fails makes the fetch fail. Subscribers are told
/// when what they show changed.
///
/// The caller holds the Project's gate and has seen none of its runs queued
/// or running.
///
/// The future is boxed on purpose: every handler that fetches awaits it, so
/// the fetch's own chain (`checkout`, `git`, the store) stays out of their
/// layouts, which on Linux went past the compiler's query depth limit in the
/// tests.
///
/// # Arguments
///
/// * `shared` - the daemon's state.
/// * `project` - the Project.
///
/// # Errors
///
/// The [`CheckoutError`] of the fetch or of keeping what it verified.
pub(crate) fn refresh(
    shared: &Shared,
    project: ProjectId,
) -> Pin<Box<dyn Future<Output = Result<(), CheckoutError>> + Send + '_>> {
    Box::pin(async move {
        let before = shared.automations.cached(shared, project);
        let kept = match checkout::refresh(shared, project).await {
            Ok(revision) => keep(shared, project, &revision).await,
            Err(error) => Err(error),
        };
        let (result, invalidated) = match kept {
            Ok(invalidated) => (Ok(()), invalidated),
            Err(error) => {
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
    })
}

/// Verifies the checkout at `revision`, commits what it verified and the
/// approvals it invalidates, and then caches it.
///
/// # Arguments
///
/// * `shared` - the daemon's state.
/// * `project` - the Project.
/// * `revision` - the commit the checkout is at.
///
/// # Returns
///
/// `true` when at least one approval was newly invalidated.
///
/// # Errors
///
/// A [`CheckoutError`] when the settings can't be read, or the store can't
/// keep them; the cache is untouched then.
async fn keep(shared: &Shared, project: ProjectId, revision: &str) -> Result<bool, CheckoutError> {
    let Verified {
        revision,
        text,
        cached,
    } = checkout::verify(shared, project, revision).await?;
    let changed = changed_approvals(shared, project, &cached)?;
    store::put_checkout(
        &mut shared.state.store(),
        project,
        &revision,
        &text,
        &changed,
    )
    .map_err(|error| {
        tracing::warn!(%project, %error, "couldn't keep the automation checkout's settings");
        CheckoutError("couldn't keep the automation checkout's settings".to_owned())
    })?;
    shared.automations.put_cached(project, cached);
    Ok(!changed.is_empty())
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
/// `true` when the declarations, the fetch error, the pickup scope or which of
/// its lists can't be read differ.
fn shows_differently(before: &Cached, after: &Cached) -> bool {
    let scope = |cached: &Cached| {
        cached
            .settings
            .as_ref()
            .map(|settings| PickupScope::of(settings))
    };
    before.declared != after.declared
        || before.unread_links != after.unread_links
        || before.fetch_error != after.fetch_error
        || scope(before) != scope(after)
}

/// The automations the user turned on whose declared command, or marker and
/// prompt, in `cached` no longer matches the one they approved and whose approval
/// a fetch has not invalidated yet: each stays off until they turn it on again,
/// even when the declaration is reverted. The picked Issue links aren't declared:
/// each start compares those (`super::permit`).
///
/// # Arguments
///
/// * `shared` - the daemon's state.
/// * `project` - the Project whose fetch just verified `cached`.
/// * `cached` - what the fetch verified.
///
/// # Errors
///
/// A [`CheckoutError`] when the approvals can't be read.
fn changed_approvals(
    shared: &Shared,
    project: ProjectId,
    cached: &Cached,
) -> Result<Vec<AutomationName>, CheckoutError> {
    let Some(declared) = &cached.declared else {
        return Ok(Vec::new());
    };
    let enabled = store::enabled(&shared.state.store(), project).map_err(|error| {
        tracing::warn!(%project, %error, "couldn't read the approved automations");
        CheckoutError("couldn't read the approved automations".to_owned())
    })?;
    Ok(enabled
        .into_iter()
        .filter(|(name, approved)| {
            declared.get(name).is_some_and(|automation| {
                let declared = automation.action.fingerprint(&[]);
                !approved.invalidated && approved.fingerprint.action != declared.action
            })
        })
        .map(|(name, _)| name)
        .collect())
}
