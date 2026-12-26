//! What of Claude's answer is on screen, matched against the entries and the
//! snapshots that repeat it.

use concierge_client::{Answer, AnswerId, Author, Entry, EntryId, EntryKind};

/// What of Claude's current answer is printed already, so none of it is
/// printed twice, a resubscription's snapshot included.
#[derive(Debug, Default)]
pub(super) struct Streamed {
    /// Which answer it is, once the daemon said.
    answer: Option<AnswerId>,
    /// The text printed from its deltas that no entry has covered yet.
    text: String,
    /// The entries it became, while a history is read again and the daemon
    /// knows the answer.
    entries: Option<Vec<EntryId>>,
}

impl Streamed {
    /// Starts `answer`: whatever was printed of another one is complete or was
    /// cut off, so it is forgotten.
    pub(super) fn begin(&mut self, answer: AnswerId) {
        *self = Self {
            answer: Some(answer),
            ..Self::default()
        };
    }

    /// Records `delta` as printed.
    pub(super) fn push(&mut self, delta: &str) {
        self.text.push_str(delta);
    }

    /// Prepares for a history read again after a reconnect, given `answers`,
    /// what the daemon says of the one on screen and the one being written: only the entries of the answer on screen are
    /// matched against it, whatever else was written meanwhile.
    pub(super) fn resume(&mut self, answers: &[Answer]) {
        self.entries = answers
            .iter()
            .find(|answer| Some(answer.id) == self.answer)
            .map(|answer| answer.entries.clone());
    }

    /// Takes `partial`, the answer being written as far as a snapshot has it,
    /// if one is, with `answers`, those the daemon names, that one last.
    /// Returns whether it goes on with what is on screen, and the part of it
    /// still to print, which it counts as printed.
    ///
    /// What was printed of any other answer has its entry or will get none, so
    /// it is forgotten.
    pub(super) fn catch_up<'a>(
        &mut self,
        partial: Option<&'a str>,
        answers: &[Answer],
    ) -> (bool, &'a str) {
        let printed = std::mem::take(self);
        let Some(partial) = partial else {
            return (false, "");
        };
        self.answer = answers.last().map(|answer| answer.id);
        partial.clone_into(&mut self.text);
        let rest = (self.answer.is_some() && self.answer == printed.answer)
            .then(|| partial.strip_prefix(printed.text.as_str()))
            .flatten();
        (rest.is_some(), rest.unwrap_or(partial))
    }

    /// Takes `text`, the finished entry `id`. Returns what [`Self::finish`]
    /// does, or `None` for an entry that a history read again shows is of
    /// another answer, which leaves what was printed of this one alone.
    pub(super) fn finish_entry<'a>(&mut self, id: EntryId, text: &'a str) -> Option<&'a str> {
        let elsewhere = self
            .entries
            .as_ref()
            .is_some_and(|entries| !entries.contains(&id));
        if elsewhere { None } else { self.finish(text) }
    }

    /// Takes `text`, a finished entry of the message, and forgets what was
    /// printed of it. Returns `None` when none of it was, or else the part
    /// still to print.
    ///
    /// One message can have several entries, so what was printed past `text`
    /// is kept for the next one. A block of only whitespace streams but gets
    /// no entry, so what was printed may have some before `text`, whose own
    /// indentation stays part of it.
    pub(super) fn finish<'a>(&mut self, text: &'a str) -> Option<&'a str> {
        let printed = std::mem::take(&mut self.text);
        readings(&printed).find_map(|on_screen| self.match_entry(on_screen, text))
    }

    /// Matches `printed`, what is on screen, against the entry `text`, keeping
    /// what was printed past it. Returns the part of `text` still to print, or
    /// `None` when the two don't match.
    fn match_entry<'a>(&mut self, printed: &str, text: &'a str) -> Option<&'a str> {
        if let Some(later) = printed.strip_prefix(text) {
            later.clone_into(&mut self.text);
            return Some("");
        }
        if let Some(rest) = text.strip_prefix(printed) {
            return Some(rest);
        }
        let (kept, omitted) = cut_entry(text)?;
        match printed.strip_prefix(kept)?.get(omitted..) {
            Some(later) => {
                later.clone_into(&mut self.text);
                Some("")
            }
            None => text.get(kept.len()..),
        }
    }

    /// Takes `entry` of a history read again before it is printed. Returns
    /// whether that made it forget what is on screen.
    ///
    /// It matters only for an answer the daemon doesn't know, because it started
    /// again since. That one may have been interrupted, which leaves no mark in
    /// the history, so its text could pass for the start of the next answer: a
    /// prompt of the user's forgets it. A prompt sent while the answer was
    /// written reads the same way, and that answer is then printed whole: a
    /// repeated start beats a lost answer.
    pub(super) fn replay(&mut self, entry: &Entry) -> bool {
        let prompt = matches!(
            entry.kind,
            EntryKind::Message {
                author: Author::User,
                ..
            }
        );
        let forgets =
            self.entries.is_none() && prompt && entry.subagent.is_none() && !self.text.is_empty();
        if forgets {
            self.clear();
        }
        forgets
    }

    /// Forgets what was printed of an answer that will get no entry.
    pub(super) fn clear(&mut self) {
        self.text.clear();
    }
}

/// What `printed` may hold of the entry to come: all of it, then each shorter
/// rest that leaves out more of its leading whitespace, which can belong to a
/// block that got no entry. Returns them longest first, none of them empty.
fn readings(printed: &str) -> impl Iterator<Item = &str> {
    let blank = printed.len() - printed.trim_start().len();
    printed
        .char_indices()
        .take_while(move |(start, _)| *start <= blank)
        .filter_map(|(start, _)| printed.get(start..))
}

/// Splits `text`, an entry the daemon cut at its field limit, into what it
/// kept and how many bytes it left out. Returns `None` for a whole entry.
///
/// The note it reads is the one `capped` writes in `concierge-daemon`.
fn cut_entry(text: &str) -> Option<(&str, usize)> {
    let (kept, note) = text.rsplit_once("\n[… ")?;
    let omitted = note.strip_suffix(" more bytes]")?.parse().ok()?;
    Some((kept, omitted))
}
