//! How the timeline's turns ended, for the ones that didn't end the usual
//! way.

use concierge_client::Author;

use super::{Item, Timeline, TurnEnd};

impl Timeline {
    /// How the turn that begins at `turn` ended, when it didn't end the
    /// usual way, as far as the timeline knows.
    pub(crate) fn turn_end(&self, turn: usize) -> Option<&TurnEnd> {
        self.ends.get(&turn)
    }

    /// Where the turn of the user's message `n`, counted from 0, begins: at
    /// that message, at the last one when there aren't that many, or at the
    /// first item when the user sent none.
    pub(super) fn turn_of(&self, n: usize) -> usize {
        let asked: Vec<usize> = (0..self.items.len())
            .filter(|&index| {
                matches!(
                    self.items.get(index),
                    Some(Item::Message {
                        author: Author::User,
                        ..
                    })
                )
            })
            .collect();
        asked
            .get(n)
            .or_else(|| asked.last())
            .copied()
            .unwrap_or_default()
    }
}
