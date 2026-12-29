//! A fetch of a Project's automation checkout, with everything that follows
//! from it (ADR 0250): the declarations and settings it verified are kept in
//! the store together with the approvals that changed command invalidates,
//! and only then cached; a failed fetch's error is its operation, its branch
//! and its exit status, never git's own text; and subscribers hear of every
//! change.

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use ensemblr_core::automation::pickup::PickupScope;
use ensemblr_core::{AutomationName, ProjectId};

use super::checkout::{self, CheckoutError, Verified};
use super::{Cached, pickup, store, view};
use crate::shared::Shared;

/// How long following the Base branch waits before it looks again whether a run still holds
/// the Project.
const BUSY_PAUSE: Duration = Duration::from_secs(30);

/// Reads what `project` in `shared` declares again in the background when its
/// Base branch has another remote tip than was verified last, whoever fetched
/// it. `fetch` fetches it first. It does so with no automation on too, since
/// that is how the apps hear of one just merged. A run that holds the Project
/// is waited for, by one task for each Project.
pub(crate) fn follow_base(shared: &Arc<Shared>, project: ProjectId, fetch: bool) {
    let state = Arc::clone(shared);
    shared.tasks.spawn(async move {
        if fetch && let Err(error) = checkout::base_tip(&state, project, true).await {
            tracing::warn!(%project, %error, "couldn't fetch the Base branch");
        }
        if !crate::state::lock(&state.automations.following).insert(project) {
            return;
        }
        while !follow_when_idle(&state, project).await {
            tokio::time::sleep(BUSY_PAUSE).await;
        }
    });
}

/// Brings `project` in `shared` to its fetched tip under its gate. Returns
/// `false`, having done nothing, while a run holds the Project. A failure is
/// logged, and tried again once the branch is next seen to move. The Project
/// counts as waiting until just before the tip is read, so a branch that moves
/// after that is read again. Of all Projects, `FOLLOWS_AT_ONCE` are here at
/// once; one that waits for a run gives its place back meanwhile.
pub(super) async fn follow_when_idle(shared: &Arc<Shared>, project: ProjectId) -> bool {
    let _place = shared.automations.follows.acquire().await;
    let gate = shared.automations.gate(project);
    let _held = gate.lock().await;
    let exists = shared.state.records().projects.contains_key(&project);
    let active = store::active(&shared.state.store(), project);
    if exists && matches!(active, Ok(Some(_))) {
        return false;
    }
    crate::state::lock(&shared.automations.following).remove(&project);
    let moved = match active {
        Ok(_) if !exists => Ok(false),
        Ok(_) => to_fetched_tip(shared, project).await,
        Err(error) => Err(CheckoutError(error.to_string())),
    };
    match moved {
        Ok(true) => pickup::takes::schedule(shared, project),
        Ok(false) => {}
        Err(error) => tracing::warn!(%project, %error, "couldn't follow the Base branch"),
    }
    true
}

/// Moves `project`'s checkout in `shared` to the tip fetched last and keeps what
/// it declares there. Returns `false` when it was verified there already, or
/// nothing was ever fetched. A tip that went back to the verified one after
/// another was refused is verified again, which clears that one's error. The
/// caller holds the gate, with no run open.
///
/// # Errors
///
/// The [`CheckoutError`] of the lookup, or of [`settle`].
async fn to_fetched_tip(shared: &Shared, project: ProjectId) -> Result<bool, CheckoutError> {
    let Some(tip) = checkout::base_tip(shared, project, false).await? else {
        return Ok(false);
    };
    let held = store::checkout(&shared.state.store(), project)
        .map_err(|error| CheckoutError(error.to_string()))?;
    let refused = shared.automations.cached(shared, project).refused;
    if refused.is_none() && held.is_some_and(|(revision, _)| revision == tip) {
        return Ok(false);
    }
    settle(shared, project, Ok(tip)).await.map(|()| true)
}

/// Fetches `project`'s checkout in `shared` and caches what it declares, or the error;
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
/// # Errors
///
/// The [`CheckoutError`] of the fetch or of keeping what it verified.
pub(crate) fn refresh(
    shared: &Shared,
    project: ProjectId,
) -> Pin<Box<dyn Future<Output = Result<(), CheckoutError>> + Send + '_>> {
    Box::pin(async move {
        let fetched = checkout::base_tip(shared, project, true).await;
        let tip = fetched.and_then(|tip| {
            tip.ok_or_else(|| CheckoutError("the remote has no Base branch".to_owned()))
        });
        settle(shared, project, tip).await
    })
}

/// Moves `project`'s checkout in `shared` to `tip` and keeps what it declares
/// there, or the error `tip` is, as [`refresh`] says.
///
/// # Errors
///
/// The [`CheckoutError`] in `tip`, of the move or of keeping what it verified.
async fn settle(
    shared: &Shared,
    project: ProjectId,
    tip: Result<String, CheckoutError>,
) -> Result<(), CheckoutError> {
    let before = shared.automations.cached(shared, project);
    let fetched = tip.as_ref().ok().cloned();
    let kept = match tip {
        Ok(revision) => keep(shared, project, &revision).await,
        Err(error) => Err(error),
    };
    let (result, invalidated) = match kept {
        Ok(invalidated) => (Ok(()), invalidated),
        Err(error) => {
            let said = Some(error.0.clone());
            shared
                .automations
                .put_fetch_error(shared, project, said, fetched);
            (Err(error), false)
        }
    };
    let after = shared.automations.cached(shared, project);
    if invalidated || shows_differently(&before, &after) {
        view::push(shared, project);
    }
    result
}

/// Verifies `project`'s `revision` and has the checkout there, commits what it
/// verified and the approvals it invalidates to the store in `shared`, and then
/// caches it. Returns whether an approval was newly invalidated.
///
/// # Errors
///
/// A [`CheckoutError`] when the checkout can't be moved, the settings can't be
/// read, or the store can't keep them; the cache is untouched then.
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
    crate::state::lock(&shared.automations.takes_dirty).insert(project);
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
