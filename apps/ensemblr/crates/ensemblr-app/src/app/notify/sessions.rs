//! What each Session's state change says to the user (phase 8; the plan's
//! §1.7): a turn that ended with something unread finished, a Session that
//! waits for an approval or an answer needs the user, a turn that failed
//! failed. Pure: the states seen last time in, what happened out. The
//! first sight of the summaries says nothing, so a start doesn't announce
//! what was already there; a closed Session is forgotten. Only a Session
//! the user talks to says anything: a sub-agent never does (ADR 0158).

use std::collections::HashMap;

use ensemblr_client::{SessionState, SessionSummary};
use ensemblr_core::SessionId;
use ensemblr_core::timeline::TurnFailure;

/// What happened to a Session that is worth a notification.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Happened {
    /// Its turn ended, and it has entries the user hasn't read.
    Finished,
    /// It waits for the user: Questions when `question`, else an approval.
    NeedsYou {
        /// It asks Questions rather than for an approval.
        question: bool,
    },
    /// Its turn failed.
    Failed(TurnFailure),
}

/// Each Session's state when the summaries were last seen; `None` before
/// the first time.
#[derive(Debug, Default)]
pub(super) struct Seen(Option<HashMap<SessionId, SessionState>>);

impl Seen {
    /// What happened to `sessions` since they were last seen, and they are
    /// remembered as they are now.
    pub(super) fn changes<'a>(
        &mut self,
        sessions: impl IntoIterator<Item = &'a SessionSummary>,
    ) -> Vec<(SessionId, Happened)> {
        let before = self.0.take();
        let mut now = HashMap::new();
        let mut happened = Vec::new();
        for summary in sessions {
            // A sub-agent reports to its parent, never to the user (ADR 0158).
            if summary.state == SessionState::Closed || summary.depth > 0 {
                continue;
            }
            now.insert(summary.id, summary.state);
            let Some(before) = before.as_ref() else {
                continue;
            };
            // A Session first seen now was, as far as the user knew, idle.
            let was = before
                .get(&summary.id)
                .copied()
                .unwrap_or(SessionState::Idle);
            if let Some(what) = what_happened(was, summary) {
                happened.push((summary.id, what));
            }
        }
        self.0 = Some(now);
        happened
    }
}

/// The Sessions whose Harness is silent right now, so a silence notifies
/// once however many activity updates repeat it.
#[derive(Debug, Default)]
pub(super) struct Silent(std::collections::HashSet<SessionId>);

impl Silent {
    /// Notes whether `session` is `silent` now; true only when it just
    /// went silent, not while it stays so.
    pub(super) fn see(&mut self, session: SessionId, silent: bool) -> bool {
        if silent {
            self.0.insert(session)
        } else {
            self.0.remove(&session);
            false
        }
    }
}

/// What going from `was` to `now`'s state says.
fn what_happened(was: SessionState, now: &SessionSummary) -> Option<Happened> {
    let ran = matches!(
        was,
        SessionState::Starting
            | SessionState::Running
            | SessionState::AwaitingApproval
            | SessionState::AwaitingAnswer
    );
    match now.state {
        _ if now.state == was => None,
        SessionState::AwaitingApproval => Some(Happened::NeedsYou { question: false }),
        SessionState::AwaitingAnswer => Some(Happened::NeedsYou { question: true }),
        // The user stopped it: nothing to tell them.
        SessionState::Failed {
            failure: TurnFailure::Interrupted,
        } => None,
        SessionState::Failed { failure } if !matches!(was, SessionState::Failed { .. }) => {
            Some(Happened::Failed(failure))
        }
        SessionState::Idle if ran && now.unread > 0 => Some(Happened::Finished),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_client::{SessionState, SessionSummary};
    use ensemblr_core::timeline::TurnFailure;
    use ensemblr_core::{HarnessId, SessionId, WorkspaceId};

    use super::{Happened, Seen, Silent};

    fn session(n: u128, state: SessionState, unread: u32) -> SessionSummary {
        SessionSummary {
            unread,
            ..SessionSummary::new(
                SessionId::from_uuid(uuid::Uuid::from_u128(n)),
                WorkspaceId::from_uuid(uuid::Uuid::from_u128(100)),
                HarnessId::ClaudeCode,
                None,
                state,
            )
        }
    }

    fn id(n: u128) -> SessionId {
        SessionId::from_uuid(uuid::Uuid::from_u128(n))
    }

    #[test]
    fn the_first_sight_of_the_summaries_says_nothing() {
        let mut seen = Seen::default();
        let first = [
            session(1, SessionState::AwaitingApproval, 0),
            session(2, SessionState::Idle, 3),
        ];
        assert_eq!(seen.changes(&first), Vec::new());
        assert_eq!(seen.changes(&first), Vec::new());
    }

    #[test]
    fn a_session_that_finishes_needs_you_or_fails_says_so_once() {
        let mut seen = Seen::default();
        seen.changes(&[
            session(1, SessionState::Running, 0),
            session(2, SessionState::Running, 0),
            session(3, SessionState::Running, 0),
            session(4, SessionState::Running, 0),
        ]);
        let failed = SessionState::Failed {
            failure: TurnFailure::Billing,
        };
        let now = [
            session(1, SessionState::Idle, 2),
            session(2, SessionState::AwaitingAnswer, 0),
            session(3, failed, 1),
            // Read already: an ended turn the user saw says nothing.
            session(4, SessionState::Idle, 0),
        ];
        assert_eq!(
            seen.changes(&now),
            vec![
                (id(1), Happened::Finished),
                (id(2), Happened::NeedsYou { question: true }),
                (id(3), Happened::Failed(TurnFailure::Billing)),
            ]
        );
        assert_eq!(seen.changes(&now), Vec::new());
    }

    #[test]
    fn a_sub_agent_that_finishes_needs_you_or_fails_says_nothing() {
        let at_depth = |n, state, unread, depth| SessionSummary {
            depth,
            ..session(n, state, unread)
        };
        let mut seen = Seen::default();
        seen.changes(&[
            at_depth(1, SessionState::Running, 0, 1),
            at_depth(2, SessionState::Running, 0, 2),
            at_depth(3, SessionState::Running, 0, 1),
        ]);
        let failed = SessionState::Failed {
            failure: TurnFailure::Billing,
        };
        assert_eq!(
            seen.changes(&[
                at_depth(1, SessionState::Idle, 2, 1),
                at_depth(2, SessionState::AwaitingApproval, 0, 2),
                at_depth(3, failed, 1, 1),
            ]),
            Vec::new()
        );
    }

    #[test]
    fn a_new_session_waiting_says_so_and_a_stopped_or_closed_one_doesnt() {
        let mut seen = Seen::default();
        seen.changes(&[session(1, SessionState::Running, 0)]);
        let stopped = SessionState::Failed {
            failure: TurnFailure::Interrupted,
        };
        assert_eq!(
            seen.changes(&[
                session(1, stopped, 1),
                session(2, SessionState::AwaitingApproval, 0),
            ]),
            vec![(id(2), Happened::NeedsYou { question: false })]
        );
        // Closed, then seen again as if new: it was forgotten.
        seen.changes(&[session(2, SessionState::Closed, 0)]);
        assert_eq!(
            seen.changes(&[session(2, SessionState::AwaitingApproval, 0)]),
            vec![(id(2), Happened::NeedsYou { question: false })]
        );
    }

    #[test]
    fn a_silence_notifies_once_until_the_harness_answers_again() {
        let mut silent = Silent::default();
        assert!(silent.see(id(1), true));
        assert!(!silent.see(id(1), true));
        assert!(!silent.see(id(1), false));
        assert!(silent.see(id(1), true));
        assert!(silent.see(id(2), true));
    }
}
