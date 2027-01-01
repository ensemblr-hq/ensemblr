//! How the timeline's turns ended: failed, or stopped by the user.

use concierge_client::{Author, EntryCause, TurnOutcome};
use concierge_core::{FailureCause, TurnFailure};

use crate::model::rows::is_users;

use super::{FailedTurn, Item, NoticeText, Timeline};

impl Timeline {
    /// Whether the user stopped the turn that begins at `turn`, as far as the
    /// timeline knows.
    pub(crate) fn was_interrupted(&self, turn: usize) -> bool {
        self.interrupted.contains(&turn)
    }

    /// Where the turn of the user's message `n`, counted from 0, begins: at
    /// that message, at the last one when there aren't that many, or at the
    /// first item when the user sent none.
    pub(super) fn turn_of(&self, n: usize) -> usize {
        let asked: Vec<usize> = (0..self.items.len())
            .filter(|&index| self.items.get(index).is_some_and(is_users))
            .collect();
        asked
            .get(n)
            .or_else(|| asked.last())
            .copied()
            .unwrap_or_default()
    }

    /// A turn ended as `outcome` says: the answer Claude was writing is done,
    /// and the turn's end shows when it wasn't the usual one.
    ///
    /// A turn's end comes untimed, so it takes the time of the item before it.
    /// The daemon records a failure just before the end; one it couldn't record
    /// is said here.
    pub(super) fn finish_turn(&mut self, outcome: TurnOutcome) {
        self.partial = None;
        let turn = self.turn_of(self.answered);
        self.answered = (self.answered + 1).min(self.asked);
        let at = self.stamps.last().copied().unwrap_or_default();
        match outcome {
            TurnOutcome::Completed => {}
            TurnOutcome::Interrupted => {
                self.interrupted.insert(turn);
                self.push_notice(NoticeText::Stopped, None, at);
            }
            TurnOutcome::Failed { message } => {
                let recorded = matches!(
                    self.items.last(),
                    Some(Item::Failure(failed)) if failed.message == message
                );
                if !recorded {
                    let cause = EntryCause {
                        cause: FailureCause::said(TurnFailure::Other, &message),
                        here: true,
                    };
                    self.push_failure(&message, cause, at);
                }
            }
        }
    }

    /// Adds the failure of a turn that ended saying `message`, as of `at`,
    /// with its `cause`.
    ///
    /// An older Concierge kept the same words as Claude's answer right before it,
    /// which then goes, so the failure is said once. A model's refusal stays: it
    /// is what Claude answered.
    pub(super) fn push_failure(&mut self, message: &str, cause: EntryCause, at: u64) {
        let is_said = matches!(
            self.items.last(),
            Some(Item::Message { author: Author::Claude, text, .. })
                if text.trim() == message.trim()
        ) && self.owners.last() == Some(&None);
        if is_said && cause.cause.failure != TurnFailure::Refusal {
            self.items.pop();
            self.stamps.pop();
            self.owners.pop();
        }
        let message = message.to_owned();
        self.push(Item::Failure(FailedTurn { message, cause }), at);
    }
}
