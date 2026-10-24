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
///
/// A conversation the Harness kept, or a thread a Harness that picks ids
/// named, only resumes. One the daemon named but nothing proves kept
/// starts new under its id, or resumes if the Harness says the id is
/// taken. Only a Harness that picks ids and never named one starts fresh.
#[must_use]
pub fn opening(record: &SessionRecord, own: HarnessSessionId, picks_id: bool) -> Opening {
    match record.harness_session {
        Some(id) if record.resumable || picks_id => Opening::Resume(id),
        Some(id) => Opening::NewElseResume(id),
        None if picks_id => Opening::Fresh,
        None if record.resumable => Opening::Resume(own),
        None => Opening::NewElseResume(own),
    }
}

#[cfg(test)]
mod tests {
    use super::{Opening, opening};
    use crate::id::HarnessSessionId;
    use crate::session::{HarnessId, SessionRecord};

    fn id(n: u8) -> HarnessSessionId {
        format!("0192f2a0-7c1e-7d3a-9b4e-0000000000{n:02}")
            .parse()
            .unwrap()
    }

    fn record(harness_session: Option<HarnessSessionId>, resumable: bool) -> SessionRecord {
        SessionRecord {
            harness_session,
            resumable,
            ..SessionRecord::opened(HarnessId::ClaudeCode, None)
        }
    }

    #[test]
    fn a_kept_conversation_only_resumes() {
        assert_eq!(
            opening(&record(Some(id(1)), true), id(2), false),
            Opening::Resume(id(1))
        );
        assert_eq!(
            opening(&record(Some(id(1)), true), id(2), true),
            Opening::Resume(id(1))
        );
        assert_eq!(
            opening(&record(None, true), id(2), false),
            Opening::Resume(id(2))
        );
    }

    #[test]
    fn a_named_thread_of_a_harness_that_picks_ids_only_resumes() {
        assert_eq!(
            opening(&record(Some(id(1)), false), id(2), true),
            Opening::Resume(id(1))
        );
    }

    #[test]
    fn an_unproven_conversation_starts_new_under_its_id_else_resumes() {
        assert_eq!(
            opening(&record(Some(id(1)), false), id(2), false),
            Opening::NewElseResume(id(1))
        );
        assert_eq!(
            opening(&record(None, false), id(2), false),
            Opening::NewElseResume(id(2))
        );
    }

    #[test]
    fn only_a_harness_that_picks_ids_and_named_none_starts_fresh() {
        assert_eq!(opening(&record(None, false), id(2), true), Opening::Fresh);
    }
}
