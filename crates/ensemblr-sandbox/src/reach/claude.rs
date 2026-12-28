//! Claude Code's state, as a Claude Code Task reaches it: `~/.claude` and,
//! when `CLAUDE_CONFIG_DIR` moved the home, that one too, by the same rules
//! (ADR 0301). The other Harnesses' are in `harnesses`.

use std::iter;
use std::path::Path;

use super::{Builder, Show};
use crate::lists::{
    CLAUDE_CONFIGURATION, CLAUDE_FRESH, CLAUDE_HISTORY, CLAUDE_HOME, CODEX_SESSIONS,
};
use crate::places::{Places, checked_transcript, is_session_id, moved, projects_entry_in};

impl Builder {
    /// Claude Code's own state, for the Task in `places`, is writable, its
    /// configuration read-only.
    /// What other sessions left, or what Claude Code reads back in sessions
    /// outside the sandbox, the sandbox gets fresh. Its login state comes in
    /// with the rest, from where it lies; the daemon never opens it.
    ///
    /// A moved home gets the rules of `~/.claude`, which keeps them: an
    /// unsandboxed `claude` without the variable still loads it. Call it
    /// after the secrets, since Harness homes such as `~/.codex` may be
    /// shared; other startup and secret destinations are ignored. A home that
    /// is a link into what is hidden or into a startup place gets no rules,
    /// also none for a Harness it shares a home with, so it isn't shown.
    pub(super) fn claude_state(&mut self, places: &Places) {
        let default = self.home.join(CLAUDE_HOME);
        self.cover(&self.home.join(".claude.json"), Show::Read);
        let moved = moved(&places.home, places.claude_home.as_deref());
        for home in [Some(default.as_path()), moved].into_iter().flatten() {
            if !self.home_leads_into_hidden(home, CLAUDE_HOME, places) {
                self.claude_rules(home, places);
            }
        }
        let own = self.claude_home(places);
        if !self.home_leads_into_hidden(&own, CLAUDE_HOME, places) {
            self.guard_shared(&own, places);
        }
    }

    /// The rules of one Claude Code home, `claude`.
    fn claude_rules(&mut self, claude: &Path, places: &Places) {
        self.show(claude, Show::Write);
        self.cover_in(claude, CLAUDE_CONFIGURATION, Show::Read);
        self.cover_in(claude, CLAUDE_FRESH, Show::Empty);
        self.cover(&claude.join(CLAUDE_HISTORY), Show::Omit);
        self.transcripts(claude, places);
    }

    /// The `projects` of the Claude Code home at `claude` is fresh, except
    /// for the working directory's own entry, and the Task's session
    /// wherever an earlier working directory left it: the Scratch, the
    /// Project directory, the home directory or a Project the Task moved
    /// out of.
    ///
    /// Every Task that runs in a directory can write its entry, so another
    /// Task may have put a link where this Task's session would be. A link
    /// there is left out, so it can't make whatever it points at writable.
    fn transcripts(&mut self, claude: &Path, places: &Places) {
        self.cover(&claude.join("projects"), Show::Empty);
        let here = projects_entry_in(claude, &places.working_directory);
        if let Ok(real) = checked_transcript(claude, &here)
            && real.is_dir()
        {
            self.shown.set(real, Show::Write);
        }
        let Some(session) = places.session.as_deref().filter(|id| is_session_id(id)) else {
            return;
        };
        let earlier = iter::once(&places.scratch)
            .chain(&places.project)
            .chain(iter::once(&places.home))
            .chain(&places.earlier);
        for directory in earlier {
            let entry = projects_entry_in(claude, directory);
            if entry != here
                && let Ok(entry) = checked_transcript(claude, &entry)
            {
                for path in [entry.join(format!("{session}.jsonl")), entry.join(session)] {
                    if let Ok(real) = checked_transcript(claude, &path)
                        && real.exists()
                    {
                        self.shown.set(real, Show::Write);
                    }
                }
            }
        }
    }

    /// Keeps Claude Code's file tools out of `~/.claude`, a moved home and
    /// `~/.claude.json`. Call it after the workspace is shown, since a Folder
    /// may be a home itself.
    pub(super) fn close_to_file_tools(&mut self, places: &Places) {
        let moved = moved(&places.home, places.claude_home.as_deref()).map(Path::to_owned);
        let state = [self.home.join(CLAUDE_HOME), self.home.join(".claude.json")];
        for path in state.into_iter().chain(moved) {
            if let Some(real) = self.real(&path) {
                self.editable.set(real, false);
            }
        }
    }

    /// Keeps a Claude Code home, `claude`, that the Task's Codex home shares:
    /// its configuration read-only and its records fresh. `sessions` stays as
    /// Codex's, which keeps its rollouts under that name.
    pub(super) fn guard_claude(&mut self, claude: &Path) {
        self.cover_in(claude, CLAUDE_CONFIGURATION, Show::Read);
        let fresh: Vec<&str> = CLAUDE_FRESH
            .iter()
            .copied()
            .filter(|name| *name != CODEX_SESSIONS)
            .chain(["projects"])
            .collect();
        self.cover_in(claude, &fresh, Show::Empty);
    }
}
