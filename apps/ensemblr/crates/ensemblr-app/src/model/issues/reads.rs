//! Which read of the Issues view's list decides, while the user's reads, the
//! timer's and the daemon's pushes overlap.

/// How the Issues view's list is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ListRead {
    /// The user waits for it. `force` syncs from the trackers past the
    /// daemon's caches.
    Shown { force: bool },
    /// The timer's: no spinner, no failure shown.
    Quiet,
    /// From the daemon's cache, after a push.
    Cached,
}

/// Which read of the list decides. One read runs at a time as far as the view
/// cares: the answer of a replaced one is dropped.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct ListReads {
    /// The number of the latest read.
    last: u64,
    /// The read whose answer counts, with its number.
    running: Option<(u64, ListRead)>,
    /// A `Cached` read was turned away and has to run after this one.
    cached_waits: bool,
    /// The number of the latest read that answered.
    answered: u64,
    /// The number of the read the latest jump waits for.
    reveal: u64,
}

impl ListReads {
    /// Starts `read` and returns its number, or `None` when the running one
    /// wins. A `Cached` read turned away is remembered.
    pub(crate) fn begin(&mut self, read: ListRead) -> Option<u64> {
        let running = self.running.map(|(_, running)| running);
        let wins = match read {
            ListRead::Shown { .. } => true,
            ListRead::Quiet => !self.is_shown(),
            ListRead::Cached => !matches!(running, Some(ListRead::Shown { .. } | ListRead::Quiet)),
        };
        if !wins {
            self.cached_waits |= read == ListRead::Cached;
            return None;
        }
        self.last = self.last.wrapping_add(1);
        self.running = Some((self.last, read));
        Some(self.last)
    }

    /// Ends read `number`; `false` when a later one replaced it and its answer
    /// must be dropped.
    pub(crate) fn end(&mut self, number: u64) -> bool {
        if self.running.is_none_or(|(running, _)| running != number) {
            return false;
        }
        self.running = None;
        self.answered = number;
        true
    }

    /// Takes the `Cached` read that waits, once.
    pub(crate) fn take_waiting(&mut self) -> bool {
        std::mem::take(&mut self.cached_waits)
    }

    /// Whether the user waits for a list: the Refresh button turns.
    pub(crate) const fn is_shown(&self) -> bool {
        matches!(self.running, Some((_, ListRead::Shown { .. })))
    }

    /// Makes the latest jump wait for the running `Shown` read, or for nothing
    /// when none runs.
    pub(crate) fn reveal(&mut self) {
        self.reveal = match self.running {
            Some((number, ListRead::Shown { .. })) => number,
            _ => 0,
        };
    }

    /// Whether the read the latest jump waits for has answered.
    pub(crate) const fn revealed(&self) -> bool {
        self.answered >= self.reveal
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHOWN: ListRead = ListRead::Shown { force: false };

    #[test]
    fn a_push_during_a_quiet_read_runs_once_after_it() {
        let mut reads = ListReads::default();
        let quiet = reads.begin(ListRead::Quiet).unwrap();
        assert_eq!(reads.begin(ListRead::Cached), None);
        assert_eq!(reads.begin(ListRead::Cached), None);
        assert!(reads.end(quiet));
        assert!(reads.take_waiting());
        assert!(!reads.take_waiting());
    }

    #[test]
    fn a_push_during_a_shown_read_runs_after_it() {
        let mut reads = ListReads::default();
        let shown = reads.begin(SHOWN).unwrap();
        assert_eq!(reads.begin(ListRead::Cached), None);
        assert_eq!(reads.begin(ListRead::Quiet), None);
        assert!(reads.is_shown());
        assert!(reads.end(shown));
        assert!(!reads.is_shown());
        assert!(reads.take_waiting());
    }

    #[test]
    fn a_shown_read_drops_the_quiet_answer_that_comes_later() {
        let mut reads = ListReads::default();
        let quiet = reads.begin(ListRead::Quiet).unwrap();
        let shown = reads.begin(SHOWN).unwrap();
        assert!(!reads.end(quiet));
        assert!(reads.is_shown());
        assert!(reads.end(shown));
    }

    #[test]
    fn only_the_newest_shown_read_ends_the_spinner() {
        let mut reads = ListReads::default();
        let first = reads.begin(SHOWN).unwrap();
        let second = reads.begin(ListRead::Shown { force: true }).unwrap();
        assert!(!reads.end(first));
        assert!(reads.is_shown());
        assert!(reads.end(second));
        assert!(!reads.is_shown());
    }

    #[test]
    fn a_jump_waits_for_its_own_list() {
        let mut reads = ListReads::default();
        reads.reveal();
        assert!(
            reads.revealed(),
            "no read runs, so there is nothing to wait for"
        );
        let shown = reads.begin(SHOWN).unwrap();
        reads.reveal();
        assert!(!reads.revealed());
        let later = reads.begin(SHOWN).unwrap();
        assert!(!reads.end(shown));
        assert!(!reads.revealed());
        assert!(reads.end(later));
        assert!(reads.revealed());
    }
}
