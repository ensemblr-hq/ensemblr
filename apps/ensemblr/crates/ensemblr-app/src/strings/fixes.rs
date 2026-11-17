//! What an Install or a Sign-in says (phase 20 §D): its buttons, the line
//! under them, what a run in progress says and how a failure reads.

use ensemblr_core::HarnessId;
use ensemblr_core::setup::{FixKind, Program, RunState, Way};

use crate::strings::sidebar::harness as harness_name;

/// The main button of an Install.
pub(crate) const INSTALL: &str = "Install";
/// The main button of a Sign-in.
pub(crate) const SIGN_IN: &str = "Sign in";
/// The main button of a Sign-in the user already has.
pub(crate) const SIGN_IN_AGAIN: &str = "Sign in again";
/// The button of Claude Code's second way to sign in.
pub(crate) const USE_CONSOLE: &str = "Use a Console account";
/// Ends a run.
pub(crate) const STOP: &str = "Stop";
/// Shows the output of a run.
pub(crate) const SHOW_DETAILS: &str = "Show details";
/// Hides it again.
pub(crate) const HIDE_DETAILS: &str = "Hide details";
/// Starts a failed run again.
pub(crate) const TRY_AGAIN: &str = "Try again";
/// Clears a failed run.
pub(crate) const DISMISS: &str = "Dismiss";
/// Opens the page the code goes to.
pub(crate) const OPEN_PAGE: &str = "Open page";
/// Under a failure's last lines.
pub(crate) const RUN_YOURSELF: &str = "Or run it in a terminal:";
/// Over a code to type on a page.
pub(crate) const CODE_HEAD: &str = "Enter this code on the page:";
/// The empty output of a run that printed nothing yet.
pub(crate) const NO_OUTPUT: &str = "Nothing printed yet.";
/// The account a Harness is signed in as, ahead of its name.
pub(crate) const SIGNED_IN_AS: &str = "Signed in as";

/// The button of a way that isn't the first: only how it differs, never
/// the main button's verb.
pub(crate) fn second_choice(kind: FixKind, way: Way, from: &str) -> String {
    match (kind, way) {
        (FixKind::SignIn, Way::Console) => USE_CONSOLE.to_owned(),
        // The daemon names the package manager or the place.
        _ => format!("Use {from}"),
    }
}

/// The main button.
pub(crate) const fn first_choice(kind: FixKind, again: bool) -> &'static str {
    match (kind, again) {
        (FixKind::Install, _) => INSTALL,
        (FixKind::SignIn, true) => SIGN_IN_AGAIN,
        (FixKind::SignIn, false) => SIGN_IN,
    }
}

/// What the run says while it goes on.
pub(crate) fn working(program: Program, kind: FixKind, state: &RunState) -> String {
    match (kind, state) {
        (_, RunState::Failed { message, .. }) => message.clone(),
        (FixKind::Install, _) if program == Program::Git => {
            "Waiting for the macOS installer. Finish it in the window that opened.".to_owned()
        }
        (FixKind::Install, _) => "Installing…".to_owned(),
        (FixKind::SignIn, RunState::Running) => "Starting the sign-in…".to_owned(),
        (FixKind::SignIn, RunState::WaitingForBrowser) => {
            format!("Finish signing in{} in your browser.", of(program))
        }
        (FixKind::SignIn, RunState::Code { .. }) => CODE_HEAD.to_owned(),
    }
}

/// " to Claude Code", for a line that says whose sign-in it is.
fn of(program: Program) -> String {
    match program {
        Program::Harness(harness) => format!(" to {}", harness_name(harness)),
        Program::Gh => " to GitHub".to_owned(),
        Program::Git => String::new(),
    }
}

/// What a way does and where it comes from, in words (ADR 0196): the one
/// line under a row's buttons, for its main way, and the tooltip of a second
/// way's button. The exact command shows only where the user is to run it.
pub(crate) fn says(program: Program, kind: FixKind, way: Way) -> String {
    match (kind, program, way) {
        (FixKind::Install, Program::Git, _) => {
            "Opens Apple's installer for the Command Line Tools".to_owned()
        }
        (FixKind::Install, Program::Gh, Way::Homebrew) => "Runs Homebrew's gh formula".to_owned(),
        (FixKind::Install, Program::Gh, _) => {
            "Downloads gh from GitHub's releases and checks its signature".to_owned()
        }
        (FixKind::Install, Program::Harness(harness), Way::Homebrew) => {
            format!("Runs Homebrew's {} cask", cask(harness))
        }
        (FixKind::Install, Program::Harness(HarnessId::Codex), _) => {
            "Runs OpenAI's installer from chatgpt.com".to_owned()
        }
        (FixKind::Install, Program::Harness(HarnessId::ClaudeCode), _) => {
            "Runs Anthropic's installer from claude.ai".to_owned()
        }
        (FixKind::Install, Program::Harness(harness), _) => {
            format!("Runs {}'s installer", harness_name(harness))
        }
        (FixKind::SignIn, Program::Gh, _) => {
            "Opens the GitHub CLI's sign-in in your browser".to_owned()
        }
        (FixKind::SignIn, Program::Harness(HarnessId::ClaudeCode), Way::Console) => {
            "Uses an Anthropic Console account, not a subscription".to_owned()
        }
        (FixKind::SignIn, Program::Harness(harness), _) => {
            format!("Opens {}'s sign-in in your browser", harness_name(harness))
        }
        (FixKind::SignIn, Program::Git, _) => String::new(),
    }
}

/// The name of a Harness's Homebrew cask.
const fn cask(harness: HarnessId) -> &'static str {
    match harness {
        HarnessId::ClaudeCode => "claude-code",
        HarnessId::Codex => "codex",
        HarnessId::Pi => "pi",
        HarnessId::Fake => "fake",
    }
}
