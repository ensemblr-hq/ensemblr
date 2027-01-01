//! Where the turn of the Task's `claude` stands: which messages it has yet to
//! read, whether one runs, and how it is being ended.

use tokio::time::Instant;

use crate::task::failed::Heard;

/// The turn Claude is on, and the messages it hasn't taken yet.
///
/// Claude merges messages written while a turn runs into its next turn and
/// answers them with one result, so results can't be counted against
/// messages. Instead `claude` replays what it takes from stdin, and a
/// replay acknowledges the messages it echoes and every one written
/// before them, but none written after. A local slash
/// command such as `/mcp` is the exception: Claude Code takes it without a
/// replay, and its result, which names the command, acknowledges it.
#[derive(Debug, Default)]
pub(super) struct Turn {
    /// The snapshot prefix to remove from a replay before matching user text.
    pub(super) memory_prefix: Option<String>,
    /// Messages written to `claude` that no replay has acknowledged yet,
    /// oldest first, as `claude` was given them. A `claude` that exits
    /// before it takes any of them hands them to the next one.
    pub(super) unread: Vec<String>,
    /// The messages in `unread` went to a `claude` that exited without
    /// reading them already, so they go to no third: another such exit
    /// fails the turn.
    pub(super) resent: bool,
    /// Claude took a message, by its turn's `Init` or a replay, and the
    /// turn's result hasn't arrived yet.
    pub(super) started: bool,
    /// When a failed Result last settled, while no later message has been written.
    pub(super) failed_result_at: Option<Instant>,
    /// What the Harness said of why it is failing, before its result.
    pub(super) heard: Heard,
    /// A client interrupted it, so its end is an interruption.
    pub(super) interrupting: bool,
    /// When `claude` is stopped if the interrupted turn hasn't ended by
    /// then. Set once `claude` takes the interrupt.
    pub(super) stop_by: Option<Instant>,
    /// Messages sent after an interrupt, held until the interrupted turn
    /// ends, or until the `claude` stopped for not ending it is replaced.
    /// Written now, they would end with that turn or with its `claude`.
    pub(super) held: Vec<String>,
}

impl Turn {
    /// Whether Claude is working on a turn, or has messages to start one.
    pub(super) const fn is_running(&self) -> bool {
        !self.unread.is_empty() || self.started
    }

    /// Claude took every message written to it so far.
    pub(super) fn all_read(&mut self) {
        self.unread.clear();
        self.resent = false;
    }

    /// Claude replayed `replayed`: it took the messages that make it up and
    /// every one written before them. A replay that matches none of them
    /// takes them all, as a replay did before the daemon kept their text.
    pub(super) fn replayed(&mut self, replayed: &str) {
        let replayed = self
            .memory_prefix
            .as_deref()
            .and_then(|prefix| replayed.strip_prefix(prefix))
            .unwrap_or(replayed);
        let taken = taken_by(&self.unread, replayed).unwrap_or(self.unread.len());
        self.unread.drain(..taken);
        if self.unread.is_empty() {
            self.resent = false;
        }
    }
}

/// How many of the oldest `unread` messages a replay of `replayed` takes:
/// up to the oldest one it is, or the run of them it is made of when
/// Claude merged several into one turn. `None` when it matches neither.
pub(super) fn taken_by(unread: &[String], replayed: &str) -> Option<usize> {
    if let Some(index) = unread.iter().position(|text| text == replayed) {
        return Some(index + 1);
    }
    let mut rest = replayed.trim_start();
    for (index, text) in unread.iter().enumerate() {
        rest = rest.strip_prefix(text.as_str())?.trim_start();
        if rest.is_empty() {
            return Some(index + 1);
        }
    }
    None
}
