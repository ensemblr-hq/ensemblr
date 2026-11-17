//! What an Install or a Sign-in says (phase 20 §D): its buttons, the line
//! under them, what a run in progress says and how a failure reads.

use ensemblr_core::setup::{FixKind, Program, RunState, Way};

use crate::strings::sidebar::harness as harness_name;

/// The main button of an Install.
pub(crate) const INSTALL: &str = "Install";
/// The main button of a Sign-in.
pub(crate) const SIGN_IN: &str = "Sign in";
/// The main button of a Sign-in the user already has.
pub(crate) const SIGN_IN_AGAIN: &str = "Sign in again";
/// A second way of signing in to Claude Code.
pub(crate) const SIGN_IN_CONSOLE: &str = "Sign in with an Anthropic Console account";
/// The same, for someone who is signed in already.
pub(crate) const SIGN_IN_AGAIN_CONSOLE: &str = "Sign in again with an Anthropic Console account";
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
/// Copies the command of a failed run.
pub(crate) const COPY_COMMAND: &str = "Copy command";
/// Copies the code `gh` printed.
pub(crate) const COPY_CODE: &str = "Copy code";
/// Opens the page the code goes to.
pub(crate) const OPEN_PAGE: &str = "Open page";
/// Under a failure's last lines.
pub(crate) const RUN_YOURSELF: &str = "Or run this in a terminal:";
/// Over a code to type on a page.
pub(crate) const CODE_HEAD: &str = "Enter this code on the page:";
/// The line under a Fix's button, ahead of the command it runs (ADR 0196).
pub(crate) const RUNS: &str = "Runs";
/// What a sign-in's source reads, ahead of its place.
pub(crate) const FROM: &str = "from";
/// The empty output of a run that printed nothing yet.
pub(crate) const NO_OUTPUT: &str = "Nothing printed yet.";
/// The account a Harness is signed in as, ahead of its name.
pub(crate) const SIGNED_IN_AS: &str = "Signed in as";

/// The button of a way that isn't the first: it says how it differs.
pub(crate) fn second_choice(kind: FixKind, way: Way, from: &str, again: bool) -> String {
    match (kind, way) {
        // The daemon names the package manager it found.
        (FixKind::Install, Way::Homebrew) => format!("Install with {from}"),
        (FixKind::Install, _) => format!("Install from {from}"),
        (FixKind::SignIn, Way::Console) if again => SIGN_IN_AGAIN_CONSOLE.to_owned(),
        (FixKind::SignIn, Way::Console) => SIGN_IN_CONSOLE.to_owned(),
        (FixKind::SignIn, _) if again => SIGN_IN_AGAIN.to_owned(),
        (FixKind::SignIn, _) => SIGN_IN.to_owned(),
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
