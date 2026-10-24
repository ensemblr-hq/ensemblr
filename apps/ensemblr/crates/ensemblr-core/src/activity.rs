//! What a Workspace's agents are doing, folded from its Sessions for the
//! sidebar, the Board and the tray (ADR 0108: status only). The daemon
//! computes it, so both the app and the CLI show the same thing.
//!
//! A Workspace's mark is its most urgent Session's: needs you, then
//! failed, then working, then finished, then idle; its last line comes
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

/// What an agent waits for the user to do. Phases 10 and 11 add plans,
/// pull requests and password prompts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NeedsYou {
    /// Answer a permission request.
    Approval,
    /// Answer Questions.
    Question,
}

impl Mark {
    /// How urgent it is, the most urgent highest: needs you 4, failed 3,
    /// working 2, finished 1, idle 0.
    #[must_use]
    pub const fn urgency(&self) -> u8 {
        match self {
            Self::Idle => 0,
            Self::Finished => 1,
            Self::Working => 2,
            Self::Failed { .. } => 3,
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
#[expect(clippy::unimplemented, reason = "phase 6 step 0: Builder C implements")]
pub fn fold<'a>(sessions: impl IntoIterator<Item = SessionActivity<'a>>) -> Activity {
    let _ = sessions.into_iter();
    unimplemented!("phase 6, Builder C")
}
