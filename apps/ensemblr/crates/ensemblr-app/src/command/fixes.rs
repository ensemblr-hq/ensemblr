//! Phase 20's command table: ending an Install or a Sign-in that goes on.
//!
//! Starting and ending one by its buttons are two plain actions,
//! [`StartFix`] and [`StopFix`], that carry which program and way: like
//! `OpenSettingsPane`, they have no menu place. [`attach`] answers them and
//! the table's one command.

use ensemblr_core::setup::{FixKind, Program, Way};
use gpui::{Action, Div, Entity, InteractiveElement as _};

use super::handlers::on;
use super::{Availability, Command, CommandId, Ctx, DisabledReason, Keys, MenuPlace, Scope};
use crate::state::layout::Layout;
use crate::state::prefs::Prefs;

gpui::actions!(
    ensemblr,
    [
        /// Ends every Install and Sign-in that goes on.
        StopSetupRuns
    ]
);

/// Starts an Install or a Sign-in on this computer's daemon.
#[derive(Debug, Clone, PartialEq, Eq, gpui::Action)]
#[action(namespace = ensemblr, no_json)]
pub(crate) struct StartFix {
    /// Whose.
    pub(crate) program: Program,
    /// Which.
    pub(crate) kind: FixKind,
    /// How.
    pub(crate) way: Way,
}

/// Opens a Dock terminal in the selected Workspace with `command` typed in:
/// a GitLab host's sign-in, which `glab` runs and the user answers.
#[derive(Debug, Clone, PartialEq, Eq, gpui::Action)]
#[action(namespace = ensemblr, no_json)]
pub(crate) struct RunInTerminal {
    /// What to type, such as `glab auth login --hostname gitlab.com`.
    pub(crate) command: String,
}

/// Ends `program`'s run, or clears it once it failed.
#[derive(Debug, Clone, PartialEq, Eq, gpui::Action)]
#[action(namespace = ensemblr, no_json)]
pub(crate) struct StopFix {
    /// Whose.
    pub(crate) program: Program,
}

/// Every phase 20 command.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum FixCommand {
    /// "Stop Install and Sign-in".
    StopRuns,
}

impl FixCommand {
    /// Every command in table order.
    #[cfg(test)]
    pub(crate) const ALL: [Self; 1] = [Self::StopRuns];
}

/// Phase 20's table.
pub(crate) const COMMANDS: &[Command] = &[Command {
    id: CommandId::Fixes(FixCommand::StopRuns),
    places: &[(MenuPlace::App, 2)],
    keys: Keys::None,
    scope: Scope::Window,
}];

/// Whether `command` can run now.
pub(crate) const fn availability(command: FixCommand, ctx: &Ctx) -> Availability {
    match command {
        FixCommand::StopRuns if !ctx.window_open => {
            Availability::Disabled(DisabledReason::NoWindow)
        }
        FixCommand::StopRuns if ctx.setup_runs => Availability::Live,
        FixCommand::StopRuns => Availability::Disabled(DisabledReason::NoSetupRun),
    }
}

/// The action `command` dispatches.
pub(crate) fn action(command: FixCommand) -> Box<dyn Action> {
    match command {
        FixCommand::StopRuns => Box::new(StopSetupRuns),
    }
}

/// Its menu and palette label.
pub(crate) fn label(command: FixCommand) -> &'static str {
    match command {
        FixCommand::StopRuns => crate::strings::tr("commands-label-stop-setup-runs"),
    }
}

/// `root` with the handlers of phase 20's actions: the buttons' two, always
/// (a button shows only where the run can start), and the table's command
/// while it is live.
///
/// `ctx` says which commands are live and `layout` keeps a new sign-in
/// terminal's Dock tab. Returns `root`.
pub(crate) fn attach(root: Div, ctx: &Ctx, layout: &Entity<Layout>) -> Div {
    let layout = layout.clone();
    let root = root
        .on_action(|action: &StartFix, _, cx| {
            let StartFix { program, kind, way } = action.clone();
            if let Some(setup) = Prefs::get(cx).map(|prefs| prefs.setup.clone()) {
                setup.update(cx, |setup, cx| setup.start_fix(program, kind, way, cx));
            }
        })
        .on_action(move |action: &RunInTerminal, window, cx| {
            let command = action.command.clone();
            let (handle, layout) = (window.window_handle(), layout.clone());
            if let Some(setup) = Prefs::get(cx).map(|prefs| prefs.setup.clone()) {
                setup.update(cx, |setup, cx| {
                    setup.run_in_terminal(command, handle, layout, cx);
                });
            }
        })
        .on_action(|action: &StopFix, _, cx| {
            let program = action.program;
            if let Some(setup) = Prefs::get(cx).map(|prefs| prefs.setup.clone()) {
                setup.update(cx, |setup, cx| setup.stop_fix(program, cx));
            }
        });
    on(
        root,
        CommandId::Fixes(FixCommand::StopRuns),
        ctx,
        |_: &StopSetupRuns, _, cx| {
            if let Some(setup) = Prefs::get(cx).map(|prefs| prefs.setup.clone()) {
                setup.update(cx, |setup, cx| setup.stop_runs(cx));
            }
        },
    )
}
