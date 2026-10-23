//! An event as a log holds it.

use crate::hlc::Hlc;
use crate::id::EventId;
use crate::subject::Subject;

/// An event as a log holds it: who wrote it and when, what it is about, and
/// its payload. The payload is the app's own event once read, or `String`:
/// the JSON exactly as first written, which the log stores and the wire
/// carries, never encoded again, so every Machine keeps the same bytes
/// (ADR 0011, 0073).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recorded<P> {
    /// The event's id.
    pub id: EventId,
    /// When it was written, on the clock that orders the log.
    pub at: Hlc,
    /// What it is about, if it is about one thing.
    pub subject: Option<Subject>,
    /// The event.
    pub payload: P,
}
