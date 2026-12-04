//! Whether a command can run now, and why not: what the command table's
//! availability answers with.

use gpui::App;

use super::{Ctx, IntegrationsCtx, SavedLayout, integrations, review, terminals};
use crate::model::View;
use crate::model::work_state::Busy;
use crate::state::app::AppState;

/// Whether a command can run now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Availability {
    /// It can: its handler is attached.
    Live,
    /// It can't, and why.
    Disabled(DisabledReason),
}

impl Availability {
    /// Whether it can run now.
    pub(crate) const fn is_live(self) -> bool {
        matches!(self, Self::Live)
    }
}

/// Why a command is disabled: a code `strings::commands::reason` words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DisabledReason {
    /// The daemon isn't connected.
    Disconnected,
    /// No Workspace is selected.
    NothingSelected,
    /// The Main window isn't open.
    NoWindow,
    /// It works only on the Board.
    NotOnBoard,
    /// Settings, setup and the import cover the sidebar.
    NoSidebar,
    /// The legacy cutover belongs to the Release Channel only.
    WrongChannel,
    /// No Workspace waits for the user.
    NothingWaits,
    /// The daemon is connected already.
    Connected,
    /// It works in a Workspace's chat tabs, which aren't shown (phase 8).
    NoChatTabs,
    /// The focused Session cannot perform the activity action now.
    ActivityUnavailable,
    /// The focused Session's Harness isn't running.
    NoHarnessRunning,
    /// No turn runs in the open chat tab (phase 8).
    NoTurn,
    /// No chat tab of the shown Workspace was closed.
    NoClosedTab,
    /// The open chat tab is a sub-agent's, which has no composer.
    SubAgent,
    /// Why a terminal command can't run (phase 9, `terminals`).
    Terminal(terminals::TerminalReason),
    /// Why a review command can't run (phase 10).
    Review(review::ReviewReason),
    /// No plan waits for review in the open chat tab (phase 11).
    NoPlan,
    /// Turns run in the selected Workspace (phase 11).
    TurnsRunning,
    /// The Workspace is being archived, restored, deleted or made.
    Busy(Busy),
    /// Why a phase 14 command can't run.
    Integrations(integrations::IntegrationsReason),
    /// Every Environment is connected: nothing to reconnect.
    AllConnected,
    /// No Install or Sign-in goes on.
    NoSetupRun,
    /// The Workspace has no live Child worktree (phase 21).
    NoChildWorktree,
    /// No other Environment is connected to copy to.
    NoOtherEnvironment,
    /// The Workspace has a message or a changed file: it can't move.
    NotUntouched,
    /// It works from Settings.
    NotInSettings,
    /// It works from Settings' Integrations pane.
    NotInIntegrations,
    /// The local daemon has no update ready to be installed now.
    UpdateUnavailable,
    /// An update is ready, but its controls are already in use.
    UpdateBusy,
    /// Automatic updates are off, so the app checks for none.
    UpdateCheckOff,
    /// The app can't check now: it is checking, downloading or installing,
    /// waits for its daemon, or doesn't update itself.
    UpdateCheckUnavailable,
}

/// The availability of a command that acts on the focused Session.
///
/// Takes the context `ctx`, whether the Session's state `permits` the
/// command, and the `otherwise` reason to give when it doesn't. A closed
/// window, a lost connection and no selected Session come first.
pub(super) fn in_focused_session(
    ctx: &Ctx,
    permits: bool,
    otherwise: DisabledReason,
) -> Availability {
    if !ctx.window_open {
        return Availability::Disabled(DisabledReason::NoWindow);
    }
    if !ctx.connected {
        return Availability::Disabled(DisabledReason::Disconnected);
    }
    if ctx.view != View::Workspace || ctx.selected.is_none() {
        return Availability::Disabled(DisabledReason::NoChatTabs);
    }
    if permits {
        Availability::Live
    } else {
        Availability::Disabled(otherwise)
    }
}

impl Ctx {
    /// The context `app` and `layout` make, with the Main window open or
    /// not.
    pub(crate) fn of(app: &AppState, layout: &SavedLayout, window_open: bool, cx: &App) -> Self {
        let setup_runs = crate::state::prefs::Prefs::get(cx)
            .is_some_and(|prefs| prefs.setup.read(cx).any_run_active());
        Self {
            setup_runs,
            activity: app.focused_activity(cx),
            failures: app.focused_failures(cx),
            update_ready: app
                .updates()
                .is_some_and(|controls| controls.read(cx).available_restart().is_some()),
            update_busy: app.updates().is_some_and(|controls| {
                let model = controls.read(cx).model();
                model.ready().is_some() && model.busy()
            }),
            update_check: app
                .updates()
                .is_some_and(|controls| controls.read(cx).model().can_check()),
            updates_off: app
                .updates()
                .is_some_and(|controls| controls.read(cx).model().automatic() == Some(false)),
            ..Self::with_integrations(app, layout, window_open, IntegrationsCtx::of(app, cx))
        }
    }
}
