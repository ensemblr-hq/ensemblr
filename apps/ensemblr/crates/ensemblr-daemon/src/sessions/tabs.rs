//! The chat tabs' order (phase 8, Builder A): the daemon's, as the
//! Board's is (ADR 0105), so the app's strip and phase 12's `list_tabs`
//! agree. A Session's tab sorts by `(rank, id)` among its Workspace's
//! Sessions that aren't closed; `MoveSession` gives it a rank between its
//! new neighbours' (`ensemblr_core::board::rank_between`), records
//! `WorkspaceEvent::SessionMoved`, and updates its feed's summary, which
//! reaches every summaries subscriber.

use std::sync::Arc;

use ensemblr_core::SessionId;
use ensemblr_protocol::{Failure, SessionSummary};

use crate::shared::Shared;

/// `MoveSession`: puts `session`'s tab before `before`'s, or last → its
/// summary.
///
/// # Errors
///
/// `unknown_session` for either; `session_closed`; `invalid_request`
/// (field `before`) for a Session of another Workspace, or itself.
#[expect(clippy::unimplemented, reason = "phase 8 step 0: Builder A moves tabs")]
pub(crate) fn move_session(
    shared: &Arc<Shared>,
    session: SessionId,
    before: Option<SessionId>,
) -> Result<SessionSummary, Failure> {
    let _ = (shared, session, before);
    unimplemented!("phase 8, Builder A")
}
