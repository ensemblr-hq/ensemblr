//! Commands for the focused Session's failures (phase 23): Restart Agent.

use ensemblr_client::SessionState;
use gpui::{Action, Div, Entity, Window};

use super::{Availability, Command, CommandId, Ctx, DisabledReason, Keys, MenuPlace, Scope};
use crate::model::View;
use crate::state::chat::timeline::SessionTimeline;
use crate::ui::chat::view::ChatTabsView;

gpui::actions!(ensemblr, [RestartAgent]);

/// Commands offered for a Session whose Harness misbehaves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum FailureCommand {
    /// Ends the Harness's process; the next message resumes the Session.
    Restart,
}

/// What the focused Session lets a failure command do.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Facts {
    /// Its Harness runs: the Session is open and its Harness started.
    harness_runs: bool,
}

impl Facts {
    /// Reads the facts from `timeline`'s summary: the Harness runs while the
    /// Session isn't closed and has no start or resume problem.
    pub(crate) fn of(timeline: &SessionTimeline) -> Self {
        Self {
            harness_runs: timeline.summary().is_some_and(|summary| {
                summary.state != SessionState::Closed && summary.problem.is_none()
            }),
        }
    }

    /// Whether `command` can act on this Session now.
    pub(crate) const fn permits(self, command: FailureCommand) -> bool {
        match command {
            FailureCommand::Restart => self.harness_runs,
        }
    }
}

/// The failure commands in menu order.
pub(crate) const COMMANDS: &[Command] = &[Command {
    id: CommandId::Failure(FailureCommand::Restart),
    places: &[(MenuPlace::View, 4)],
    keys: Keys::None,
    scope: Scope::Window,
}];

/// Whether `command` can act in the focused Session `ctx` describes.
pub(super) fn availability(command: FailureCommand, ctx: &Ctx) -> Availability {
    if !ctx.window_open {
        return Availability::Disabled(DisabledReason::NoWindow);
    }
    if !ctx.connected {
        return Availability::Disabled(DisabledReason::Disconnected);
    }
    if ctx.view != View::Workspace || ctx.selected.is_none() {
        return Availability::Disabled(DisabledReason::NoChatTabs);
    }
    if ctx.failures.permits(command) {
        Availability::Live
    } else {
        Availability::Disabled(DisabledReason::NoHarnessRunning)
    }
}

/// Builds the GPUI action for `command`.
pub(super) fn action(command: FailureCommand) -> Box<dyn Action> {
    match command {
        FailureCommand::Restart => Box::new(RestartAgent),
    }
}

/// Attaches the failure handlers to `root` for the focused chat.
pub(super) fn attach(root: Div, ctx: &Ctx, view: &Entity<ChatTabsView>) -> Div {
    let view = view.clone();
    super::handlers::on(
        root,
        CommandId::Failure(FailureCommand::Restart),
        ctx,
        move |_: &RestartAgent, window: &mut Window, cx| {
            let Some(tabs) = view.read(cx).current() else {
                return;
            };
            let Some(timeline) = tabs.read(cx).timeline().cloned() else {
                return;
            };
            SessionTimeline::restart_harness(&timeline, window.window_handle(), cx);
        },
    )
}
