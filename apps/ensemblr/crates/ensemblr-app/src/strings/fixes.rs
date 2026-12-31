//! What an Install or a Sign-in says (phase 20 §D): its buttons, the line
//! under them, what a run in progress says and how a failure reads.

use ensemblr_core::HarnessId;
use ensemblr_core::forge::Forge;
use ensemblr_core::setup::{FixKind, Program, RunState, Way};
use ensemblr_lang::Msg;

use crate::strings::forge::forge_arg;
use crate::strings::sidebar::harness as harness_name;
use crate::strings::{msg, tr, tr_with};

/// The main button of an Install.
pub(crate) const INSTALL: Msg = msg("fixes-install");
/// The main button of an Install whose program is there but too old.
pub(crate) const UPDATE: Msg = msg("fixes-update");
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

/// The main button; `again` when the program is there already, too old for an
/// Install or signed in for a Sign-in.
pub(crate) fn first_choice(kind: FixKind, again: bool) -> &'static str {
    match (kind, again) {
        (FixKind::Install, true) => UPDATE.get(),
        (FixKind::Install, false) => INSTALL.get(),
        (FixKind::SignIn, true) => SIGN_IN_AGAIN.get(),
        (FixKind::SignIn, false) => SIGN_IN.get(),
    }
}

/// What the run of `kind` for `program` in `state` says while it goes on;
/// `update` when its Install brings a program that is too old up to date.
pub(crate) fn working(program: Program, kind: FixKind, state: &RunState, update: bool) -> String {
    match (kind, state) {
        (_, RunState::Failed { message, why, .. }) => {
            ensemblr_ui::claude_sign_in::said(message, why.as_ref())
        }
        (FixKind::Install, _) if program == Program::Git => {
            tr("fixes-working-git-installer").to_owned()
        }
        (FixKind::Install, _) if update => tr("fixes-working-updating").to_owned(),
        (FixKind::Install, _) => tr("fixes-working-installing").to_owned(),
        (FixKind::SignIn, RunState::Running) => tr("fixes-working-starting-sign-in").to_owned(),
        (FixKind::SignIn, RunState::WaitingForBrowser) => match program {
            Program::Harness(harness) => tr_with(
                "fixes-working-finish-signing-in-to",
                &[("name", harness_name(harness).into())],
            ),
            Program::Gh => tr_with(
                "fixes-working-finish-signing-in-to",
                &[("name", "GitHub".into())],
            ),
            Program::Glab => tr_with(
                "fixes-working-finish-signing-in-to",
                &[("name", "GitLab".into())],
            ),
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
        (FixKind::Install, Program::Gh | Program::Glab, Way::Homebrew) => tr_with(
            "fixes-says-install-forge-homebrew",
            &[forge_arg(cli_forge(program))],
        ),
        (FixKind::Install, Program::Gh | Program::Glab, _) => {
            tr_with("fixes-says-install-forge", &[forge_arg(cli_forge(program))])
        }
        (FixKind::Install, Program::Harness(harness), Way::Homebrew) => tr_with(
            "fixes-says-install-harness-homebrew",
            &[("cask", cask(harness).into())],
        ),
        (FixKind::Install, Program::Harness(HarnessId::Codex), _) => {
            tr("fixes-says-install-codex").to_owned()
        }
        (FixKind::Install, Program::Harness(HarnessId::Muse), _) => {
            tr("fixes-says-install-muse").to_owned()
        }
        (FixKind::Install, Program::Harness(HarnessId::ClaudeCode), _) => {
            tr("fixes-says-install-claude-code").to_owned()
        }
        (FixKind::Install, Program::Harness(harness), _) => tr_with(
            "fixes-says-install-harness",
            &[("harness", harness_name(harness).into())],
        ),
        (FixKind::SignIn, Program::Glab, Way::Terminal) => SAYS_SIGN_IN_TERMINAL.get().to_owned(),
        (FixKind::SignIn, Program::Gh | Program::Glab, _) => {
            tr_with("fixes-says-sign-in-forge", &[forge_arg(cli_forge(program))])
        }
        (FixKind::SignIn, Program::Harness(HarnessId::ClaudeCode), Way::Console) => {
            tr("fixes-says-sign-in-console").to_owned()
        }
        (FixKind::SignIn, Program::Harness(HarnessId::Muse), _) => {
            tr("fixes-says-sign-in-muse").to_owned()
        }
        (FixKind::SignIn, Program::Harness(harness), _) => tr_with(
            "fixes-says-sign-in-harness",
            &[("harness", harness_name(harness).into())],
        ),
        (FixKind::SignIn, Program::Git, _) => String::new(),
    }
}

/// The tooltip of Run in a terminal on a GitLab host's sign-in.
pub(crate) const SAYS_SIGN_IN_TERMINAL: Msg = msg("fixes-says-sign-in-terminal");
/// Under a GitLab sign-in command while no Workspace is open to run it in.
pub(crate) const TERMINAL_NEEDS_WORKSPACE: Msg = msg("fixes-terminal-needs-workspace");

/// The line over one GitLab host's sign-in command.
///
/// # Arguments
///
/// * `host`: the host glab signs in to, such as `gitlab.com`.
pub(crate) fn sign_in_host(host: &str) -> String {
    tr_with("fixes-sign-in-host", &[("host", host.into())])
}

/// The forge whose CLI `program` is: `None` for any other program.
pub(crate) const fn cli_forge(program: Program) -> Option<Forge> {
    match program {
        Program::Gh => Some(Forge::Github),
        Program::Glab => Some(Forge::Gitlab),
        Program::Git | Program::Harness(_) => None,
    }
}

/// The name of a Harness's Homebrew cask.
const fn cask(harness: HarnessId) -> &'static str {
    match harness {
        HarnessId::ClaudeCode => "claude-code",
        HarnessId::Codex => "codex",
        HarnessId::Pi => "pi",
        HarnessId::Muse => "muse-code",
        HarnessId::Fake => "fake",
    }
}
