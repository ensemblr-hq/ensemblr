//! Update latency from the fake's stamps, ` [[t:N]]` with `N` on
//! `CLOCK_MONOTONIC`, which every process shares: a sample is the time a
//! change reached the bench's client minus its stamp. A stamp counts only
//! when it is newer than the Session's newest, so an entry repeating its
//! block's text, or a resync repeating what came before, counts nothing
//! twice. The same changes give the scenario check: words and tool calls
//! of the visible Sessions.

use std::collections::HashMap;

use ensemblr_client::{SessionChange, SessionView};
use ensemblr_core::SessionId;
use ensemblr_core::timeline::{EntryKind, TimelineEntry};
use ensemblr_fake_harness::stamps;

/// What the visible Sessions' feeds showed.
#[derive(Debug, Default)]
pub(crate) struct Latency {
    /// Each Session's newest stamp.
    newest: HashMap<SessionId, u64>,
    /// Arrival minus stamp, in nanoseconds, while measuring.
    pub(crate) samples: Vec<u64>,
    /// Stamps that arrived before their time, while measuring.
    pub(crate) negative: u64,
    /// Words of finished text and thinking, stamps left out, while
    /// measuring.
    pub(crate) words: u64,
    /// Tool calls, while measuring.
    pub(crate) tool_calls: u64,
}

impl Latency {
    /// A frame of `session`'s changes, read at `arrival`.
    pub(crate) fn changes(
        &mut self,
        session: SessionId,
        changes: &[SessionChange],
        arrival: u64,
        measuring: bool,
    ) {
        for change in changes {
            match change {
                SessionChange::Append { text, .. } => {
                    self.stamps(session, text, arrival, measuring);
                }
                SessionChange::Entry { entry, .. } => {
                    self.entry(session, entry, arrival, measuring);
                }
                SessionChange::Begin { .. }
                | SessionChange::Summary { .. }
                | SessionChange::Detail { .. }
                | SessionChange::Activity(_) => {}
            }
        }
    }

    /// A view of `session` (a resync, or where a subscription starts),
    /// read at `arrival`. Only its stamps count: its entries may have come
    /// as changes already.
    pub(crate) fn view(
        &mut self,
        session: SessionId,
        view: &SessionView,
        arrival: u64,
        measuring: bool,
    ) {
        for entry in &view.entries {
            if let EntryKind::Text { text, .. } | EntryKind::Thinking { text, .. } = &entry.kind {
                self.stamps(session, text, arrival, measuring);
            }
        }
        for block in &view.live {
            self.stamps(session, &block.text, arrival, measuring);
        }
    }

    fn entry(&mut self, session: SessionId, entry: &TimelineEntry, arrival: u64, measuring: bool) {
        let own = entry.parent_call.is_none();
        match &entry.kind {
            EntryKind::Text { text, .. } | EntryKind::Thinking { text, .. } => {
                self.stamps(session, text, arrival, measuring);
                if measuring && own {
                    self.words += words(text);
                }
            }
            EntryKind::ToolCall { .. } if measuring && own => self.tool_calls += 1,
            _ => {}
        }
    }

    /// Takes the stamps of `text` of `session`, read at `arrival`, as
    /// [`sample_stamps`] does.
    fn stamps(&mut self, session: SessionId, text: &str, arrival: u64, measuring: bool) {
        sample_stamps(
            text,
            arrival,
            measuring,
            self.newest.entry(session).or_default(),
            &mut self.samples,
            &mut self.negative,
        );
    }
}

/// Takes each stamp of `text` newer than `newest`, and moves `newest` on to
/// it. While `measuring`, the time from the stamp to `arrival` goes into
/// `samples`, or a stamp that arrived before its time is counted in
/// `negative`.
pub(crate) fn sample_stamps(
    text: &str,
    arrival: u64,
    measuring: bool,
    newest: &mut u64,
    samples: &mut Vec<u64>,
    negative: &mut u64,
) {
    for stamp in stamps(text) {
        if stamp <= *newest {
            continue;
        }
        *newest = stamp;
        if !measuring {
            continue;
        }
        match arrival.checked_sub(stamp) {
            Some(latency) => samples.push(latency),
            None => *negative += 1,
        }
    }
}

/// The words of `text`, its stamps left out.
fn words(text: &str) -> u64 {
    let count = text
        .split_whitespace()
        .filter(|word| !word.starts_with("[[t:"))
        .count();
    u64::try_from(count).unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests {
    use ensemblr_client::{
        LiveBlock, LiveKind, SessionChange, SessionDetail, SessionState, SessionSummary,
        SessionView,
    };
    use ensemblr_core::timeline::{EntryKind, TimelineEntry, TimelineSeq};
    use ensemblr_core::{HarnessId, SessionId, WorkspaceId};

    use super::Latency;

    fn session() -> SessionId {
        "01890a5d-ac96-774b-bcce-b302099a8057".parse().unwrap()
    }

    fn append(text: &str) -> SessionChange {
        SessionChange::Append {
            block: 1,
            text: text.to_owned(),
        }
    }

    fn entry(kind: EntryKind, parent_call: Option<&str>) -> SessionChange {
        SessionChange::Entry {
            entry: TimelineEntry {
                seq: TimelineSeq(1),
                turn: 1,
                at: 0,
                parent_call: parent_call.map(str::to_owned),
                kind,
            },
            completes: Some(1),
        }
    }

    fn text(text: &str) -> EntryKind {
        EntryKind::Text {
            text: text.to_owned(),
            incomplete: false,
        }
    }

    #[test]
    fn a_stamp_counts_once_though_its_entry_repeats_it() {
        let mut latency = Latency::default();

        latency.changes(
            session(),
            &[append("the [[t:100]] parser [[t:200]]")],
            1_000,
            true,
        );
        latency.changes(
            session(),
            &[entry(text("the [[t:100]] parser [[t:200]]"), None)],
            5_000,
            true,
        );
        latency.changes(session(), &[append(" reads [[t:900]]")], 1_500, true);

        assert_eq!(latency.samples, [900, 800, 600]);
        assert_eq!(latency.words, 2);
        assert_eq!(latency.negative, 0);
    }

    #[test]
    fn stamps_read_before_the_window_only_move_the_newest_on() {
        let mut latency = Latency::default();

        latency.changes(session(), &[append("a [[t:100]]")], 1_000, false);
        latency.changes(session(), &[entry(text("a [[t:100]]"), None)], 2_000, true);

        assert_eq!(latency.samples, [] as [u64; 0]);
        assert_eq!(latency.words, 1);
    }

    #[test]
    fn a_stamp_from_the_future_is_counted_as_a_fault() {
        let mut latency = Latency::default();

        latency.changes(session(), &[append("a [[t:2000]]")], 1_000, true);

        assert_eq!(latency.samples, [] as [u64; 0]);
        assert_eq!(latency.negative, 1);
    }

    #[test]
    fn a_resync_adds_only_the_stamps_not_seen_yet() {
        let mut latency = Latency::default();
        latency.changes(session(), &[append("a [[t:100]]")], 1_000, true);
        let view = SessionView {
            summary: SessionSummary::new(
                session(),
                "01890a5d-ac96-774b-bcce-b302099a8058"
                    .parse::<WorkspaceId>()
                    .unwrap(),
                HarnessId::Fake,
                None,
                SessionState::Running,
            ),
            detail: SessionDetail::default(),
            entries: vec![TimelineEntry {
                seq: TimelineSeq(1),
                turn: 1,
                at: 0,
                parent_call: None,
                kind: text("a [[t:100]] b [[t:300]]"),
            }],
            live: vec![LiveBlock {
                block: 2,
                kind: LiveKind::Thinking,
                text: "c [[t:400]]".to_owned(),
            }],
            earlier: false,
        };

        latency.view(session(), &view, 2_000, true);

        assert_eq!(latency.samples, [900, 1_700, 1_600]);
        assert_eq!(latency.words, 0);
    }

    #[test]
    fn only_the_sessions_own_tool_calls_and_words_count() {
        let mut latency = Latency::default();
        let call = EntryKind::ToolCall {
            call: "call-1".to_owned(),
            tool: "Read".to_owned(),
            input: serde_json::json!({}),
        };

        latency.changes(
            session(),
            &[
                entry(call.clone(), None),
                entry(call, Some("call-3")),
                entry(text("one two three"), Some("call-3")),
            ],
            1,
            true,
        );

        assert_eq!(latency.tool_calls, 1);
        assert_eq!(latency.words, 0);
    }
}
