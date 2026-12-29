//! The start of a Session in the Workspace a pass just made: under the Project's
//! gate, and tried again while only a lost ask is in its way.

use std::path::Path;
use std::sync::Arc;

use ensemblr_core::fleet::automations::Held;
use ensemblr_protocol::Failure;
use rusqlite::Transaction;
use tokio::sync::OwnedMutexGuard;

use super::super::takes;
use super::{Barred, HELD, OPEN_ATTEMPTS, Pass, Stop, TRYING_AGAIN, allowed, cancelled, root_of};
use crate::automation::charge::charge;
use crate::control::ops::conversation::{UnattendedRoot, start_unattended};
use crate::fleet::runner;
use crate::integrations::links;
use crate::shared::Shared;
use crate::store::StoreError;

/// Takes the gate of `pass`'s Project once this Machine has asked its Fleet and
/// no change of the Fleet's list is under way. It waits for both without the
/// gate, so a turn-off never waits for the network; whoever takes it asks
/// everything again.
pub(super) async fn asked_gate(shared: &Arc<Shared>, pass: &Pass) -> OwnedMutexGuard<()> {
    runner::ask(shared).await;
    drop(shared.fleet.change.lock().await);
    let gate = shared.automations.gate(pass.project);
    gate.lock_owned().await
}

/// Starts `root`, the Session of `pass` in the Workspace just made, with `used`
/// places taken before it. The answer inside is how that start went.
///
/// A lost ask (a publication clears it) and a busy change lock are waits, not
/// holds: an attempt that loses either gives `gate` back, waits for both and is
/// made again, at most [`OPEN_ATTEMPTS`] times. The change lock isn't kept over
/// the open, whose first steps may wait on a Harness.
///
/// # Errors
///
/// [`Barred`] when it may not start, or this Machine's permission or the picks
/// changed before it was recorded.
pub(super) async fn open_session(
    shared: &Arc<Shared>,
    pass: &Pass,
    root: impl Fn() -> UnattendedRoot + Send,
    used: usize,
    mut gate: OwnedMutexGuard<()>,
) -> Result<Result<(), Failure>, Barred> {
    let membership = runner::membership(shared);
    for _ in 0..OPEN_ATTEMPTS {
        match open_once(shared, pass, root(), used, membership).await {
            Err(Barred::Unasked) => {
                tracing::debug!(project = %pass.project, "{TRYING_AGAIN}");
            }
            answered => return answered,
        }
        drop(gate);
        gate = asked_gate(shared, pass).await;
    }
    Err(Barred::Unasked)
}

/// One attempt of [`open_session`], for the Fleet this Machine was in under
/// `membership`. Every check is made under the gate, and the last ones in the
/// transaction that records the Session, which holds the change lock.
///
/// # Errors
///
/// As [`open_session`], and [`Barred::Unasked`] when the ask or the change lock
/// was lost.
async fn open_once(
    shared: &Arc<Shared>,
    pass: &Pass,
    root: UnattendedRoot,
    used: usize,
    membership: runner::Membership,
) -> Result<Result<(), Failure>, Barred> {
    allowed(shared, pass, used)?;
    let repository = runner::repository(shared, pass.project).map_err(|_| cancelled(HELD))?;
    if runner::membership(shared) != membership
        || pass.repository.as_deref() != Some(repository.as_deref().unwrap_or_default())
    {
        return Err(Barred::Stop(cancelled(HELD)));
    }
    let checkout = root_of(shared, pass)?;
    let session = root.id;
    let mut barred = None;
    let may = |sql: &Transaction<'_>| {
        let refused = StoreError::Refused("the pickup may not start by now");
        let Some(change) = runner::try_still(shared, membership) else {
            barred = Some(Barred::Unasked);
            return Err(refused);
        };
        barred = match runner::allowed_for(shared, repository.as_deref()) {
            Err(Held::Unasked) => Some(Barred::Unasked),
            Ok(()) if takes::covers(shared, repository.as_deref(), &pass.sources) => {
                (!same_basis(sql, pass, &checkout)?).then_some(Barred::Stop(Stop::Cancelled(None)))
            }
            _ => Some(Barred::Stop(cancelled(HELD))),
        };
        if barred.is_some() {
            return Err(refused);
        }
        charge(sql, pass.project, repository.as_deref())?;
        takes::capture(sql, session, &pass.sources)?;
        Ok(change)
    };
    let started = Box::pin(start_unattended(shared, root, may)).await;
    if matches!(barred, Some(Barred::Stop(Stop::Cancelled(None)))) {
        takes::schedule(shared, pass.project);
    }
    barred.map_or(Ok(started), Err)
}

/// Whether the Issue links picked for `pass`'s Project, whose checkout is at
/// `root`, and the tracker accounts are still the ones it read by, as the
/// transaction `sql` that is about to record a Session reads them.
///
/// # Errors
///
/// A [`StoreError`] when they can't be read.
fn same_basis(sql: &Transaction<'_>, pass: &Pass, root: &Path) -> Result<bool, StoreError> {
    let picked = links::picked_in(sql, pass.project, root)?;
    Ok(takes::Basis::read(sql, &picked)? == pass.declared.basis)
}
