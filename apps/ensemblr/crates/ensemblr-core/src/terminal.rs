//! Terminals (phase 9, ADR 0114): what a Workspace's dock runs, what its
//! grid looks like on the wire, what the user types into it, and the pure
//! rules the daemon applies to both.
//!
//! The daemon owns every PTY and its `alacritty_terminal` grid
//! (`ensemblr-terminal`); this module holds no alacritty type. It has:
//!
//! - the terminal's id, kind and state, and the Terminal agents' flags;
//! - the frame the daemon sends a client that shows a terminal: changed
//!   rows as styled runs, the cursor, the selection and the modes
//!   ([`Frame`]), with colours left semantic for the app's theme;
//! - what a client sends: keys, text, pastes, the mouse, scrolling and
//!   selection ([`Input`], [`ScrollOp`], [`SelectOp`]), and how keys,
//!   pastes and the mouse become bytes for the PTY ([`encode`]);
//! - the detectors that run on every terminal, seen or not: a password
//!   prompt on a script's cursor line ([`prompt`]), the address a run
//!   script listens on ([`listening`]) and the links in a row ([`links`]);
//! - the [`Redactor`], which takes secret values out of the output before
//!   the grid sees them;
//! - `config.json`'s terminal settings ([`TerminalConfig`]).

mod config;
pub mod encode;
mod frame;
mod input;
pub mod links;
pub mod listening;
pub mod prompt;
mod redact;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::settings::RunScript;

pub use config::{
    DEFAULT_FONT, DEFAULT_FONT_SIZE, DEFAULT_SCROLLBACK_MB, FONT_SIZES, SCROLLBACK_MB,
    TerminalConfig, TerminalFont,
};
pub use frame::{
    CellPx, CursorShape, CursorView, Frame, GridSize, LinkSpan, Modes, MouseFormat, MouseReport,
    Palette, Row, Run, ScrollView, SelectionView, Style, TermColor, Underline,
};
pub use input::{
    Input, Key, MAX_PASTE, Mods, MouseButton, MouseInput, MouseKind, ScrollOp, Secret, SelectKind,
    SelectOp, Side,
};
pub use redact::Redactor;

ensemblr_base::id! {
    /// Identifies a terminal while the daemon runs it, and a Shell's or a
    /// Terminal agent's across restarts: its scrollback is saved as
    /// `.context/terminals/<id>.log`, a name built from nothing else.
    TerminalId
}

impl Serialize for TerminalId {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for TerminalId {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        String::deserialize(deserializer)?
            .parse()
            .map_err(serde::de::Error::custom)
    }
}

/// What a terminal runs: one of the dock's tabs.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum TerminalKind {
    /// `[scripts] setup`. Read only; one per Workspace.
    Setup,
    /// One named run script. Read only; one per Workspace.
    Run {
        /// Its name, the `[scripts.run.<name>]` key.
        script: String,
    },
    /// The user's login shell in the worktree; it comes back after a
    /// daemon restart.
    Shell {
        /// Its place among the Workspace's shells, from 1: `Terminal`,
        /// `Terminal 2`, and so on.
        ordinal: u16,
    },
    /// A Terminal agent: a Harness's own TUI, in the dock. It comes back
    /// after a daemon restart, resuming its latest conversation.
    Agent {
        /// Which.
        harness: TuiHarness,
    },
}

impl TerminalKind {
    /// Whether it runs a repository's script: read only, with the password
    /// prompt detector on.
    #[must_use]
    pub const fn is_script(&self) -> bool {
        matches!(self, Self::Setup | Self::Run { .. })
    }

    /// Whether the user types into it.
    #[must_use]
    pub const fn takes_input(&self) -> bool {
        !self.is_script()
    }

    /// Whether its scrollback is saved when the daemon stops, and it comes
    /// back after: Shells and Terminal agents. Script runs never come back.
    #[must_use]
    pub const fn is_kept(&self) -> bool {
        matches!(self, Self::Shell { .. } | Self::Agent { .. })
    }
}

/// A Terminal agent's program (the glossary's Terminal agent; Ensemblr
/// 0.2's harnesses document).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TuiHarness {
    /// Claude Code's TUI.
    Claude,
    /// Codex's TUI.
    Codex,
    /// Mistral's Vibe.
    Vibe,
}

impl TuiHarness {
    /// Every one, in the launcher's order.
    pub const ALL: [Self; 3] = [Self::Claude, Self::Codex, Self::Vibe];

    /// The program, looked up on the Workspace's `PATH`.
    #[must_use]
    pub const fn program(self) -> &'static str {
        match self {
            Self::Claude => "claude",
            Self::Codex => "codex",
            Self::Vibe => "vibe",
        }
    }

    /// The arguments of a new run: each skips its own approvals, as the
    /// Workspace's agents run unsandboxed (ADR 0109).
    #[must_use]
    pub const fn launch_args(self) -> &'static [&'static str] {
        match self {
            Self::Claude => &["--dangerously-skip-permissions"],
            Self::Codex => &["--dangerously-bypass-approvals-and-sandbox"],
            Self::Vibe => &["--agent", "auto-approve", "--trust"],
        }
    }

    /// The arguments that resume the latest conversation in the worktree,
    /// after a daemon restart, approvals still skipped.
    #[must_use]
    pub const fn resume_args(self) -> &'static [&'static str] {
        match self {
            Self::Claude => &["--dangerously-skip-permissions", "--continue"],
            Self::Codex => &[
                "--dangerously-bypass-approvals-and-sandbox",
                "resume",
                "--last",
            ],
            Self::Vibe => &["--agent", "auto-approve", "--trust", "--continue"],
        }
    }
}

/// Where a terminal's process stands.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum TerminalState {
    /// It runs.
    #[default]
    Running,
    /// It ended.
    Exited {
        /// Its exit status, if it exited.
        code: Option<i32>,
        /// The signal that ended it, if one did.
        signal: Option<i32>,
    },
    /// It never started.
    Failed {
        /// Why.
        failure: SpawnFailure,
    },
}

/// Why a terminal's process didn't start.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpawnFailure {
    /// No shell to run it in.
    ShellMissing,
    /// The system wouldn't open a PTY.
    PtyUnavailable,
    /// The program couldn't be started.
    ExecFailed,
}

/// A run script's name as the dock shows it: `dev-server` is `Dev server`.
#[must_use]
pub fn script_label(name: &str) -> String {
    let words: Vec<&str> = name
        .split(|character: char| character == '-' || character == '_' || character.is_whitespace())
        .filter(|word| !word.is_empty())
        .collect();
    let joined = words.join(" ");
    let mut characters = joined.chars();
    characters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(characters).collect()
    })
}

/// Whether `script` is offered on this Machine: its `available_in` is
/// unset or lists `local`. One that isn't stays listed, unavailable.
#[must_use]
pub fn offered_locally(script: &RunScript) -> bool {
    script
        .available_in
        .as_ref()
        .is_none_or(|places| places.iter().any(|place| place == "local"))
}

#[cfg(test)]
mod tests {
    use super::{TerminalId, TerminalKind, TuiHarness, offered_locally, script_label};
    use crate::settings::{RunIcon, RunScript};

    #[test]
    fn a_scripts_name_reads_as_a_label() {
        for (name, label) in [
            ("dev-server", "Dev server"),
            ("dev", "Dev"),
            ("storybook_web", "Storybook web"),
            ("API--docs", "API docs"),
            ("été", "Été"),
            ("", ""),
            ("--", ""),
        ] {
            assert_eq!(script_label(name), label, "{name:?}");
        }
    }

    #[test]
    fn a_script_is_offered_here_unless_its_places_leave_local_out() {
        let script = |available_in: Option<&[&str]>| RunScript {
            name: "dev".into(),
            command: "npm run dev".into(),
            icon: RunIcon::default(),
            default: false,
            available_in: available_in
                .map(|places| places.iter().map(|place| (*place).to_owned()).collect()),
        };

        assert!(offered_locally(&script(None)));
        assert!(offered_locally(&script(Some(&["cloud", "local"]))));
        assert!(!offered_locally(&script(Some(&["cloud"]))));
        assert!(!offered_locally(&script(Some(&[]))));
    }

    #[test]
    fn a_terminal_id_is_written_as_its_string_and_spells_only_a_file_name() {
        let id: TerminalId = "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d6e".parse().unwrap();
        let written = serde_json::to_string(&id).unwrap();

        assert_eq!(written, "\"0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d6e\"");
        assert!(
            id.to_string()
                .bytes()
                .all(|byte| byte.is_ascii_hexdigit() || byte == b'-')
        );
        assert!(serde_json::from_str::<TerminalId>("\"../../etc\"").is_err());
    }

    #[test]
    fn only_shells_and_terminal_agents_take_input_and_come_back() {
        let run = TerminalKind::Run {
            script: "dev".into(),
        };
        let shell = TerminalKind::Shell { ordinal: 1 };
        let agent = TerminalKind::Agent {
            harness: TuiHarness::Codex,
        };

        assert!(TerminalKind::Setup.is_script() && run.is_script());
        assert!(!run.takes_input() && !run.is_kept());
        assert!(shell.takes_input() && shell.is_kept());
        assert!(agent.takes_input() && agent.is_kept());
    }
}
