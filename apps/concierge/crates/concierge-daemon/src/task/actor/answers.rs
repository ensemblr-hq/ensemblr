//! The answers of Claude's that stream to subscribers, and which history
//! entries each became.

use concierge_protocol::{Answer, AnswerId, EntryId};
use uuid::Uuid;

/// The answer being written, and the ones that streamed before it.
///
/// None is forgotten while the actor runs: a client that fell behind may ask
/// about any of them, and each takes about a hundred bytes. A snapshot names two
/// at most.
#[derive(Debug, Default)]
pub(super) struct Answers {
    /// The text of the answer being written; empty while none is.
    partial: String,
    /// Every answer, oldest first. The last is the one being written while
    /// `partial` holds text.
    streamed: Vec<Answer>,
}

impl Answers {
    /// Adds `delta`, which isn't empty, to the answer being written. Returns
    /// that answer's id when `delta` is its first text.
    pub(super) fn write(&mut self, delta: &str) -> Option<AnswerId> {
        let begun = self.partial.is_empty().then(|| self.begin());
        self.partial.push_str(delta);
        begun
    }

    /// Starts another answer. Returns its id.
    fn begin(&mut self) -> AnswerId {
        let id = AnswerId::from_uuid(Uuid::new_v4());
        self.streamed.push(Answer {
            id,
            entries: Vec::new(),
        });
        id
    }

    /// Notes that `entry`, a message of Claude's own, went into history while
    /// an answer was being written: it is part of that one.
    pub(super) fn recorded(&mut self, entry: EntryId) {
        if !self.partial.is_empty()
            && let Some(answer) = self.streamed.last_mut()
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

    /// What a client that was `showing` that answer, if any, is told: what
    /// became of it, unless this actor never streamed it, then the answer being
    /// written, if one is. Returns them, once when they are the same.
    pub(super) fn told(&self, showing: Option<AnswerId>) -> Vec<Answer> {
        let writing = self.streamed.last().filter(|_| !self.partial.is_empty());
        let shown = self.streamed.iter().rev().find(|answer| {
            Some(answer.id) == showing && Some(answer.id) != writing.map(|answer| answer.id)
        });
        shown.into_iter().chain(writing).cloned().collect()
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
        let told = |id, entries| vec![Answer { id, entries }];
        assert_eq!(answers.told(Some(first)), told(first, vec![entry(3)]));
        assert_eq!(answers.told(Some(cut_off)), told(cut_off, Vec::new()));
        assert_eq!(answers.told(None), Vec::new());
    }

    #[test]
    fn an_answer_is_told_however_many_streamed_after_it() {
        let mut answers = Answers::default();
        let first = answers.write("Hel").expect("an answer begins");
        answers.recorded(entry(2));
        for _ in 0..1000 {
            answers.end();
            answers.write("a");
        }

        let ids = |showing| -> Vec<AnswerId> {
            let told = answers.told(showing);
            told.iter().map(|answer| answer.id).collect()
        };
        let writing = ids(None);
        assert_eq!(writing.len(), 1);
        assert_eq!(ids(Some(first)), [first, writing[0]]);
        assert_eq!(ids(Some(writing[0])), writing);
        assert_eq!(answers.told(Some(first))[0].entries, [entry(2)]);
    }
}
