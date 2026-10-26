//! Plan Mode and AFK per Session (phase 11, Builder B; GLOSSARY): the
//! toggles, recorded as `ModeEvent`s on the Workspace's Subject so another
//! Machine has them (Q6); turning one on turns the other off; turning Plan
//! Mode off while a plan waits dismisses the review. The gate reads each
//! Session's [`Modes`] snapshot, kept current on every event, never the
//! records' lock (ADR 0108's hot path).
//!
//! It also gathers each turn's preamble facts ([`preamble`]) and refuses a
//! message while a plan waits ([`check_send`]).

use std::sync::Arc;

use ensemblr_core::SessionId;
use ensemblr_core::modes::ModeChange;
use ensemblr_protocol::{Failure, Response};

use crate::shared::Shared;

/// The gate's snapshot of every running Session's moment.
#[derive(Debug, Default)]
pub(crate) struct Modes {}

/// `SetSessionModes` → `Agent(Modes)`: records the change, updates the
/// summary's `modes` and the gate's snapshot, and notes it in the
/// timeline; dismisses a waiting plan when Plan Mode goes off.
#[expect(clippy::unused_async, reason = "phase 11 step 0: Builder B implements")]
pub(crate) async fn set(
    shared: &Arc<Shared>,
    session: SessionId,
    change: ModeChange,
) -> Result<Response, Failure> {
    let _ = (shared, session, change);
    Err(Failure::Unsupported)
}

/// Before a message is delivered: `plan_review_pending` while the
/// Session's plan waits for the user.
///
/// # Errors
///
/// `agent` `plan_review_pending`.
#[expect(
    clippy::unnecessary_wraps,
    reason = "phase 11 step 0: Builder B reads the plan's state"
)]
pub(crate) fn check_send(shared: &Shared, session: SessionId) -> Result<(), Failure> {
    let _ = (shared, session);
    // shortcut: step 0 never refuses; Builder B reads the plan's state.
    Ok(())
}

/// The preamble of `session`'s next turn, from its modes, role, plan,
/// linked directories (`crate::links::dirs`) and a restore's note
/// (`crate::checkpoints::take_restored`), through
/// `ensemblr_policy::brief::preamble`. `None` when it has nothing to say,
/// so the turn's text is the prompt alone.
pub(crate) fn preamble(shared: &Shared, session: SessionId) -> Option<String> {
    let _ = (shared, session);
    // shortcut: step 0 says nothing; Builder B gathers the facts.
    None
}
