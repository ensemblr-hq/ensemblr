//! An Install or a Sign-in the daemon runs (ADR 0199): what the row for it
//! shows, and what the setup report says of one in flight.
//!
//! Pure data. The daemon starts the program and fills [`FixRun`] in as it
//! goes; the app draws it.

use ensemblr_base::ClaudeSignInFailure;
use serde::{Deserialize, Serialize};

use crate::session::HarnessId;

/// A program a Setup check is about, and so what an Install or a Sign-in is
/// for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(tag = "program", content = "harness", rename_all = "snake_case")]
pub enum Program {
    /// `git`.
    Git,
    /// `gh`.
    Gh,
    /// `glab`.
    Glab,
    /// A Harness's program.
    Harness(HarnessId),
}

/// Which of the two Fixes the daemon runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FixKind {
    /// The program's own installer.
    Install,
    /// The program's own sign-in.
    SignIn,
}

/// Which way of doing an Install or a Sign-in the user picked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Way {
    /// The vendor's own: its script, or its default account.
    Vendor,
    /// Through Homebrew, when it is found (Install).
    Homebrew,
    /// An Anthropic Console account instead of a subscription (Claude
    /// Code's Sign-in).
    Console,
    /// A Dock terminal with the command typed in, which the user runs
    /// themselves (`glab`'s Sign-in, one per host; ADR 0242).
    Terminal,
}

/// One way of doing a Fix: what runs and where it comes from, as the line
/// under the button names them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Step {
    /// Which way this is.
    pub way: Way,
    /// What runs, as a command line, such as `brew install --cask
    /// claude-code`.
    pub runs: String,
    /// Where it comes from, such as "Anthropic's install script" or
    /// "Homebrew".
    pub from: String,
}

/// The Sign-in ways the daemon runs for a Harness, in one place so the
/// daemon's offer and the app's "Sign in again" name the same commands.
/// Empty for a Harness with no Sign-in of its own (Pi, the fake one).
#[must_use]
pub fn harness_sign_in_ways(harness: HarnessId) -> Vec<Step> {
    let step = |way, runs: &str, from: &str| Step {
        way,
        runs: runs.to_owned(),
        from: from.to_owned(),
    };
    match harness {
        HarnessId::ClaudeCode => vec![
            step(
                Way::Vendor,
                "claude auth login --claudeai",
                "Claude Code, with your Claude subscription",
            ),
            step(
                Way::Console,
                "claude auth login --console",
                "Claude Code, with an Anthropic Console account",
            ),
        ],
        HarnessId::Codex => vec![step(
            Way::Vendor,
            "codex login",
            "Codex, with your ChatGPT account",
        )],
        HarnessId::Muse => vec![step(
            Way::Vendor,
            "muse login",
            "Muse Code, with your Meta account",
        )],
        HarnessId::Pi | HarnessId::Fake => Vec::new(),
    }
}

/// How far a [`FixRun`] has got.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum RunState {
    /// Running, with nothing for the user to do.
    Running,
    /// A Sign-in that waits for the user to finish in the browser.
    WaitingForBrowser,
    /// A Sign-in that shows a one-time code to type at an address (`gh`).
    /// It stays until the program is signed in.
    Code {
        /// The one-time code, such as `ABCD-1234`.
        code: String,
        /// The address to open and type it at.
        url: String,
    },
    /// It ended without doing its job, or ran out of time.
    Failed {
        /// Why, in English a person can act on.
        message: String,
        /// The same as data, for the app to word: only a sign-in to Claude
        /// Code has it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        why: Option<ClaudeSignInFailure>,
        /// The last lines it printed, oldest first.
        lines: Vec<String>,
    },
}

/// An Install or a Sign-in in flight, or one that failed and has not been
/// cleared. One runs at a time for a [`Program`]; a run that succeeds leaves
/// the report, and its check runs again.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FixRun {
    /// What it is for.
    pub program: Program,
    /// Install or Sign-in.
    pub kind: FixKind,
    /// Which way it takes.
    pub way: Way,
    /// How far it has got.
    pub state: RunState,
    /// The last lines it printed, for "Show details": the program's own
    /// words, plain text, at most a couple of hundred.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub details: Vec<String>,
}

impl FixRun {
    /// Whether the program is still running, so a second one for the same
    /// [`Program`] and [`FixKind`] must wait.
    #[must_use]
    pub const fn is_active(&self) -> bool {
        !matches!(self.state, RunState::Failed { .. })
    }
}

#[cfg(test)]
mod tests {
    use super::{FixKind, FixRun, Program, RunState, Way};
    use crate::session::HarnessId;

    #[test]
    fn a_failed_run_is_not_active() {
        let mut run = FixRun {
            program: Program::Gh,
            kind: FixKind::SignIn,
            way: Way::Vendor,
            state: RunState::Code {
                code: "ABCD-1234".to_owned(),
                url: "https://github.com/login/device".to_owned(),
            },
            details: Vec::new(),
        };
        assert!(run.is_active());

        run.state = RunState::Failed {
            message: "Sign-in didn't finish.".to_owned(),
            why: None,
            lines: vec!["error".to_owned()],
        };
        assert!(!run.is_active());
    }

    #[test]
    fn a_run_goes_on_the_wire_as_plain_tags() {
        let run = FixRun {
            program: Program::Harness(HarnessId::Codex),
            kind: FixKind::Install,
            way: Way::Homebrew,
            state: RunState::WaitingForBrowser,
            details: Vec::new(),
        };

        let json = serde_json::to_value(&run).unwrap();

        assert_eq!(
            json,
            serde_json::json!({
                "program": {"program": "harness", "harness": "codex"},
                "kind": "install",
                "way": "homebrew",
                "state": {"state": "waiting_for_browser"},
            })
        );
        assert_eq!(serde_json::from_value::<FixRun>(json).unwrap(), run);
    }
}
