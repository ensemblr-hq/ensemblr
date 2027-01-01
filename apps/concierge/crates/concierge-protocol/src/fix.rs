//! Installing a Harness's program and signing in to it, which the daemon runs
//! when the user asks (ADR 0199): what a client asks for, and how an Install
//! stands in the check it reads next.

use concierge_core::Harness;
use serde::{Deserialize, Serialize};

use crate::claude::SignInMethod;
use crate::wire;

/// Which way an Install goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InstallWay {
    /// The vendor's own script, which puts the program in `~/.local/bin`.
    Vendor,
    /// The vendor's Homebrew cask, offered when Homebrew is found.
    Homebrew,
}

/// What a Harness's check says about installing it from here.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fixes {
    /// The ways the daemon can install this program on this Machine, the one
    /// to use first: the vendor's, or Homebrew's for a Codex or Muse Code that
    /// Homebrew installed. Empty when it offers none: on Linux, and for Pi, the user
    /// follows the program's setup guide.
    pub install_ways: Vec<InstallWay>,
    /// The Install the daemon started, while it runs or once it failed. One
    /// that worked shows as the program being found instead.
    pub install: Option<InstallProgress>,
}

/// Where an Install the daemon started stands.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum InstallProgress {
    /// The installer runs.
    Running {
        /// Which way it goes.
        way: InstallWay,
        /// The last lines it printed, oldest first, for "Show details".
        #[serde(default)]
        lines: Vec<String>,
    },
    /// It ended without installing the program.
    Failed {
        /// Which way it went.
        way: InstallWay,
        /// Why, in words a person can act on.
        message: String,
        /// The last lines it printed, oldest first.
        #[serde(default)]
        lines: Vec<String>,
        /// The command to copy into a terminal and run there instead.
        command: String,
    },
}

/// One fix a client asks the daemon to run for a Harness (ADR 0199). Answered
/// with [`Response::Done`](crate::Response::Done) once it has started or
/// stopped; [`Request::CheckSetup`](crate::Request::CheckSetup) says how it
/// goes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HarnessFix {
    /// Claude Code or Codex. Pi has no fix to run.
    #[serde(with = "wire::harness")]
    pub harness: Harness,
    /// What to do.
    pub action: FixAction,
}

/// What a [`HarnessFix`] does.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum FixAction {
    /// Runs the vendor's installer the way `way` says, on macOS.
    Install {
        /// Which way.
        way: InstallWay,
    },
    /// Stops the Install, and forgets how the last one failed.
    StopInstall,
    /// Starts the program's own sign-in, which opens the browser. It
    /// replaces one already waiting. `method` is
    /// [`SignInMethod::Browser`] for Codex.
    SignIn {
        /// What to sign in to.
        method: SignInMethod,
    },
    /// Stops the sign-in, and forgets how the last one failed.
    StopSignIn,
}

#[cfg(test)]
mod tests {
    use concierge_core::Harness;
    use serde_json::json;

    use super::{FixAction, HarnessFix, InstallWay};
    use crate::SignInMethod;

    #[test]
    fn a_fix_reads_as_the_clients_expect() {
        let fix = HarnessFix {
            harness: Harness::Codex,
            action: FixAction::Install {
                way: InstallWay::Homebrew,
            },
        };
        let value = serde_json::to_value(&fix).unwrap();
        assert_eq!(
            value,
            json!({"harness": "codex", "action": {"action": "install", "way": "homebrew"}})
        );
        assert_eq!(serde_json::from_value::<HarnessFix>(value).unwrap(), fix);

        let sign_in = HarnessFix {
            harness: Harness::ClaudeCode,
            action: FixAction::SignIn {
                method: SignInMethod::Console,
            },
        };
        let value = serde_json::to_value(&sign_in).unwrap();
        assert_eq!(
            value,
            json!({
                "harness": "claude-code",
                "action": {"action": "sign_in", "method": "console"},
            })
        );
    }
}
