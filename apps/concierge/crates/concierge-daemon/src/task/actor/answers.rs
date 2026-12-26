//! The answers of Claude's that stream to subscribers, and which history
//! entries each became.

use std::collections::VecDeque;

use concierge_protocol::{Answer, AnswerId, EntryId};
use uuid::Uuid;

/// How many answers are remembered, the one being written included: enough for
/// a client that reconnects to find the one it was in the middle of, few enough
/// that every snapshot stays small.
const REMEMBERED: usize = 64;

/// The answer being written, and the ones that streamed before it.
#[derive(Debug, Default)]
pub(super) struct Answers {
    /// The text of the answer being written; empty while none is.
    partial: String,
    /// The latest answers, oldest first. The last is the one being written
    /// while `partial` holds text.
    streamed: VecDeque<Answer>,
}

impl Answers {
    /// Adds `delta`, which isn't empty, to the answer being written. Returns
    /// that answer's id when `delta` is its first text.
    pub(super) fn write(&mut self, delta: &str) -> Option<AnswerId> {
        let begun = self.partial.is_empty().then(|| self.begin());
        self.partial.push_str(delta);
        begun
    }

    /// Starts another answer, forgetting the oldest past [`REMEMBERED`].
    /// Returns its id.
    fn begin(&mut self) -> AnswerId {
        let id = AnswerId::from_uuid(Uuid::new_v4());
        self.streamed.push_back(Answer {
            id,
            entries: Vec::new(),
        });
        if self.streamed.len() > REMEMBERED {
            self.streamed.pop_front();
        }
        id
    }

    /// Notes that `entry`, a message of Claude's own, went into history while
    /// an answer was being written: it is part of that one.
    pub(super) fn recorded(&mut self, entry: EntryId) {
        if !self.partial.is_empty()
            && let Some(answer) = self.streamed.back_mut()
        {
            answer.entries.push(entry);
        }
    }

    /// Ends the answer being written, if one is: its message is complete, or
    /// it was cut off and gets no entry.
    pub(super) fn end(&mut self) {
        self.partial.clear();
    }

    /// The text of the answer being written, as far as it got. Returns `None`
    /// while none is.
    pub(super) fn partial(&self) -> Option<String> {
        (!self.partial.is_empty()).then(|| self.partial.clone())
    }

    /// Returns the answers remembered, oldest first.
    pub(super) fn streamed(&self) -> Vec<Answer> {
        self.streamed.iter().cloned().collect()
    }
}

#[cfg(test)]
mod tests {
    use concierge_core::MachineId;

    use super::*;

    /// Returns the entry numbered `sequence` of one Machine.
    fn entry(sequence: u64) -> EntryId {
        EntryId {
            machine: MachineId::from_uuid(Uuid::from_u128(1)),
            sequence,
        }
    }

    #[test]
    fn an_answer_keeps_its_id_until_it_ends_and_names_its_entries() {
        let mut answers = Answers::default();
        let first = answers.write("Hel").expect("the first text begins it");
        assert_eq!(answers.write("lo"), None);
        assert_eq!(answers.partial().as_deref(), Some("Hello"));
        answers.recorded(entry(3));
        answers.end();
        answers.recorded(entry(4));
        assert_eq!(answers.partial(), None);

        let cut_off = answers.write("Yes").expect("another answer");
        answers.end();
        let named = [(first, vec![entry(3)]), (cut_off, Vec::new())];
        assert_eq!(
            answers.streamed(),
            named.map(|(id, entries)| Answer { id, entries })
        );
    }

    #[test]
    fn the_oldest_answers_are_forgotten() {
        let mut answers = Answers::default();
        let first = answers.write("a").expect("an answer begins");
        for _ in 0..REMEMBERED {
            answers.end();
            answers.write("a");
        }

        let streamed = answers.streamed();
        assert_eq!(streamed.len(), REMEMBERED);
        assert!(streamed.iter().all(|answer| answer.id != first));
    }
}
