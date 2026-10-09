//! The latency log: how long the Quick panel takes to show, and how long
//! Claude takes to start answering. Lines go to the `concierge::latency`
//! target, so `CONCIERGE_LOG=concierge::latency=info` shows only these.
//! `docs/measurements/` keeps the numbers.

use std::time::Instant;

use crate::command::Source;

/// GPUI started the Quick panel's first frame, `since` the command that
/// opened it arrived from `source`. Drawing and presenting come after.
pub(crate) fn quick_panel_visible(source: Source, since: Instant) {
    tracing::info!(
        target: "concierge::latency",
        event = "quick_panel_visible",
        source = source.name(),
        micros = micros(since),
    );
}

/// Claude's first token of a turn arrived, `since` the user's message was
/// sent.
pub(crate) fn first_token(since: Instant) {
    tracing::info!(
        target: "concierge::latency",
        event = "first_token",
        micros = micros(since),
    );
}

fn micros(since: Instant) -> u64 {
    u64::try_from(since.elapsed().as_micros()).unwrap_or(u64::MAX)
}
