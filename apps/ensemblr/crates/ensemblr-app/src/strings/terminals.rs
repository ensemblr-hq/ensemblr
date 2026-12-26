//! Every word the dock and the terminals show (phase 9): the commands'
//! labels, each terminal failure code's sentence, the tabs, states and
//! actions (ADR 0115).

use ensemblr_client::{TerminalFailure, TerminalInfo};
use ensemblr_core::terminal::{MAX_PASTE, SpawnFailure, TerminalState, script_label};
use ensemblr_lang::Msg;

use crate::command::terminals::{TerminalCommand, TerminalReason};
use crate::model::dock::Label;
use crate::strings::shell::DOCK_TABS;
use crate::strings::{msg, tr, tr_with};

/// What each terminal command is called in every menu.
pub(crate) fn label(command: TerminalCommand) -> &'static str {
    match command {
        TerminalCommand::NewTerminal => tr("terminals-label-new-terminal"),
        TerminalCommand::CloseTerminal => tr("terminals-label-close-terminal"),
        TerminalCommand::NextTerminal => tr("terminals-label-next-terminal"),
        TerminalCommand::PreviousTerminal => tr("terminals-label-previous-terminal"),
        TerminalCommand::RunOrStopDefaultScript => tr("terminals-label-run-or-stop-default-script"),
        TerminalCommand::RestartRunScript => tr("terminals-label-restart-run-script"),
        TerminalCommand::StopRunScript => tr("terminals-label-stop-run-script"),
        TerminalCommand::RunSetupScript => tr("terminals-label-run-setup-script"),
        TerminalCommand::AttachSelectionToChat => tr("terminals-label-attach-selection-to-chat"),
        TerminalCommand::TerminalCopy => tr("terminals-label-terminal-copy"),
        TerminalCommand::TerminalPaste => tr("terminals-label-terminal-paste"),
    }
}

/// Why a terminal command can't run now.
pub(crate) fn reason(reason: TerminalReason) -> &'static str {
    match reason {
        TerminalReason::NoDock => tr("terminals-reason-no-dock"),
        TerminalReason::NoTerminal => tr("terminals-reason-no-terminal"),
        TerminalReason::NoRunScripts => tr("terminals-reason-no-run-scripts"),
        TerminalReason::NothingRuns => tr("terminals-reason-nothing-runs"),
        TerminalReason::NoSetupScript => tr("terminals-reason-no-setup-script"),
        TerminalReason::SetupRuns => tr("terminals-reason-setup-runs"),
    }
}

/// What a terminal's selection is called in the composer's tray.
pub(crate) const SELECTION: Msg = msg("terminals-selection");
pub(crate) const NOTHING_SELECTED: Msg = msg("terminals-nothing-selected");

/// The Run menu's submenu, one item a run script.
pub(crate) const RUN_MENU: Msg = msg("terminals-run-menu");

/// What a terminal request's failure says, in a toast: one arm per code.
pub(crate) fn failure(failure: &TerminalFailure) -> String {
    match failure {
        TerminalFailure::UnknownTerminal { .. } => {
            tr("terminals-failure-unknown-terminal").to_owned()
        }
        TerminalFailure::Conflict { .. } => tr("terminals-failure-conflict").to_owned(),
        TerminalFailure::NoSetupScript => tr("terminals-failure-no-setup-script").to_owned(),
        TerminalFailure::NoRunScripts => tr("terminals-failure-no-run-scripts").to_owned(),
        TerminalFailure::UnknownRunScript { name } => tr_with(
            "terminals-failure-unknown-run-script",
            &[("script", script_label(name).into())],
        ),
        TerminalFailure::NotAvailableLocally { name } => tr_with(
            "terminals-failure-not-available-locally",
            &[("script", script_label(name).into())],
        ),
        TerminalFailure::ReadOnly => tr("terminals-failure-read-only").to_owned(),
        TerminalFailure::Exited => tr("terminals-failure-exited").to_owned(),
        TerminalFailure::Busy => tr("terminals-failure-busy").to_owned(),
        TerminalFailure::PasteTooLarge { limit } => too_large(usize::try_from(*limit).ok()),
        TerminalFailure::SpawnFailed { failure } => spawn(*failure).to_owned(),
    }
}

/// A paste over the limit, `limit` bytes, which went nowhere.
pub(crate) fn too_large(limit: Option<usize>) -> String {
    let megabytes = limit.unwrap_or(MAX_PASTE) / (1024 * 1024);
    tr_with("terminals-too-large", &[("megabytes", megabytes.into())])
}

/// Why a terminal's process didn't start.
fn spawn(failure: SpawnFailure) -> &'static str {
    match failure {
        SpawnFailure::ShellMissing => tr("terminals-spawn-shell-missing"),
        SpawnFailure::PtyUnavailable => tr("terminals-spawn-pty-unavailable"),
        SpawnFailure::ExecFailed => tr("terminals-spawn-exec-failed"),
    }
}

/// A dock tab's name, with the Child worktree its Shell runs in after it.
pub(crate) fn tab_in(label: &Label, worktree: Option<&str>) -> String {
    match worktree {
        Some(name) => tr_with(
            "terminals-tab-in",
            &[("tab", tab(label).into()), ("worktree", name.into())],
        ),
        None => tab(label),
    }
}

/// A dock tab's name.
pub(crate) fn tab(label: &Label) -> String {
    let [setup, run, terminal] = DOCK_TABS;
    match label {
        Label::Setup => String::from(setup),
        Label::Run => String::from(run),
        Label::Shell(1) => String::from(terminal),
        Label::Shell(number) => tr_with(
            "terminals-shell-tab",
            &[("terminal", terminal.into()), ("number", (*number).into())],
        ),
        Label::Command(command) => command.clone(),
    }
}

/// How a terminal stands, in a script pane's header and a tab's tooltip.
pub(crate) fn state(info: &TerminalInfo) -> String {
    if info.prompt.is_some() {
        return String::from(WAITING_FOR_PASSWORD);
    }
    match info.state {
        TerminalState::Running => tr("terminals-state-running").to_owned(),
        TerminalState::Exited {
            code: Some(0),
            signal: None,
        } => tr("terminals-state-finished").to_owned(),
        TerminalState::Exited {
            signal: Some(signal),
            ..
        } => tr_with("terminals-state-signal", &[("signal", signal.into())]),
        TerminalState::Exited {
            code: Some(code), ..
        } => tr_with("terminals-state-code", &[("code", code.into())]),
        TerminalState::Exited { .. } => tr("terminals-state-ended").to_owned(),
        TerminalState::Failed { failure } => spawn(failure).to_owned(),
    }
}

/// A script waits at a password prompt.
pub(crate) const WAITING_FOR_PASSWORD: Msg = msg("terminals-waiting-for-password");

/// The setup script hasn't run.
pub(crate) const SETUP_NOT_RUN: Msg = msg("terminals-setup-not-run");

/// What the Setup pane says before its script has run here.
pub(crate) const SETUP_NOT_RUN_BODY: Msg = msg("terminals-setup-not-run-body");

/// No setup script is set: this, then [`SETTINGS_FILE`] in the code face.
pub(crate) const NO_SETUP_SCRIPT: Msg = msg("terminals-no-setup-script");

/// No run scripts are set: this, then [`SETTINGS_FILE`] in the code face.
pub(crate) const NO_RUN_SCRIPTS: Msg = msg("terminals-no-run-scripts");

/// Where a Repository's scripts are set.
pub(crate) const SETTINGS_FILE: Msg = msg("terminals-settings-file");

/// The Setup pane's header names its script.
pub(crate) const SETUP_NAME: Msg = msg("terminals-setup-name");

/// The action an empty Setup or Run pane offers (phase 15's Settings).
pub(crate) const SET_UP_SCRIPTS: Msg = msg("terminals-set-up-scripts");

/// Runs the setup script.
pub(crate) const RUN_SETUP: Msg = msg("terminals-run-setup");

/// Stops a script.
pub(crate) const STOP: Msg = msg("terminals-stop");

/// Stops a script and runs it again; starts a fresh Shell in place of one
/// that ended.
pub(crate) const RESTART: Msg = msg("terminals-restart");

/// Closes an ended Shell's tab.
pub(crate) const CLOSE: Msg = msg("terminals-close");

/// What the Run pane says while its script isn't running.
pub(crate) fn not_running(script: &str) -> String {
    tr_with(
        "terminals-not-running",
        &[("script", script_label(script).into())],
    )
}

/// A run script this Machine isn't offered.
pub(crate) const NOT_AVAILABLE_HERE: Msg = msg("terminals-not-available-here");

/// Why a run script's item in the run menu can't be picked: this machine
/// isn't offered it, or another script runs. The running one has none: its
/// dot says so.
pub(crate) fn run_unavailable(
    script: &str,
    offered: bool,
    running: Option<&str>,
) -> Option<String> {
    match running {
        _ if !offered => Some(tr("terminals-run-unavailable-here").to_owned()),
        Some(running) if running == script => None,
        Some(running) => Some(tr_with(
            "terminals-run-stop-first",
            &[("script", script_label(running).into())],
        )),
        None => None,
    }
}

/// Opens the address a run script listens on.
pub(crate) fn open_port(port: u16) -> String {
    tr_with("terminals-open-port", &[("port", port.into())])
}

/// Above a Shell that came back after a daemon restart: the history above
/// the line is from before the restart.
pub(crate) const RESTORED: Msg = msg("terminals-restored");

/// What the masked field holds before the user types.
pub(crate) const PASSWORD: Msg = msg("terminals-password");

/// Sends the password.
pub(crate) const SEND: Msg = msg("terminals-send");

/// The prompt was gone when the answer arrived: nothing was sent.
pub(crate) const PROMPT_CLOSED: Msg = msg("terminals-prompt-closed");

/// The daemon couldn't be asked: the password didn't arrive.
pub(crate) const PROMPT_UNSENT: Msg = msg("terminals-prompt-unsent");

/// The bar's run button while a script runs.
pub(crate) fn stop_script(script: &str) -> String {
    tr_with(
        "terminals-stop-script",
        &[("script", script_label(script).into())],
    )
}

/// The bar's run button's tooltip: what a click runs. `name` is the
/// script's label already.
pub(crate) fn run_script(name: &str) -> String {
    tr_with("terminals-run-script", &[("script", name.into())])
}

/// The bar's menu of run scripts.
pub(crate) const RUN_SCRIPTS: Msg = msg("terminals-run-scripts");

/// The run scripts menu's last item: the Repository's Scripts pane.
pub(crate) const CONFIGURE: Msg = msg("terminals-configure");

/// The dock's toggle, by whether it's open.
pub(crate) fn toggle(open: bool) -> &'static str {
    if open {
        tr("terminals-toggle-hide")
    } else {
        tr("terminals-toggle-show")
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_client::TerminalFailure;
    use ensemblr_core::terminal::{SpawnFailure, TerminalId};

    use super::{failure, run_unavailable, tab};
    use crate::model::dock::Label;

    #[test]
    fn every_failure_has_a_sentence_of_its_own() {
        let id: TerminalId = "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d6e".parse().unwrap();
        let all = [
            TerminalFailure::UnknownTerminal { terminal: id },
            TerminalFailure::Conflict { holder: id },
            TerminalFailure::NoSetupScript,
            TerminalFailure::NoRunScripts,
            TerminalFailure::UnknownRunScript { name: "dev".into() },
            TerminalFailure::NotAvailableLocally { name: "e2e".into() },
            TerminalFailure::ReadOnly,
            TerminalFailure::Exited,
            TerminalFailure::Busy,
            TerminalFailure::PasteTooLarge {
                limit: 4 * 1024 * 1024,
            },
            TerminalFailure::SpawnFailed {
                failure: SpawnFailure::ShellMissing,
            },
            TerminalFailure::SpawnFailed {
                failure: SpawnFailure::PtyUnavailable,
            },
            TerminalFailure::SpawnFailed {
                failure: SpawnFailure::ExecFailed,
            },
        ];
        let said: std::collections::BTreeSet<String> = all.iter().map(failure).collect();
        assert_eq!(said.len(), all.len());
        assert!(said.iter().all(|sentence| sentence.ends_with('.')));
        assert!(failure(&all[9]).contains("4 MB"));
    }

    #[test]
    fn shells_count_from_the_second() {
        assert_eq!(tab(&Label::Shell(1)), "Terminal");
        assert_eq!(tab(&Label::Shell(3)), "Terminal 3");
    }

    #[test]
    fn a_script_this_machine_isnt_offered_says_so_in_the_run_menu() {
        assert_eq!(run_unavailable("dev-server", true, None), None);
        assert_eq!(
            run_unavailable("e2e", false, None).as_deref(),
            Some("Not on this machine")
        );
    }

    #[test]
    fn while_a_run_script_runs_the_menu_says_why_the_others_wait() {
        assert_eq!(run_unavailable("serve", true, Some("serve")), None);
        assert_eq!(
            run_unavailable("e2e", true, Some("serve")).as_deref(),
            Some("Stop Serve first")
        );
    }
}

#[cfg(test)]
mod worktree_tab_tests {
    use super::*;

    #[test]
    fn a_child_worktrees_shell_names_the_child_after_its_label() {
        assert_eq!(tab_in(&Label::Shell(2), Some("auth")), "Terminal 2 · auth");
        assert_eq!(tab_in(&Label::Shell(2), None), "Terminal 2");
    }
}
