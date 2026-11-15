//! Phase 19's command table: the app's Environments (add, manage, reconnect,
//! switch, copy settings, copy a sign-in).
//!
//! Each handler is in its part's file under `handlers`: B5 Environments, B7 the
//! picker, B8 the copies.

use gpui::{Action, actions};

use super::{Availability, Command, CommandId, Ctx, DisabledReason, Keys, MenuPlace, Scope};
use crate::model::View;

pub(crate) mod handlers;

actions!(
    ensemblr,
    [
        /// Opens the dialog that adds an Environment.
        AddEnvironment,
        /// Opens Settings on its Environments pane.
        ManageEnvironments,
        /// Dials every Environment that isn't Ready again.
        ReconnectEnvironments,
        /// Opens the picker that moves the selected Workspace's draft to another Environment.
        SwitchEnvironment,
        /// Copies this Environment's settings to another.
        CopySettings,
        /// Copies a sign-in to another Environment.
        CopySignIn,
        /// Opens the dialog that moves the selected Workspace to another Environment.
        MoveTo
    ]
);

/// Every phase 19 command.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum EnvironmentCommand {
    /// "Add Environment…".
    Add,
    /// "Environments…".
    Manage,
    /// "Reconnect Environments".
    Reconnect,
    /// "Switch Environment…".
    Switch,
    /// "Copy Settings to…".
    CopySettings,
    /// "Copy Sign-in to…".
    CopySignIn,
    /// "Move to…" (part C4).
    MoveTo,
}

impl EnvironmentCommand {
    /// Every command in table order.
    #[cfg(test)]
    pub(crate) const ALL: [Self; 7] = [
        Self::Add,
        Self::Manage,
        Self::Reconnect,
        Self::Switch,
        Self::CopySettings,
        Self::CopySignIn,
        Self::MoveTo,
    ];
}

const fn row(command: EnvironmentCommand, places: &'static [(MenuPlace, u8)]) -> Command {
    Command {
        id: CommandId::Environment(command),
        places,
        keys: Keys::None,
        scope: Scope::Window,
    }
}

/// Phase 19's table.
pub(crate) const COMMANDS: &[Command] = &[
    row(EnvironmentCommand::Add, &[(MenuPlace::File, 2)]),
    row(EnvironmentCommand::Manage, &[(MenuPlace::App, 2)]),
    row(EnvironmentCommand::Reconnect, &[(MenuPlace::File, 2)]),
    row(EnvironmentCommand::Switch, &[(MenuPlace::File, 1)]),
    row(EnvironmentCommand::CopySettings, &[(MenuPlace::App, 2)]),
    row(EnvironmentCommand::CopySignIn, &[(MenuPlace::App, 2)]),
    row(EnvironmentCommand::MoveTo, &[(MenuPlace::Workspace, 2)]),
];

/// What phase 19's commands depend on, as plain data.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct EnvironmentFacts {
    /// An Environment isn't connected: Reconnect has something to do.
    pub(crate) any_not_ready: bool,
    /// How many Environments are connected.
    pub(crate) ready: usize,
    /// The Workspace the commands act on has no message and no changed
    /// file: Switch Environment has a Workspace to move.
    pub(crate) untouched: bool,
    /// The Workspaces whose Move runs: they can't be moved again.
    pub(crate) moving: Vec<ensemblr_core::WorkspaceId>,
}

impl EnvironmentFacts {
    /// What `app`'s Environments say.
    pub(crate) fn of(app: &crate::state::app::AppState) -> Self {
        Self {
            any_not_ready: app.any_not_ready(),
            ready: app
                .environment_choices()
                .iter()
                .filter(|choice| choice.ready)
                .count(),
            untouched: app.view() == View::Workspace
                && app
                    .target()
                    .is_some_and(|workspace| app.is_untouched(workspace)),
            moving: app.moves().running_keys().map(|key| key.id).collect(),
        }
    }
}

/// Whether `command` can run now.
pub(crate) fn availability(command: EnvironmentCommand, ctx: &Ctx) -> Availability {
    use crate::model::settings::Pane;
    let disabled = |reason| Availability::Disabled(reason);
    let copy_from = |pane: Option<Pane>, reason| match ctx.view {
        View::Settings(route) if pane.is_none_or(|pane| route.pane == pane) => {
            if ctx.environments.ready < 2 {
                disabled(DisabledReason::NoOtherEnvironment)
            } else {
                Availability::Live
            }
        }
        _ => disabled(reason),
    };
    if !ctx.window_open {
        return disabled(DisabledReason::NoWindow);
    }
    match command {
        EnvironmentCommand::Reconnect if ctx.environments.any_not_ready => Availability::Live,
        EnvironmentCommand::Reconnect => disabled(DisabledReason::AllConnected),
        EnvironmentCommand::Switch
            if !matches!(ctx.view, View::Workspace) || !ctx.environments.untouched =>
        {
            disabled(DisabledReason::NotUntouched)
        }
        EnvironmentCommand::Switch if ctx.environments.ready < 2 => {
            disabled(DisabledReason::NoOtherEnvironment)
        }
        EnvironmentCommand::Add | EnvironmentCommand::Manage | EnvironmentCommand::Switch => {
            Availability::Live
        }
        EnvironmentCommand::MoveTo => move_to(ctx),
        EnvironmentCommand::CopySettings => copy_from(None, DisabledReason::NotInSettings),
        EnvironmentCommand::CopySignIn => {
            copy_from(Some(Pane::Integrations), DisabledReason::NotInIntegrations)
        }
    }
}

/// Whether the Workspace the command acts on can be moved: another
/// Environment is Ready and no Move of it runs.
fn move_to(ctx: &Ctx) -> Availability {
    let Some(workspace) = ctx
        .selected
        .filter(|_| matches!(ctx.view, View::Workspace | View::Board))
    else {
        return Availability::Disabled(DisabledReason::NothingSelected);
    };
    if ctx.environments.moving.contains(&workspace) {
        return Availability::Disabled(DisabledReason::Busy(
            crate::model::work_state::Busy::Moving,
        ));
    }
    if ctx.environments.ready < 2 {
        return Availability::Disabled(DisabledReason::NoOtherEnvironment);
    }
    Availability::Live
}

/// The action `command` dispatches.
pub(crate) fn action(command: EnvironmentCommand) -> Box<dyn Action> {
    match command {
        EnvironmentCommand::Add => Box::new(AddEnvironment),
        EnvironmentCommand::Manage => Box::new(ManageEnvironments),
        EnvironmentCommand::Reconnect => Box::new(ReconnectEnvironments),
        EnvironmentCommand::Switch => Box::new(SwitchEnvironment),
        EnvironmentCommand::CopySettings => Box::new(CopySettings),
        EnvironmentCommand::CopySignIn => Box::new(CopySignIn),
        EnvironmentCommand::MoveTo => Box::new(MoveTo),
    }
}

/// Its menu and palette label.
pub(crate) const fn label(command: EnvironmentCommand) -> &'static str {
    match command {
        EnvironmentCommand::Add => "Add Environment…",
        EnvironmentCommand::Manage => "Environments…",
        EnvironmentCommand::Reconnect => "Reconnect Environments",
        EnvironmentCommand::Switch => "Switch Environment…",
        EnvironmentCommand::CopySettings => "Copy Settings to…",
        EnvironmentCommand::CopySignIn => "Copy Sign-in to…",
        EnvironmentCommand::MoveTo => crate::strings::moving::MOVE_TO,
    }
}
