//! What a Workspace's agents are doing, folded from its Sessions for the
//! sidebar, the Board and the tray (ADR 0108: status only). The daemon
//! computes it, so both the app and the CLI show the same thing.
//!
//! A Workspace's mark is its most urgent Session's: needs you, then
//! working, then failed, then finished, then idle (ADR 0138); its last line comes
//! from the Session that set the mark (the design language, §2.3).

use serde::{Deserialize, Serialize};

use crate::timeline::TurnFailure;

/// The mark a row, a card or a tab shows: a shape first, then a colour.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "mark", rename_all = "snake_case")]
pub enum Mark {
    /// No turn runs, and nothing is unread.
    #[default]
    Idle,
    /// A turn runs.
    Working,
    /// An agent waits for the user.
    NeedsYou {
        /// For what.
        why: NeedsYou,
    },
    /// The last turn failed.
    Failed {
        /// Why.
        failure: TurnFailure,
    },
    /// The last turn finished, and the user hasn't read it yet.
    Finished,
}

/// What an agent waits for the user to do. Phases 10 and 11 add plans and
/// pull requests.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NeedsYou {
    /// Open a persisted Concierge fallback notification.
    Notification,
    /// Answer a permission request.
    Approval,
    /// Answer Questions.
    Question,
    /// Type a password: a setup or run script waits at a prompt (phase 9).
    Password,
    /// Review a plan: Approve, Refine or Hand off (phase 11).
    Plan,
}

impl Mark {
    /// How urgent it is, the most urgent highest: needs you 4, working 3,
    /// failed 2, finished 1, idle 0 (ADR 0138).
    #[must_use]
    pub const fn urgency(&self) -> u8 {
        match self {
            Self::Idle => 0,
            Self::Finished => 1,
            Self::Failed { .. } => 2,
            Self::Working => 3,
            Self::NeedsYou { .. } => 4,
        }
    }
}

/// One Session, as the fold takes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SessionActivity<'a> {
    /// Its mark.
    pub mark: Mark,
    /// It has unread entries.
    pub unread: bool,
    /// Its last line.
    pub last_line: &'a str,
}

/// A Workspace's agents, folded.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Activity {
    /// Its most urgent Session's mark; idle with no Sessions.
    pub mark: Mark,
    /// The last line of the Session that set the mark, if it said one.
    pub last_line: Option<String>,
    /// One of its Sessions has unread entries.
    pub unread: bool,
    /// How many of its Sessions run a turn.
    pub running: u32,
    /// How many wait for the user.
    pub waiting: u32,
}

/// `sessions` folded. Of two Sessions equally urgent, the later one sets
/// the mark and the last line, so the daemon passes them oldest change
/// first.
#[must_use]
pub fn fold<'a>(sessions: impl IntoIterator<Item = SessionActivity<'a>>) -> Activity {
    let mut activity = Activity::default();
    let mut setter: Option<SessionActivity<'a>> = None;
    for session in sessions {
        activity.unread |= session.unread;
        match session.mark {
            Mark::Working => activity.running += 1,
            Mark::NeedsYou { .. } => activity.waiting += 1,
            Mark::Idle | Mark::Failed { .. } | Mark::Finished => {}
        }
        if setter.is_none_or(|setter| session.mark.urgency() >= setter.mark.urgency()) {
            setter = Some(session);
        }
    }
    if let Some(setter) = setter {
        activity.mark = setter.mark;
        activity.last_line = (!setter.last_line.is_empty()).then(|| setter.last_line.to_owned());
    }
    activity
}

#[cfg(test)]
mod tests {
    use super::{Activity, Mark, NeedsYou, SessionActivity, fold};
    use crate::timeline::TurnFailure;

    fn session(mark: Mark, last_line: &str) -> SessionActivity<'_> {
        SessionActivity {
            mark,
            unread: false,
            last_line,
        }
    }

    #[test]
    fn no_sessions_fold_to_idle() {
        assert_eq!(fold([]), Activity::default());
    }

    #[test]
    fn the_most_urgent_session_sets_the_mark_and_the_last_line() {
        let failure = TurnFailure::Billing;
        let approval = Mark::NeedsYou {
            why: NeedsYou::Approval,
        };
        let marks = [
            Mark::Idle,
            Mark::Finished,
            Mark::Failed { failure },
            Mark::Working,
            approval,
        ];

        for (urgent, mark) in marks.iter().enumerate() {
            // The urgent one first, so the others come later.
            let rest = marks[..urgent].iter().map(|mark| session(*mark, "other"));
            let folded = fold(std::iter::once(session(*mark, "urgent")).chain(rest));
            assert_eq!(
                (folded.mark, folded.last_line.as_deref()),
                (*mark, Some("urgent"))
            );
        }
        let urgencies: Vec<_> = marks.iter().map(Mark::urgency).collect();
        assert_eq!(urgencies, [0, 1, 2, 3, 4]);
    }

    #[test]
    fn of_two_sessions_equally_urgent_the_later_one_sets_the_mark() {
        let question = Mark::NeedsYou {
            why: NeedsYou::Question,
        };
        let approval = Mark::NeedsYou {
            why: NeedsYou::Approval,
        };

        let folded = fold([session(question, "Which colour?"), session(approval, "")]);

        // The later one said nothing: no last line, not the earlier one's.
        assert_eq!((folded.mark, folded.last_line), (approval, None));
        assert_eq!(folded.waiting, 2);
    }

    #[test]
    fn counts_and_unread_take_every_session() {
        let unread = SessionActivity {
            unread: true,
            ..session(Mark::Finished, "Done.")
        };

        let folded = fold([
            session(Mark::Working, "Reading"),
            unread,
            session(Mark::Working, "Writing"),
            session(Mark::Idle, ""),
        ]);

        assert_eq!(
            folded,
            Activity {
                mark: Mark::Working,
                last_line: Some("Writing".to_owned()),
                unread: true,
                running: 2,
                waiting: 0,
            }
        );
    }
}
