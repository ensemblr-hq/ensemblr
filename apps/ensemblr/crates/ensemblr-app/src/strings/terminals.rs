//! Every word the dock and the terminals show (phase 9): the commands'
//! labels, each terminal failure code's sentence, the tabs, states and
//! actions (ADR 0115). Builder C adds the rest.

use ensemblr_client::TerminalFailure;

use crate::command::terminals::TerminalCommand;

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
        TerminalCommand::LaunchTerminalAgent => "Launch Terminal Agent…",
    }
}

/// What a terminal request's failure says, in a toast: one arm per code.
#[expect(clippy::unimplemented, reason = "phase 9 step 0: Builder C implements")]
pub(crate) fn failure(failure: &TerminalFailure) -> String {
    let _ = failure;
    unimplemented!("phase 9, Builder C")
}
