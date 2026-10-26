//! A Session's usage as its actor folds it: what a cost report adds, and
//! which events are deltas (the metrics count them).

use ensemblr_harness::{Delta, Event, PartialMessage, StreamEvent};

/// A Session's cost after its Harness reported `reported` more, given it
/// had `known`. A Harness process starts counting from nothing, so the
/// first cost a new process reports (`first`) is its whole total: for
/// Claude Code, whose total survives a resume, that holds what the
/// Session cost before, which counts once. A first report below what is
/// known is a process that counts only itself, and adds.
pub(super) fn cost_after(known: Option<u64>, reported: u64, first: bool) -> u64 {
    let known = known.unwrap_or(0);
    if first && reported >= known {
        reported
    } else {
        known.saturating_add(reported)
    }
}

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

#[cfg(test)]
mod tests {
    use super::cost_after;

    #[test]
    fn a_new_processs_first_cost_counts_what_it_holds_once() {
        // Claude Code resumed: its first total holds the 300 the Session cost.
        assert_eq!(cost_after(Some(300), 450, true), 450);
        // Then each turn adds.
        assert_eq!(cost_after(Some(450), 20, false), 470);
        // A process that counts only itself adds from the start.
        assert_eq!(cost_after(Some(300), 40, true), 340);
        assert_eq!(cost_after(None, 40, true), 40);
    }
}
