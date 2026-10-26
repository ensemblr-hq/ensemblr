//! The dock's, the terminals' and the run scripts' commands (phase 9): a
//! table of their own, which `COMMANDS` joins after phase 7's, with their
//! availability, their actions and their handlers (Builder C).
//!
//! A terminal with focus takes every keystroke but an app chord, the
//! platform's command key on macOS and `Ctrl+Shift+<letter>` on Linux, and
//! the commands [`skips_terminal`] lists; plain printable keys go through
//! the input handler, so input methods and dead keys work.

use ensemblr_client::StartTerminal;
use ensemblr_core::terminal::offered_locally;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    Action, AnyWindowHandle, App, Div, Entity, InteractiveElement as _, Keystroke, actions,
};

use super::handlers::on;
use super::{Availability, Command, CommandId, Ctx, DisabledReason, Keys, MenuPlace, Scope, all};
use crate::model::dock::{self, DockFacts, Shown};
use crate::model::{Connection, View};
use crate::state::app::AppState;
use crate::state::dock::{After, select, start, stop};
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
    #[cfg(test)]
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
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is a fact of its own the commands read"
)]
pub(crate) struct TerminalCtx {
    /// The dock is open.
    pub(crate) open: bool,
    /// How many tabs its bar has.
    pub(crate) tabs: usize,
    /// The tab shown is a Shell's or a Terminal agent's.
    pub(crate) closes: bool,
    /// The open dock shows a terminal.
    pub(crate) terminal: bool,
    /// The open dock shows a terminal that takes typing, and runs.
    pub(crate) typing: bool,
    /// A setup script is set.
    pub(crate) setup: bool,
    /// The setup script runs.
    pub(crate) setup_runs: bool,
    /// The default run script is offered on this Machine.
    pub(crate) default_script: bool,
    /// A run script runs.
    pub(crate) run_runs: bool,
    /// The run scripts, by name, each with whether this Machine is
    /// offered it: the Run menu's items.
    pub(crate) scripts: Vec<(String, bool)>,
    /// Terminal agents are on in `config.json`
    /// (`app.experimental.tuiHarnesses`); off, their command is absent.
    pub(crate) agents: bool,
}

impl TerminalCtx {
    /// The context `app` and `layout` make.
    pub(crate) fn of(app: &AppState, layout: &SavedLayout) -> Self {
        let docked = app.connection() == Connection::Ready
            && app.view() == View::Workspace
            && app.target().is_some();
        let open = layout.open.dock;
        let base = Self {
            open,
            agents: app.terminal_agents(),
            ..Self::default()
        };
        let Some(facts) = app
            .dock()
            .filter(|facts| docked && app.target() == Some(facts.workspace))
        else {
            return base;
        };
        let shown = dock::shown(facts, layout.dock_tabs.get(&facts.workspace).copied());
        let info = dock::terminal_of(facts, shown).filter(|_| open);
        Self {
            tabs: dock::tabs(facts).len(),
            closes: matches!(shown, Shown::Terminal(_)),
            terminal: info.is_some(),
            typing: info.is_some_and(|info| info.kind.takes_input() && dock::runs(info)),
            setup: facts.scripts.setup.is_some(),
            setup_runs: dock::setup_terminal(&facts.dock).is_some_and(dock::runs),
            default_script: dock::default_offered(&facts.scripts).is_some(),
            run_runs: dock::run_terminal(&facts.dock).is_some_and(dock::runs),
            scripts: facts
                .scripts
                .run
                .iter()
                .map(|script| (script.name.clone(), offered_locally(script)))
                .collect(),
            ..base
        }
    }
}

/// Why a terminal command can't run: a code `strings::terminals::reason`
/// words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TerminalReason {
    /// No Workspace's dock is on screen, or it is closed.
    NoDock,
    /// The dock shows no terminal of that kind.
    NoTerminal,
    /// No run script is offered on this Machine.
    NoRunScripts,
    /// No run script runs.
    NothingRuns,
    /// No setup script is set.
    NoSetupScript,
    /// The setup script runs already.
    SetupRuns,
    /// Terminal agents are off.
    AgentsOff,
}

/// Whether a Workspace's dock is on screen: connected, a Workspace
/// selected and its view shown.
fn docked(ctx: &Ctx) -> bool {
    ctx.connected && ctx.view == View::Workspace && ctx.selected.is_some()
}

/// Toggle Dock's availability: live wherever the dock shows.
pub(crate) fn dock_shown(ctx: &Ctx) -> Availability {
    if docked(ctx) {
        Availability::Live
    } else {
        Availability::Disabled(DisabledReason::Terminal(TerminalReason::NoDock))
    }
}

/// Whether `command` can run in `ctx`.
pub(crate) fn availability(command: TerminalCommand, ctx: &Ctx) -> Availability {
    use Availability::{Disabled, Live};
    let terminals = &ctx.terminals;
    let unless = |live: bool, why: TerminalReason| {
        if live {
            Live
        } else {
            Disabled(DisabledReason::Terminal(why))
        }
    };
    if !ctx.window_open {
        return Disabled(DisabledReason::NoWindow);
    }
    if !docked(ctx) {
        return Disabled(DisabledReason::Terminal(TerminalReason::NoDock));
    }
    match command {
        TerminalCommand::NewTerminal => Live,
        TerminalCommand::CloseTerminal => unless(terminals.closes, TerminalReason::NoTerminal),
        TerminalCommand::NextTerminal | TerminalCommand::PreviousTerminal => {
            unless(terminals.open && terminals.tabs > 1, TerminalReason::NoDock)
        }
        TerminalCommand::RunOrStopDefaultScript => unless(
            terminals.default_script || terminals.run_runs,
            TerminalReason::NoRunScripts,
        ),
        TerminalCommand::RestartRunScript | TerminalCommand::StopRunScript => {
            unless(terminals.run_runs, TerminalReason::NothingRuns)
        }
        TerminalCommand::RunSetupScript if !terminals.setup => {
            Disabled(DisabledReason::Terminal(TerminalReason::NoSetupScript))
        }
        TerminalCommand::RunSetupScript => unless(!terminals.setup_runs, TerminalReason::SetupRuns),
        TerminalCommand::AttachSelectionToChat => {
            unless(terminals.terminal, TerminalReason::NoTerminal)
        }
        TerminalCommand::TerminalCopy => unless(terminals.terminal, TerminalReason::NoTerminal),
        TerminalCommand::TerminalPaste => unless(terminals.typing, TerminalReason::NoTerminal),
        TerminalCommand::LaunchTerminalAgent => unless(terminals.agents, TerminalReason::AgentsOff),
    }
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
/// handlers that act on the dock's data, each through `handlers::on` so it
/// is attached exactly when it is live. New Terminal, Launch Terminal
/// Agent, Copy and Paste need the dock's own state: `ui::dock::attach`
/// attaches them.
pub(crate) fn attach(root: Div, ctx: &Ctx, app: &Entity<AppState>, layout: &Entity<Layout>) -> Div {
    let handler = |command: TerminalCommand| {
        let (app, layout) = (app.clone(), layout.clone());
        move |window: &mut gpui::Window, cx: &mut App| {
            act(command, &app, &layout, window.window_handle(), cx);
        }
    };
    let id = |command| CommandId::Terminal(command);
    let (close, next, previous) = (
        handler(TerminalCommand::CloseTerminal),
        handler(TerminalCommand::NextTerminal),
        handler(TerminalCommand::PreviousTerminal),
    );
    let root = on(
        root,
        id(TerminalCommand::CloseTerminal),
        ctx,
        move |_: &CloseTerminal, window, cx| close(window, cx),
    );
    let root = on(
        root,
        id(TerminalCommand::NextTerminal),
        ctx,
        move |_: &NextTerminal, window, cx| next(window, cx),
    );
    let root = on(
        root,
        id(TerminalCommand::PreviousTerminal),
        ctx,
        move |_: &PreviousTerminal, window, cx| previous(window, cx),
    );
    let (toggle, restart, halt, setup) = (
        handler(TerminalCommand::RunOrStopDefaultScript),
        handler(TerminalCommand::RestartRunScript),
        handler(TerminalCommand::StopRunScript),
        handler(TerminalCommand::RunSetupScript),
    );
    let root = on(
        root,
        id(TerminalCommand::RunOrStopDefaultScript),
        ctx,
        move |_: &RunOrStopDefaultScript, window, cx| toggle(window, cx),
    );
    let root = on(
        root,
        id(TerminalCommand::RestartRunScript),
        ctx,
        move |_: &RestartRunScript, window, cx| restart(window, cx),
    );
    let root = on(
        root,
        id(TerminalCommand::StopRunScript),
        ctx,
        move |_: &StopRunScript, window, cx| halt(window, cx),
    );
    let root = on(
        root,
        id(TerminalCommand::RunSetupScript),
        ctx,
        move |_: &RunSetupScript, window, cx| setup(window, cx),
    );
    // One script by name: live whenever the dock is, as its menu lists
    // only what the Workspace declares.
    let (app, layout) = (app.clone(), layout.clone());
    root.when(ctx.window_open && docked(ctx), |root| {
        root.on_action(move |action: &RunScript, window, cx| {
            let Some(facts) = facts(&app, cx) else {
                return;
            };
            let run = StartTerminal::Run {
                script: Some(action.script.clone()),
                restart: false,
            };
            let window = window.window_handle();
            start(
                &app,
                &layout,
                facts.workspace,
                run,
                After::Select,
                window,
                cx,
            );
        })
    })
}

/// The dock on screen, if its Workspace is the one commands act on.
fn facts(app: &Entity<AppState>, cx: &App) -> Option<DockFacts> {
    let app = app.read(cx);
    app.dock()
        .filter(|facts| app.target() == Some(facts.workspace))
        .cloned()
}

/// Runs `command` on the dock on screen.
fn act(
    command: TerminalCommand,
    app: &Entity<AppState>,
    layout: &Entity<Layout>,
    window: AnyWindowHandle,
    cx: &mut App,
) {
    let Some(facts) = facts(app, cx) else {
        return;
    };
    let workspace = facts.workspace;
    let kept = layout.read(cx).saved().dock_tabs.get(&workspace).copied();
    let shown = dock::shown(&facts, kept);
    let running = dock::run_terminal(&facts.dock).filter(|info| dock::runs(info));
    match command {
        TerminalCommand::CloseTerminal => {
            if let Shown::Terminal(terminal) = shown {
                stop(app, terminal, true, window, cx);
            }
        }
        TerminalCommand::NextTerminal | TerminalCommand::PreviousTerminal => {
            let forward = command == TerminalCommand::NextTerminal;
            select(layout, workspace, dock::step(&facts, shown, forward), cx);
        }
        TerminalCommand::RunOrStopDefaultScript | TerminalCommand::StopRunScript => match running {
            Some(info) => stop(app, info.id, false, window, cx),
            None if command == TerminalCommand::RunOrStopDefaultScript => {
                let run = StartTerminal::Run {
                    script: None,
                    restart: false,
                };
                start(app, layout, workspace, run, After::Select, window, cx);
            }
            None => {}
        },
        TerminalCommand::RestartRunScript => {
            let script = running.and_then(dock::script_of).map(str::to_owned);
            let run = StartTerminal::Run {
                script,
                restart: true,
            };
            start(app, layout, workspace, run, After::Select, window, cx);
        }
        TerminalCommand::RunSetupScript => {
            start(
                app,
                layout,
                workspace,
                StartTerminal::Setup,
                After::Select,
                window,
                cx,
            );
        }
        TerminalCommand::NewTerminal
        | TerminalCommand::AttachSelectionToChat
        | TerminalCommand::TerminalCopy
        | TerminalCommand::TerminalPaste
        | TerminalCommand::LaunchTerminalAgent => {
            tracing::debug!(?command, "the dock's own state runs it");
        }
    }
}

/// Whether `id`'s chord passes a focused terminal by, to the app, rather
/// than reaching its program: Toggle Dock, New Terminal, Next and Previous
/// Terminal, Copy and Paste, and the shell's region keys.
pub(crate) const fn skips_terminal(id: CommandId) -> bool {
    matches!(
        id,
        CommandId::ToggleDock
            | CommandId::NextRegion
            | CommandId::PreviousRegion
            | CommandId::Terminal(
                TerminalCommand::NewTerminal
                    | TerminalCommand::NextTerminal
                    | TerminalCommand::PreviousTerminal
                    | TerminalCommand::TerminalCopy
                    | TerminalCommand::TerminalPaste
            )
    )
}

/// The chords of the commands that skip the terminal, as this platform
/// binds them: what a focused terminal's interceptor lets by.
pub(crate) fn passing_chords() -> Vec<Keystroke> {
    all()
        .filter(|command| skips_terminal(command.id))
        .filter_map(|command| match command.keys {
            Keys::Context(_, chord) => Some(chord),
            keys => keys.global(),
        })
        .filter_map(|chord| Keystroke::parse(chord).ok())
        .collect()
}

#[cfg(test)]
mod tests;
