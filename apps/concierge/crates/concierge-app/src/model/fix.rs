//! What a Harness offers the user to fix: its Install, its Sign-in, and how
//! one the daemon started stands (ADR 0199). The Setup screen's cards and
//! Settings' Diagnostics both show it, so it is one model.

use concierge_client::claude::sign_in_command;
use concierge_client::{
    Fixes, InstallProgress, InstallWay, SignInCode, SignInMethod, SignInProgress,
};
use concierge_core::Harness;
use ensemblr_ui::claude_sign_in;

/// Pi's documentation, which the Setup screen points to: Concierge installs
/// and signs in to nothing for Pi.
pub(crate) const PI_DOCS: &str = "https://docs.pi.dev/latest/quickstart";

/// How many of a failed run's last lines the screen shows without "Show
/// details".
pub(crate) const FAILURE_LINES: usize = 5;

/// How far a Harness has got, from what its check says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Stage {
    /// Not on this Machine.
    Missing,
    /// Installed, and too old to run a Task.
    TooOld,
    /// Installed, not signed in.
    LoggedOut,
    /// Signed in, or it didn't say: nothing to fix.
    Other,
}

/// Why a run ended without doing what it was asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Failure {
    /// What went wrong, as the daemon said it.
    pub(crate) message: String,
    /// The last lines the program printed, oldest first.
    pub(crate) lines: Vec<String>,
    /// The command to copy into a terminal and run there instead.
    pub(crate) command: String,
}

/// What a Harness offers now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Fix {
    /// It isn't installed, or it is too old. `ways` are the installers the
    /// daemon can run, the one to use first; none means the user follows the
    /// setup guide.
    Install {
        harness: Harness,
        ways: Vec<InstallWay>,
        /// Whether it is installed, and the installer updates it.
        update: bool,
        /// Why the last Install didn't work.
        failure: Option<Failure>,
    },
    /// The installer runs.
    Installing {
        harness: Harness,
        way: InstallWay,
        /// Whether it updates a program that is too old.
        update: bool,
        /// What it printed so far, for "Show details".
        lines: Vec<String>,
    },
    /// It is installed and not signed in.
    SignIn {
        harness: Harness,
        /// Whether the Anthropic Console is a second choice: Claude Code's.
        console: bool,
        /// Why the last sign-in didn't work.
        failure: Option<Failure>,
    },
    /// The sign-in waits for the user in the browser.
    SigningIn {
        harness: Harness,
        method: SignInMethod,
        /// What it printed so far, for "Show details".
        lines: Vec<String>,
        /// The code to type on the sign-in's page, once it has one.
        code: Option<SignInCode>,
    },
}

impl Fix {
    /// The Harness it is for.
    pub(crate) const fn harness(&self) -> Harness {
        match self {
            Self::Install { harness, .. }
            | Self::Installing { harness, .. }
            | Self::SignIn { harness, .. }
            | Self::SigningIn { harness, .. } => *harness,
        }
    }
}

/// What `harness` offers at `stage`, given what the daemon said of its
/// Install and its sign-in. `None` when it needs nothing. A sign-in the daemon
/// speaks of shows at any stage: one that replaces a login that ran out starts
/// while the Harness still says it is signed in.
pub(crate) fn fix(
    harness: Harness,
    stage: Stage,
    fixes: &Fixes,
    sign_in: Option<&SignInProgress>,
) -> Option<Fix> {
    match stage {
        Stage::Missing | Stage::TooOld => Some(match &fixes.install {
            Some(InstallProgress::Running { way, lines }) => Fix::Installing {
                harness,
                way: *way,
                update: stage == Stage::TooOld,
                lines: lines.clone(),
            },
            failed => Fix::Install {
                harness,
                ways: fixes.install_ways.clone(),
                update: stage == Stage::TooOld,
                failure: failed.as_ref().and_then(install_failure),
            },
        }),
        Stage::LoggedOut => Some(sign_in_fix(harness, sign_in)),
        Stage::Other => sign_in.map(|sign_in| sign_in_fix(harness, Some(sign_in))),
    }
}

/// The Sign-in of `harness`, whose last one stands as `sign_in` says.
fn sign_in_fix(harness: Harness, sign_in: Option<&SignInProgress>) -> Fix {
    match sign_in {
        Some(SignInProgress::Waiting {
            method,
            lines,
            code,
        }) => Fix::SigningIn {
            harness,
            method: *method,
            lines: lines.clone(),
            code: code.clone(),
        },
        failed => Fix::SignIn {
            harness,
            console: harness == Harness::ClaudeCode,
            failure: failed.and_then(sign_in_failure),
        },
    }
}

/// The way the main Sign in of `harness` signs in.
pub(crate) const fn sign_in_method(harness: Harness) -> SignInMethod {
    match harness {
        Harness::ClaudeCode => SignInMethod::Subscription,
        Harness::Muse => SignInMethod::DeviceCode,
        Harness::Codex | Harness::Pi => SignInMethod::Browser,
    }
}

fn install_failure(progress: &InstallProgress) -> Option<Failure> {
    match progress {
        InstallProgress::Failed {
            message,
            lines,
            command,
            ..
        } => Some(Failure {
            message: message.clone(),
            lines: lines.clone(),
            command: command.clone(),
        }),
        InstallProgress::Running { .. } => None,
    }
}

/// What a failed sign-in, if `progress` is one, says and offers to copy.
fn sign_in_failure(progress: &SignInProgress) -> Option<Failure> {
    match progress {
        SignInProgress::Failed {
            method,
            message,
            why,
            lines,
        } => Some(Failure {
            message: claude_sign_in::said(message, why.as_ref()),
            lines: lines.clone(),
            command: sign_in_command(*method).to_owned(),
        }),
        SignInProgress::Waiting { .. } => None,
    }
}

/// The page that lists every way to install `harness`: where Linux sends
/// the user, and where a Mac without an installer to run does.
pub(crate) const fn setup_guide(harness: Harness) -> &'static str {
    match harness {
        Harness::ClaudeCode => "https://code.claude.com/docs/en/setup",
        Harness::Codex => "https://developers.openai.com/codex/cli",
        Harness::Pi => PI_DOCS,
        Harness::Muse => "https://dev.meta.ai/docs/muse-code",
    }
}

#[cfg(test)]
mod tests {
    use concierge_client::{
        Fixes, InstallProgress, InstallWay, SignInCode, SignInMethod, SignInProgress,
    };
    use concierge_core::Harness;

    use super::{Fix, Stage, fix};

    #[test]
    fn a_missing_program_offers_the_installs_the_daemon_listed() {
        let fixes = Fixes {
            install_ways: vec![InstallWay::Vendor, InstallWay::Homebrew],
            install: None,
        };

        let offered = fix(Harness::Codex, Stage::Missing, &fixes, None);

        assert_eq!(
            offered,
            Some(Fix::Install {
                harness: Harness::Codex,
                ways: vec![InstallWay::Vendor, InstallWay::Homebrew],
                update: false,
                failure: None,
            })
        );
    }

    #[test]
    fn a_running_install_carries_its_lines_and_a_failed_one_its_command() {
        let running = Fixes {
            install_ways: vec![InstallWay::Vendor],
            install: Some(InstallProgress::Running {
                way: InstallWay::Vendor,
                lines: vec!["Downloading".to_owned()],
            }),
        };
        let failed = Fixes {
            install_ways: vec![InstallWay::Vendor],
            install: Some(InstallProgress::Failed {
                way: InstallWay::Vendor,
                message: "The installer failed (exit code 22).".to_owned(),
                lines: vec!["curl: (22) 404".to_owned()],
                command: "curl -fsSL https://claude.ai/install.sh | bash".to_owned(),
            }),
        };

        let first = fix(Harness::ClaudeCode, Stage::Missing, &running, None).unwrap();
        let second = fix(Harness::ClaudeCode, Stage::Missing, &failed, None).unwrap();

        assert_eq!(
            first,
            Fix::Installing {
                harness: Harness::ClaudeCode,
                way: InstallWay::Vendor,
                update: false,
                lines: vec!["Downloading".to_owned()],
            }
        );
        let Fix::Install {
            failure: Some(failure),
            ..
        } = second
        else {
            panic!("a failed install offers Install again, with why");
        };
        assert_eq!(failure.lines, ["curl: (22) 404"]);
        assert_eq!(
            failure.command,
            "curl -fsSL https://claude.ai/install.sh | bash"
        );
    }

    #[test]
    fn a_failed_sign_in_names_the_command_for_its_method() {
        let failed = SignInProgress::Failed {
            method: SignInMethod::Browser,
            message: "codex login failed (exit code 1).".to_owned(),
            why: None,
            lines: Vec::new(),
        };

        let offered = fix(
            Harness::Codex,
            Stage::LoggedOut,
            &Fixes::default(),
            Some(&failed),
        );

        let Some(Fix::SignIn {
            failure: Some(failure),
            ..
        }) = offered
        else {
            panic!("a failed sign-in offers Sign in again, with why");
        };
        assert_eq!(failure.command, "codex login");
    }

    #[test]
    fn a_sign_in_with_a_code_carries_it_and_its_page() {
        let code = SignInCode {
            code: "WXYZ-1234".to_owned(),
            url: "https://auth.meta.com/device".to_owned(),
        };
        let waiting = SignInProgress::Waiting {
            method: SignInMethod::DeviceCode,
            lines: Vec::new(),
            code: Some(code.clone()),
        };

        let offered = fix(
            Harness::Muse,
            Stage::LoggedOut,
            &Fixes::default(),
            Some(&waiting),
        );

        assert!(matches!(
            offered,
            Some(Fix::SigningIn { code: Some(shown), .. }) if shown == code
        ));
    }

    #[test]
    fn a_signed_in_or_unknown_harness_offers_nothing() {
        assert_eq!(
            fix(Harness::Codex, Stage::Other, &Fixes::default(), None),
            None
        );
    }

    #[test]
    fn a_sign_in_that_renews_a_login_shows_though_the_harness_says_it_is_signed_in() {
        let waiting = SignInProgress::Waiting {
            method: SignInMethod::Browser,
            lines: Vec::new(),
            code: None,
        };
        let shown = fix(
            Harness::Codex,
            Stage::Other,
            &Fixes::default(),
            Some(&waiting),
        );

        assert!(matches!(shown, Some(Fix::SigningIn { .. })), "{shown:?}");
        assert_eq!(
            fix(Harness::Codex, Stage::Other, &Fixes::default(), None),
            None
        );
    }
}
