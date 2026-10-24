//! A Session's timeline read back from the store, a page at a time
//! (phase 6, Builder C; ADR 0108): `ReadTimeline` answers the entries
//! before a point, or the latest, newest last, from one indexed query on
//! `timeline`'s key, so a 10,000-entry transcript's first page is one
//! query of 100 rows. Entries the writer still holds are in the page too.

use std::sync::Arc;

use ensemblr_core::SessionId;
use ensemblr_core::timeline::TimelineSeq;
use ensemblr_protocol::{Failure, Response};

use crate::shared::Shared;

/// `ReadTimeline` → `Timeline`.
///
/// # Errors
///
/// `unknown_session`; `invalid_request` for a `limit` of 0 or over 500.
#[expect(clippy::unused_async, reason = "phase 6 step 0: Builder C implements")]
pub(crate) async fn read(
    shared: &Arc<Shared>,
    session: SessionId,
    before: Option<TimelineSeq>,
    limit: u32,
) -> Result<Response, Failure> {
    let _ = (shared, session, before, limit);
    Err(Failure::Unsupported)
}
