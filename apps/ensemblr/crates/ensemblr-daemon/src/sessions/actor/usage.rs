//! Which events are deltas, as the actor's metrics count them.

use ensemblr_harness::{Delta, Event, PartialMessage, StreamEvent};

/// Whether `event` is a text, thinking or tool-input delta.
pub(super) const fn is_delta(event: &Event) -> bool {
    matches!(
        event,
        Event::Partial(PartialMessage {
            event: StreamEvent::ContentBlockDelta {
                delta: Delta::Text { .. } | Delta::Thinking { .. } | Delta::InputJson { .. },
                ..
            },
            ..
        })
    )
}
