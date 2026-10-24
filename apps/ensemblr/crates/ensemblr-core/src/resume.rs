//! How a recorded Session's Harness starts again after the daemon
//! restarted (spec 5): it continues the same conversation, or fails with a
//! code. It never quietly starts a fresh one.

use crate::id::HarnessSessionId;
use crate::session::SessionRecord;

/// How to start a recorded Session's Harness again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Opening {
    /// Continue this conversation; a Harness that can't fails the open.
    Resume(HarnessSessionId),
    /// Start a new conversation under this id, the daemon's: the Harness
    /// never kept a message of it. If the Harness says the id is taken, it
    /// kept one the daemon never heard of, and resuming it continues it.
    NewElseResume(HarnessSessionId),
    /// Start a new conversation whose id the Harness picks (Codex before
    /// it named a thread): there was nothing to lose.
    Fresh,
}

/// How to start `record` again. `own` is the id the daemon gave its
/// Harness, used when the record names none; `picks_id` says the Harness
/// picks its own ids (Codex).
#[must_use]
#[expect(clippy::unimplemented, reason = "phase 6 step 0: Builder B implements")]
pub fn opening(record: &SessionRecord, own: HarnessSessionId, picks_id: bool) -> Opening {
    let _ = (record, own, picks_id);
    unimplemented!("phase 6, Builder B")
}
