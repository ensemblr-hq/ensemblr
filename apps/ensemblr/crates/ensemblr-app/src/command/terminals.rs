//! The dock's, the terminals' and the run scripts' commands (phase 9): a
//! table of their own, which `COMMANDS` joins after phase 7's, with their
//! availability, their actions and their handlers (Builder C).
//!
//! A terminal with focus takes every keystroke but an app chord, the
//! platform's command key on macOS and `Ctrl+Shift+<letter>` on Linux, and
//! the commands [`skips_terminal`] lists; plain printable keys go through
//! the input handler, so input methods and dead keys work.
#![expect(dead_code, reason = "phase 9 step 0: Builder C reaches every item")]

use gpui::{Action, Div, Entity, actions};

use super::{Availability, Command, CommandId, Ctx, DisabledReason, Keys, MenuPlace, Scope};
use crate::state::app::AppState;
use crate::state::layout::{Layout, SavedLayout};

/// The dock's key context.
pub(crate) const DOCK_CONTEXT: &str = "Dock";

/// A focused terminal's key context.
pub(crate) const TERMINAL_CONTEXT: &str = "Terminal";

actions!(
    ensemblr,
    [
        /// Opens another Shell in the dock.
        NewTerminal,
        /// Stops the selected Shell or Terminal agent and closes its tab.
        CloseTerminal,
        /// Selects the dock's next tab.
        NextTerminal,
        /// Selects the dock's previous tab.
        PreviousTerminal,
        /// Starts the default run script, or stops it when it runs.
        RunOrStopDefaultScript,
        /// Stops the run script that runs and starts it again.
        RestartRunScript,
        /// Stops the run script that runs.
        StopRunScript,
        /// Runs the setup script again.
        RunSetupScript,
        /// Attaches the terminal's selection to the chat's composer.
        AttachSelectionToChat,
        /// Copies the terminal's selection.
        TerminalCopy,
        /// Pastes into the terminal.
        TerminalPaste,
        /// Starts a Terminal agent; offered only while `config.json` turns
        /// them on, absent otherwise.
        LaunchTerminalAgent,
    ]
);

/// Starts one run script by name: the Run menu's items, one per script.
#[derive(Debug, Clone, PartialEq, Eq, gpui::Action)]
#[action(namespace = ensemblr, no_json)]
pub(crate) struct RunScript {
    /// Its name.
    pub(crate) script: String,
}

/// Every terminal command, by the name its strings and tests use.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum TerminalCommand {
    NewTerminal,
    CloseTerminal,
    NextTerminal,
    PreviousTerminal,
    RunOrStopDefaultScript,
    RestartRunScript,
    StopRunScript,
    RunSetupScript,
    AttachSelectionToChat,
    TerminalCopy,
    TerminalPaste,
    LaunchTerminalAgent,
}

impl TerminalCommand {
    /// Every one, in the table's order.
    pub(crate) const ALL: [Self; 12] = [
        Self::NewTerminal,
        Self::CloseTerminal,
        Self::NextTerminal,
        Self::PreviousTerminal,
        Self::RunOrStopDefaultScript,
        Self::RestartRunScript,
        Self::StopRunScript,
        Self::RunSetupScript,
        Self::AttachSelectionToChat,
        Self::TerminalCopy,
        Self::TerminalPaste,
        Self::LaunchTerminalAgent,
    ];
}

/// Start or stop the default script: ⌘R on macOS, `Ctrl+Shift+R` on Linux,
/// where a plain `Ctrl+R` stays a shell's reverse search.
const RUN_CHORD: &str = if cfg!(target_os = "macos") {
    "cmd-r"
} else {
    "ctrl-shift-r"
};

/// Copy in a focused terminal: ⌘C, or `Ctrl+Shift+C` where `Ctrl+C`
/// interrupts.
const COPY_CHORD: &str = if cfg!(target_os = "macos") {
    "cmd-c"
} else {
    "ctrl-shift-c"
};

/// Paste in a focused terminal.
const PASTE_CHORD: &str = if cfg!(target_os = "macos") {
    "cmd-v"
} else {
    "ctrl-shift-v"
};

const fn terminal(id: TerminalCommand, places: &'static [(MenuPlace, u8)], keys: Keys) -> Command {
    Command {
        id: CommandId::Terminal(id),
        places,
        keys,
        scope: Scope::Window,
    }
}

/// The terminal commands' table, in menu order within each place. Their
/// ids and keys are frozen; Builder C may move their places. Next and
/// Previous Terminal are in no menu: the menu bar would claim their dock
/// chords everywhere.
pub(crate) const COMMANDS: &[Command] = &[
    terminal(
        TerminalCommand::NewTerminal,
        &[(MenuPlace::View, 3)],
        Keys::Global("ctrl-shift-`"),
    ),
    terminal(
        TerminalCommand::CloseTerminal,
        &[(MenuPlace::View, 3)],
        Keys::None,
    ),
    terminal(
        TerminalCommand::NextTerminal,
        &[],
        Keys::Context(DOCK_CONTEXT, "ctrl-pagedown"),
    ),
    terminal(
        TerminalCommand::PreviousTerminal,
        &[],
        Keys::Context(DOCK_CONTEXT, "ctrl-pageup"),
    ),
    terminal(
        TerminalCommand::LaunchTerminalAgent,
        &[(MenuPlace::View, 3)],
        Keys::Global("secondary-shift-a"),
    ),
    terminal(
        TerminalCommand::RunOrStopDefaultScript,
        &[(MenuPlace::View, 4)],
        Keys::Global(RUN_CHORD),
    ),
    terminal(
        TerminalCommand::RestartRunScript,
        &[(MenuPlace::View, 4)],
        Keys::None,
    ),
    terminal(
        TerminalCommand::StopRunScript,
        &[(MenuPlace::View, 4)],
        Keys::None,
    ),
    terminal(
        TerminalCommand::RunSetupScript,
        &[(MenuPlace::View, 4)],
        Keys::None,
    ),
    terminal(
        TerminalCommand::TerminalCopy,
        &[(MenuPlace::Terminal, 0)],
        Keys::Context(TERMINAL_CONTEXT, COPY_CHORD),
    ),
    terminal(
        TerminalCommand::TerminalPaste,
        &[(MenuPlace::Terminal, 0)],
        Keys::Context(TERMINAL_CONTEXT, PASTE_CHORD),
    ),
    terminal(
        TerminalCommand::AttachSelectionToChat,
        &[(MenuPlace::Terminal, 1)],
        Keys::None,
    ),
];

/// What the terminal commands' availability depends on, as plain data.
/// Builder C adds the fields it needs: the dock open, the selected tab,
/// the run script's state, a selection, Terminal agents on.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct TerminalCtx {}

impl TerminalCtx {
    /// The context `app` and `layout` make.
    pub(crate) fn of(app: &AppState, layout: &SavedLayout) -> Self {
        let _ = (app, layout);
        Self::default()
    }
}

/// Whether `command` can run in `ctx`. Every one arrives with Builder C.
pub(crate) const fn availability(command: TerminalCommand, ctx: &Ctx) -> Availability {
    let _ = (command, ctx);
    Availability::Disabled(DisabledReason::NotYet)
}

/// The action `command` dispatches.
pub(crate) fn action(command: TerminalCommand) -> Box<dyn Action> {
    match command {
        TerminalCommand::NewTerminal => Box::new(NewTerminal),
        TerminalCommand::CloseTerminal => Box::new(CloseTerminal),
        TerminalCommand::NextTerminal => Box::new(NextTerminal),
        TerminalCommand::PreviousTerminal => Box::new(PreviousTerminal),
        TerminalCommand::RunOrStopDefaultScript => Box::new(RunOrStopDefaultScript),
        TerminalCommand::RestartRunScript => Box::new(RestartRunScript),
        TerminalCommand::StopRunScript => Box::new(StopRunScript),
        TerminalCommand::RunSetupScript => Box::new(RunSetupScript),
        TerminalCommand::AttachSelectionToChat => Box::new(AttachSelectionToChat),
        TerminalCommand::TerminalCopy => Box::new(TerminalCopy),
        TerminalCommand::TerminalPaste => Box::new(TerminalPaste),
        TerminalCommand::LaunchTerminalAgent => Box::new(LaunchTerminalAgent),
    }
}

/// `root`, the Main window's, with the terminal commands' Window-scope
/// handlers, each through `handlers::on` so it is attached exactly when it
/// is live. None is yet.
pub(crate) fn attach(root: Div, ctx: &Ctx, app: &Entity<AppState>, layout: &Entity<Layout>) -> Div {
    let _ = (ctx, app, layout);
    root
}

/// Whether `id`'s chord passes a focused terminal by, to the app, rather
/// than reaching its program: Toggle Dock, New Terminal, Next and Previous
/// Terminal, Copy and Paste, and the shell's region keys.
#[expect(clippy::unimplemented, reason = "phase 9 step 0: Builder C implements")]
pub(crate) fn skips_terminal(id: CommandId) -> bool {
    let _ = id;
    unimplemented!("phase 9, Builder C")
}
