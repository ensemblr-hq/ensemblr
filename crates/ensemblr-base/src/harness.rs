//! The agent program a Task's turns run on (ADR 0087, ADR 0089).

use std::fmt;

/// The agent program a Task's turns run on: Claude Code, Codex, Pi or Muse Code.
///
/// It is chosen when the Task is created and stays for the Task's whole
/// life, since one harness can't resume another's session. Each Machine
/// runs a turn on its own install and login of it (ADR 0066), so a Machine
/// without it can read the Task but not send in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Harness {
    /// Claude Code, the `claude` CLI (ADR 0001).
    #[default]
    ClaudeCode,
    /// Codex, through the `codex` CLI's app-server (ADR 0087).
    Codex,
    /// Pi, through `pi --mode rpc`, which brings every other model provider
    /// (ADR 0089).
    Pi,
    /// Muse Code, through `muse serve`.
    Muse,
}

impl Harness {
    /// Every harness, Claude Code first.
    pub const ALL: [Self; 4] = [Self::ClaudeCode, Self::Codex, Self::Pi, Self::Muse];

    /// The word the log and the wire use: `claude-code`, `codex`, `pi` or `muse`.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::ClaudeCode => "claude-code",
            Self::Codex => "codex",
            Self::Pi => "pi",
            Self::Muse => "muse",
        }
    }

    /// The harness `word` names, or `None` for a word that names none.
    #[must_use]
    pub fn from_word(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|harness| harness.word() == word)
    }

    /// The program the user installs: `claude`, `codex`, `pi` or `muse`.
    #[must_use]
    pub const fn program(self) -> &'static str {
        match self {
            Self::ClaudeCode => "claude",
            Self::Codex => "codex",
            Self::Pi => "pi",
            Self::Muse => "muse",
        }
    }

    /// Who the user talks to in a Task on this harness, as the UIs and the
    /// history name it: `Claude`, `Codex`, `Pi` or `Muse`.
    #[must_use]
    pub const fn agent(self) -> &'static str {
        match self {
            Self::ClaudeCode => "Claude",
            Self::Codex => "Codex",
            Self::Pi => "Pi",
            Self::Muse => "Muse",
        }
    }

    /// Whether the harness can stop one Subagent while the turn goes on.
    /// Codex's app-server can't: only stopping the turn stops them.
    #[must_use]
    pub const fn stops_one_subagent(self) -> bool {
        matches!(self, Self::ClaudeCode | Self::Muse)
    }

    /// Whether the harness runs Subagents at all. Pi has none, so a Pi
    /// Task shows nothing of them (ADR 0089).
    #[must_use]
    pub const fn has_subagents(self) -> bool {
        !matches!(self, Self::Pi)
    }
}

impl fmt::Display for Harness {
    /// Writes this Harness’s display name to `f`, returning the formatter result.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::ClaudeCode => "Claude Code",
            Self::Codex => "Codex",
            Self::Pi => "Pi",
            Self::Muse => "Muse Code",
        })
    }
}

/// The file Claude Code reads a directory's standing instructions from.
/// Codex reads it too where a directory has no `AGENTS.md` (ADR 0090).
pub const INSTRUCTIONS_FILE_NAME: &str = "CLAUDE.md";

#[cfg(test)]
mod tests {
    use super::Harness;

    #[test]
    fn every_harness_reads_back_from_its_word() {
        for harness in Harness::ALL {
            assert_eq!(Harness::from_word(harness.word()), Some(harness));
        }
        assert_eq!(Harness::from_word("Codex"), None);
        assert_eq!(Harness::from_word("vibe"), None);
    }

    #[test]
    fn harnesses_are_shown_by_the_names_people_know() {
        let shown: Vec<String> = Harness::ALL.iter().map(ToString::to_string).collect();

        assert_eq!(shown, ["Claude Code", "Codex", "Pi", "Muse Code"]);
    }

    #[test]
    fn the_agent_is_named_after_its_harness() {
        assert_eq!(Harness::ClaudeCode.agent(), "Claude");
        assert_eq!(Harness::Codex.agent(), "Codex");
        assert_eq!(Harness::Pi.agent(), "Pi");
        assert_eq!(Harness::Muse.agent(), "Muse");
        assert_eq!(Harness::Muse.program(), "muse");
    }

    #[test]
    fn claude_code_and_muse_stop_one_subagent() {
        assert!(Harness::ClaudeCode.stops_one_subagent());
        assert!(Harness::Muse.stops_one_subagent());
        assert!(!Harness::Codex.stops_one_subagent());
        assert!(!Harness::Pi.stops_one_subagent());
    }

    #[test]
    fn only_pi_runs_no_subagents() {
        assert!(Harness::ClaudeCode.has_subagents());
        assert!(Harness::Codex.has_subagents());
        assert!(!Harness::Pi.has_subagents());
    }
}
