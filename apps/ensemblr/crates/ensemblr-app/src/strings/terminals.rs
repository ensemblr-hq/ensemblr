//! Every word the dock and the terminals show (phase 9): the commands'
//! labels, each terminal failure code's sentence, the tabs, states and
//! actions (ADR 0115).

use ensemblr_client::{TerminalFailure, TerminalInfo};
use ensemblr_core::terminal::{MAX_PASTE, SpawnFailure, TerminalState, script_label};

use crate::command::terminals::{TerminalCommand, TerminalReason};
use crate::model::dock::Label;
use crate::strings::shell::DOCK_TABS;

/// What each terminal command is called in every menu.
pub(crate) const fn label(command: TerminalCommand) -> &'static str {
    match command {
        TerminalCommand::NewTerminal => "New Terminal",
        TerminalCommand::CloseTerminal => "Close Terminal",
        TerminalCommand::NextTerminal => "Next Terminal",
        TerminalCommand::PreviousTerminal => "Previous Terminal",
        TerminalCommand::RunOrStopDefaultScript => "Run or Stop Default Script",
        TerminalCommand::RestartRunScript => "Restart Run Script",
        TerminalCommand::StopRunScript => "Stop Run Script",
        TerminalCommand::RunSetupScript => "Run Setup Script",
        TerminalCommand::AttachSelectionToChat => "Attach Selection to Chat",
        TerminalCommand::TerminalCopy => "Copy",
        TerminalCommand::TerminalPaste => "Paste",
    }
}

/// Why a terminal command can't run now.
pub(crate) const fn reason(reason: TerminalReason) -> &'static str {
    match reason {
        TerminalReason::NoDock => "Works in a Workspace's Dock.",
        TerminalReason::NoTerminal => "Works in a terminal tab.",
        TerminalReason::NoRunScripts => "This Workspace has no Run script for this machine.",
        TerminalReason::NothingRuns => "No Run script is running.",
        TerminalReason::NoSetupScript => "This Workspace has no Setup script.",
        TerminalReason::SetupRuns => "Setup is running.",
    }
}

/// What a terminal's selection is called in the composer's tray.
pub(crate) const SELECTION: &str = "Terminal selection";
pub(crate) const NOTHING_SELECTED: &str = "Select text in the terminal to attach it.";

/// The Run menu's submenu, one item a run script.
pub(crate) const RUN_MENU: &str = "Run";

/// What a terminal request's failure says, in a toast: one arm per code.
pub(crate) fn failure(failure: &TerminalFailure) -> String {
    match failure {
        TerminalFailure::UnknownTerminal { .. } => "That terminal has closed.".to_owned(),
        TerminalFailure::Conflict { .. } => {
            "A script of that kind is already running in this Workspace.".to_owned()
        }
        TerminalFailure::NoSetupScript => "This Workspace has no Setup script.".to_owned(),
        TerminalFailure::NoRunScripts => "This Workspace has no Run scripts.".to_owned(),
        TerminalFailure::UnknownRunScript { name } => {
            format!("There's no Run script called {}.", script_label(name))
        }
        TerminalFailure::NotAvailableLocally { name } => {
            format!("{} isn't available on this machine.", script_label(name))
        }
        TerminalFailure::ReadOnly => "A script's output takes no typing. Stop the script and \
                                      run it again to change what it does."
            .to_owned(),
        TerminalFailure::Exited => "The terminal's program has ended.".to_owned(),
        TerminalFailure::Busy => "The terminal is busy. Try again in a moment.".to_owned(),
        TerminalFailure::PasteTooLarge { limit } => too_large(usize::try_from(*limit).ok()),
        TerminalFailure::SpawnFailed { failure } => spawn(*failure).to_owned(),
    }
}

/// A paste over the limit, `limit` bytes, which went nowhere.
pub(crate) fn too_large(limit: Option<usize>) -> String {
    let megabytes = limit.unwrap_or(MAX_PASTE) / (1024 * 1024);
    format!("That paste is over {megabytes} MB, so none of it was sent.")
}

/// Why a terminal's process didn't start.
const fn spawn(failure: SpawnFailure) -> &'static str {
    match failure {
        SpawnFailure::ShellMissing => "The terminal couldn't start: no shell was found.",
        SpawnFailure::PtyUnavailable => {
            "The terminal couldn't start: the system wouldn't open a terminal for it."
        }
        SpawnFailure::ExecFailed => "The terminal couldn't start its program.",
    }
}

/// A dock tab's name, with the Child worktree its Shell runs in after it.
pub(crate) fn tab_in(label: &Label, worktree: Option<&str>) -> String {
    match worktree {
        Some(name) => format!("{} · {name}", tab(label)),
        None => tab(label),
    }
}

/// A dock tab's name.
pub(crate) fn tab(label: &Label) -> String {
    let [setup, run, terminal] = DOCK_TABS;
    match label {
        Label::Setup => setup.to_owned(),
        Label::Run => run.to_owned(),
        Label::Shell(1) => terminal.to_owned(),
        Label::Shell(number) => format!("{terminal} {number}"),
        Label::Command(command) => command.clone(),
    }
}

/// How a terminal stands, in a script pane's header and a tab's tooltip.
pub(crate) fn state(info: &TerminalInfo) -> String {
    if info.prompt.is_some() {
        return WAITING_FOR_PASSWORD.to_owned();
    }
    match info.state {
        TerminalState::Running => "Running".to_owned(),
        TerminalState::Exited {
            code: Some(0),
            signal: None,
        } => "Finished".to_owned(),
        TerminalState::Exited {
            signal: Some(signal),
            ..
        } => format!("Stopped by signal {signal}"),
        TerminalState::Exited {
            code: Some(code), ..
        } => format!("Exited with code {code}"),
        TerminalState::Exited { .. } => "Ended".to_owned(),
        TerminalState::Failed { failure } => spawn(failure).to_owned(),
    }
}

/// A script waits at a password prompt.
pub(crate) const WAITING_FOR_PASSWORD: &str = "Waiting for a password";

/// The setup script hasn't run.
pub(crate) const SETUP_NOT_RUN: &str = "Not run yet";

/// What the Setup pane says before its script has run here.
pub(crate) const SETUP_NOT_RUN_BODY: &str = "Setup hasn't run in this Workspace.";

/// No setup script is set: this, then [`SETTINGS_FILE`] in the code face.
pub(crate) const NO_SETUP_SCRIPT: &str = "No Setup script in";

/// No run scripts are set: this, then [`SETTINGS_FILE`] in the code face.
pub(crate) const NO_RUN_SCRIPTS: &str = "No Run scripts in";

/// Where a Repository's scripts are set.
pub(crate) const SETTINGS_FILE: &str = ".ensemblr/settings.toml";

/// The Setup pane's header names its script.
pub(crate) const SETUP_NAME: &str = "Setup script";

/// The action an empty Setup or Run pane offers (phase 15's Settings).
pub(crate) const SET_UP_SCRIPTS: &str = "Set up scripts";

/// Runs the setup script.
pub(crate) const RUN_SETUP: &str = "Run Setup script";

/// Stops a script.
pub(crate) const STOP: &str = "Stop";

/// Stops a script and runs it again; starts a fresh Shell in place of one
/// that ended.
pub(crate) const RESTART: &str = "Restart";

/// Closes an ended Shell's tab.
pub(crate) const CLOSE: &str = "Close";

/// What the Run pane says while its script isn't running.
pub(crate) fn not_running(script: &str) -> String {
    format!("{} isn't running.", script_label(script))
}

/// A run script this Machine isn't offered.
pub(crate) const NOT_AVAILABLE_HERE: &str = "Not available on this machine";

/// Why a run script's item in the run menu can't be picked: this machine
/// isn't offered it, or another script runs. The running one has none: its
/// dot says so.
pub(crate) fn run_unavailable(
    script: &str,
    offered: bool,
    running: Option<&str>,
) -> Option<String> {
    match running {
        _ if !offered => Some("Not on this machine".to_owned()),
        Some(running) if running == script => None,
        Some(running) => Some(format!("Stop {} first", script_label(running))),
        None => None,
    }
}

/// Opens the address a run script listens on.
pub(crate) fn open_port(port: u16) -> String {
    format!("Open :{port}")
}

/// Above a Shell that came back after a daemon restart: the history above
/// the line is from before the restart.
pub(crate) const RESTORED: &str = "Restored from before the restart";

/// What the masked field holds before the user types.
pub(crate) const PASSWORD: &str = "Password";

/// Sends the password.
pub(crate) const SEND: &str = "Send";

/// The prompt was gone when the answer arrived: nothing was sent.
pub(crate) const PROMPT_CLOSED: &str = "The prompt closed before the answer arrived.";

/// The bar's run button while a script runs.
pub(crate) fn stop_script(script: &str) -> String {
    format!("Stop {}", script_label(script))
}

/// The bar's run button's tooltip: what a click runs. `name` is the
/// script's label already.
pub(crate) fn run_script(name: &str) -> String {
    format!("Run {name}")
}

/// The bar's menu of run scripts.
pub(crate) const RUN_SCRIPTS: &str = "Run scripts";

/// The run scripts menu's last item: the Repository's Scripts pane.
pub(crate) const CONFIGURE: &str = "Configure";

/// The dock's toggle, by whether it's open.
pub(crate) const fn toggle(open: bool) -> &'static str {
    if open {
        "Hide the Dock"
    } else {
        "Show the Dock"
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
