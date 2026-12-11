//! What an Install or a Sign-in says (phase 20 §D): its buttons, the line
//! under them, what a run in progress says and how a failure reads.

use ensemblr_core::HarnessId;
use ensemblr_core::setup::{FixKind, Program, RunState, Way};
use ensemblr_lang::Msg;

use crate::strings::sidebar::harness as harness_name;
use crate::strings::{msg, tr, tr_with};

/// The main button of an Install.
pub(crate) const INSTALL: Msg = msg("fixes-install");
/// The main button of a Sign-in.
pub(crate) const SIGN_IN: Msg = msg("fixes-sign-in");
/// The main button of a Sign-in the user already has.
pub(crate) const SIGN_IN_AGAIN: Msg = msg("fixes-sign-in-again");
/// The button of Claude Code's second way to sign in.
pub(crate) const USE_CONSOLE: Msg = msg("fixes-use-console");
/// Ends a run.
pub(crate) const STOP: Msg = msg("fixes-stop");
/// Starts a failed run again.
pub(crate) const TRY_AGAIN: Msg = msg("fixes-try-again");
/// Clears a failed run.
pub(crate) const DISMISS: Msg = msg("fixes-dismiss");
/// Opens the page the code goes to.
pub(crate) const OPEN_PAGE: Msg = msg("fixes-open-page");
/// Under a failure's last lines.
pub(crate) const RUN_YOURSELF: Msg = msg("fixes-run-yourself");
/// Over a code to type on a page.
pub(crate) const CODE_HEAD: Msg = msg("fixes-code-head");
/// The empty output of a run that printed nothing yet.
pub(crate) const NO_OUTPUT: Msg = msg("fixes-no-output");
/// The account a Harness is signed in as, with its name `account`.
pub(crate) fn signed_in_as(account: &str) -> String {
    tr_with("fixes-signed-in-as", &[("account", account.into())])
}

/// The button of a way that isn't the first: only how it differs, never
/// the main button's verb.
pub(crate) fn second_choice(kind: FixKind, way: Way, from: &str) -> String {
    match (kind, way) {
        (FixKind::SignIn, Way::Console) => USE_CONSOLE.get().to_owned(),
        _ => tr_with("fixes-use-from", &[("from", from.into())]),
    }
}

/// The main button.
pub(crate) fn first_choice(kind: FixKind, again: bool) -> &'static str {
    match (kind, again) {
        (FixKind::Install, _) => INSTALL.get(),
        (FixKind::SignIn, true) => SIGN_IN_AGAIN.get(),
        (FixKind::SignIn, false) => SIGN_IN.get(),
    }
}

/// What the run says while it goes on.
pub(crate) fn working(program: Program, kind: FixKind, state: &RunState) -> String {
    match (kind, state) {
        (_, RunState::Failed { message, .. }) => message.clone(),
        (FixKind::Install, _) if program == Program::Git => {
            tr("fixes-working-git-installer").to_owned()
        }
        (FixKind::Install, _) => tr("fixes-working-installing").to_owned(),
        (FixKind::SignIn, RunState::Running) => tr("fixes-working-starting-sign-in").to_owned(),
        (FixKind::SignIn, RunState::WaitingForBrowser) => match program {
            Program::Harness(harness) => tr_with(
                "fixes-working-finish-signing-in-to",
                &[("name", harness_name(harness).into())],
            ),
            Program::Gh | Program::Glab => {
                // shortcut: phase 28 words this
                tr_with(
                    "fixes-working-finish-signing-in-to",
                    &[("name", "GitHub".into())],
                )
            }
            Program::Git => tr("fixes-working-finish-signing-in").to_owned(),
        },
        (FixKind::SignIn, RunState::Code { .. }) => CODE_HEAD.get().to_owned(),
    }
}

/// What a way does and where it comes from, in words (ADR 0199): the one
/// line under a row's buttons, for its main way, and the tooltip of a second
/// way's button. The exact command shows only where the user is to run it.
pub(crate) fn says(program: Program, kind: FixKind, way: Way) -> String {
    match (kind, program, way) {
        (FixKind::Install, Program::Git, _) => tr("fixes-says-install-git").to_owned(),
        (FixKind::Install, Program::Gh | Program::Glab, Way::Homebrew) => {
            // shortcut: phase 28 words this
            tr("fixes-says-install-gh-homebrew").to_owned()
        }
        (FixKind::Install, Program::Gh | Program::Glab, _) => {
            tr("fixes-says-install-gh").to_owned()
        }
        (FixKind::Install, Program::Harness(harness), Way::Homebrew) => tr_with(
            "fixes-says-install-harness-homebrew",
            &[("cask", cask(harness).into())],
        ),
        (FixKind::Install, Program::Harness(HarnessId::Codex), _) => {
            tr("fixes-says-install-codex").to_owned()
        }
        (FixKind::Install, Program::Harness(HarnessId::ClaudeCode), _) => {
            tr("fixes-says-install-claude-code").to_owned()
        }
        (FixKind::Install, Program::Harness(harness), _) => tr_with(
            "fixes-says-install-harness",
            &[("harness", harness_name(harness).into())],
        ),
        (FixKind::SignIn, Program::Gh | Program::Glab, _) => tr("fixes-says-sign-in-gh").to_owned(),
        (FixKind::SignIn, Program::Harness(HarnessId::ClaudeCode), Way::Console) => {
            tr("fixes-says-sign-in-console").to_owned()
        }
        (FixKind::SignIn, Program::Harness(harness), _) => tr_with(
            "fixes-says-sign-in-harness",
            &[("harness", harness_name(harness).into())],
        ),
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
