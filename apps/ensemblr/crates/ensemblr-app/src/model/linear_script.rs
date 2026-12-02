//! What Settings → Integrations → Linear knows about Linear's custom
//! script file (phase 26): what the daemon last read, and the request that
//! asks for it or writes it.
use std::path::Path;

use ensemblr_client::integrations::{LinearScriptKind, LinearScriptState};

/// The state of Linear's `~/.linear/coding-tools.json` as the row shows it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct ScriptRow {
    /// What the daemon last answered; `None` before the first answer.
    pub(crate) state: Option<LinearScriptState>,
    /// A read is on its way.
    pub(crate) reading: bool,
    /// A write is on its way.
    pub(crate) writing: bool,
    /// Why the last request failed, in words.
    pub(crate) failure: Option<String>,
    /// One more each time a request starts: an answer for an older one is
    /// dropped.
    pub(crate) request: u64,
}

impl ScriptRow {
    /// Whether a request is on its way.
    pub(crate) const fn busy(&self) -> bool {
        self.reading || self.writing
    }

    /// The other program's command the button must ask about before it
    /// writes, when another command is there.
    pub(crate) fn other_command(&self) -> Option<&Path> {
        match self.state.as_ref().map(|state| &state.kind) {
            Some(LinearScriptKind::Other { path }) => Some(path.as_path()),
            _ => None,
        }
    }

    /// Starts a request and answers its number.
    pub(crate) fn begin(&mut self, writing: bool) -> u64 {
        self.request = self.request.wrapping_add(1);
        self.reading = !writing;
        self.writing = writing;
        self.failure = None;
        self.request
    }

    /// Ends request `request` with no answer to show, unless a later one
    /// started.
    pub(crate) fn cancel(&mut self, request: u64) {
        if self.request == request {
            self.reading = false;
            self.writing = false;
        }
    }

    /// Takes the answer of request `request`, unless a later one started.
    pub(crate) fn finish(&mut self, request: u64, answer: Result<LinearScriptState, String>) {
        if self.request != request {
            return;
        }
        self.reading = false;
        self.writing = false;
        match answer {
            Ok(state) => self.state = Some(state),
            Err(failure) => self.failure = Some(failure),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use ensemblr_client::integrations::{LinearScriptKind, LinearScriptState};

    use super::ScriptRow;

    /// The state of Linear's file at its usual path, holding `kind`.
    ///
    /// `kind` is what the file holds. Returns the state as the daemon reads it.
    fn state(kind: LinearScriptKind) -> LinearScriptState {
        LinearScriptState {
            path: PathBuf::from("/home/me/.linear/coding-tools.json"),
            kind,
        }
    }

    #[test]
    fn only_another_programs_command_asks_before_it_is_replaced() {
        let mut row = ScriptRow::default();
        assert!(row.other_command().is_none());
        row.state = Some(state(LinearScriptKind::Other {
            path: PathBuf::from("/bin/other"),
        }));
        assert_eq!(row.other_command(), Some(Path::new("/bin/other")));
        for kind in [
            LinearScriptKind::Missing,
            LinearScriptKind::Ensemblr,
            LinearScriptKind::Unreadable,
        ] {
            row.state = Some(state(kind));
            assert!(row.other_command().is_none());
        }
    }

    #[test]
    fn a_late_answer_for_an_older_request_is_dropped() {
        let mut row = ScriptRow::default();
        let first = row.begin(false);
        let second = row.begin(true);
        row.finish(first, Ok(state(LinearScriptKind::Missing)));
        assert!(row.state.is_none() && row.writing);
        row.finish(second, Ok(state(LinearScriptKind::Ensemblr)));
        assert_eq!(
            row.state.as_ref().map(|state| &state.kind),
            Some(&LinearScriptKind::Ensemblr)
        );
        assert!(!row.busy());
    }

    #[test]
    fn a_failure_keeps_what_was_known_and_says_why() {
        let mut row = ScriptRow {
            state: Some(state(LinearScriptKind::Missing)),
            ..ScriptRow::default()
        };
        let request = row.begin(true);
        row.finish(request, Err("no".to_owned()));
        assert_eq!(row.failure.as_deref(), Some("no"));
        assert!(row.state.is_some() && !row.busy());
        row.begin(false);
        assert!(row.failure.is_none());
    }
}
