//! Phase 15's commands (TSC-327): Settings and its panes, the command
//! palette, the setup wizard and checks, the diagnostics bundle,
//! `config.json`, the theme, Open in, and the wizard's two ways to start a
//! Project. They sit behind [`CommandId::Settings`] in the shared table:
//! [`COMMANDS`] is chained after phase 7's by [`super::all`].
//!
//! Handlers live in `shell` (Builder C: Settings, the wizard, the theme)
//! and `tools` (Builder B: the palette, setup, diagnostics, `config.json`,
//! Open in, new Projects); [`attach`] and [`app_actions`] hand each its
//! part of the window's root and the app.

mod shell;
mod tools;

#[cfg(any(test, feature = "ui-snapshots"))]
pub(crate) use tools::bundle_notification;

pub(crate) use shell::{open_project_settings, open_repo};

use ensemblr_core::WorkspaceId;
use ensemblr_core::setup::SettingsPane;
use gpui::{Action, App, Div, Entity, Window, actions};

use super::{
    Availability, Command, CommandId, Ctx, DisabledReason, Keys, MenuPlace, Scope, command,
};
use crate::state::app::AppState;
use crate::state::layout::Layout;

/// The key context Settings binds its own keys in: Escape leaves it once
/// nothing inside it is open.
pub(crate) const SETTINGS_CONTEXT: &str = "Settings";

actions!(
    ensemblr,
    [
        /// Shows Settings, or leaves it when it shows.
        OpenSettings,
        /// Leaves Settings for the view under it.
        CloseSettings,
        /// Shows the Repository panes for the target Workspace's Project.
        OpenRepoSettings,
        /// Shows Repository → Automations for the target Workspace's Project.
        OpenRepoAutomations,
        /// Opens the command palette.
        ShowPalette,
        /// Shows the setup wizard again; it undoes nothing.
        RunSetupWizard,
        /// Runs the setup checks again.
        RecheckSetup,
        /// Copies the diagnostics bundle, saved under the data directory.
        CopyDiagnosticsBundle,
        /// Opens `config.json` in the system's editor.
        OpenConfigFile,
        /// Opens the target Workspace in the primary Open in target.
        OpenInPrimary,
        /// Opens the target Workspace's Open in menu.
        OpenInMenu,
        /// Copies the target Workspace's folder.
        CopyWorkspacePath,
        /// Clones a repository from GitHub, GitLab or any git address as a Project.
        OpenHostedProject,
        /// Creates a new private repository as a Project.
        QuickStartProject,
    ]
);

/// Shows one Settings pane.
#[derive(Debug, Clone, PartialEq, Eq, gpui::Action)]
#[action(namespace = ensemblr, no_json)]
pub(crate) struct OpenSettingsPane {
    /// The pane.
    pub(crate) pane: SettingsPane,
}

/// Sets `app.appearance.theme`.
#[derive(Debug, Clone, PartialEq, Eq, gpui::Action)]
#[action(namespace = ensemblr, no_json)]
pub(crate) struct SetTheme {
    /// The theme.
    pub(crate) theme: ThemeChoice,
}

/// Opens the target Workspace in one Open in target, by its place in the
/// menu: the menu's items and its keys 1 to 9.
#[derive(Debug, Clone, PartialEq, Eq, gpui::Action)]
#[action(namespace = ensemblr, no_json)]
pub(crate) struct OpenInTarget {
    /// Its place in the menu, from 0.
    pub(crate) index: u8,
}

/// `app.appearance.theme`'s three values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum ThemeChoice {
    /// The system's.
    System,
    /// Light.
    Light,
    /// Dark.
    Dark,
}

impl ThemeChoice {
    /// Every one, in the menu's order.
    #[cfg(test)]
    pub(crate) const ALL: [Self; 3] = [Self::System, Self::Light, Self::Dark];

    /// Its value in `config.json`.
    pub(crate) const fn value(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }
}

/// Phase 15's commands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum SettingsCommand {
    OpenSettings,
    CloseSettings,
    OpenSettingsPane(SettingsPane),
    OpenRepoSettings,
    OpenRepoAutomations,
    ShowPalette,
    RunSetupWizard,
    RecheckSetup,
    CopyDiagnosticsBundle,
    OpenConfigFile,
    SetTheme(ThemeChoice),
    OpenInPrimary,
    OpenInMenu,
    OpenInTarget(u8),
    CopyWorkspacePath,
    OpenHostedProject,
    QuickStartProject,
}

/// A shorthand for this table's ids.
const fn id(command: SettingsCommand) -> CommandId {
    CommandId::Settings(command)
}

/// Returns the entry of `pane`: the palette's "Settings: General" and View ▸
/// Settings; the Integrations pane also has an item of its own in the app
/// menu.
const fn pane(pane: SettingsPane) -> Command {
    let places: &[(MenuPlace, u8)] = if matches!(pane, SettingsPane::Integrations) {
        &[(MenuPlace::View, 8), (MenuPlace::App, 2)]
    } else {
        &[(MenuPlace::View, 8)]
    };
    command(
        id(SettingsCommand::OpenSettingsPane(pane)),
        places,
        Keys::None,
        Scope::App,
    )
}

/// A theme's entry, in View ▸ Appearance.
const fn theme(theme: ThemeChoice) -> Command {
    command(
        id(SettingsCommand::SetTheme(theme)),
        &[(MenuPlace::View, 9)],
        Keys::None,
        Scope::Window,
    )
}

/// The table, in menu order within each place. `OpenInTarget` isn't
/// listed: it is data, one per item of the Open in menu, as the tray's
/// Workspaces are.
pub(crate) const COMMANDS: &[Command] = &[
    command(
        id(SettingsCommand::OpenSettings),
        &[(MenuPlace::App, 1)],
        Keys::Global("secondary-,"),
        Scope::App,
    ),
    command(
        id(SettingsCommand::CloseSettings),
        &[],
        Keys::Context(SETTINGS_CONTEXT, "escape"),
        Scope::Window,
    ),
    command(
        id(SettingsCommand::OpenHostedProject),
        &[(MenuPlace::File, 0)],
        Keys::None,
        Scope::App,
    ),
    command(
        id(SettingsCommand::QuickStartProject),
        &[(MenuPlace::File, 0)],
        Keys::None,
        Scope::App,
    ),
    command(
        id(SettingsCommand::OpenInPrimary),
        &[(MenuPlace::File, 1), (MenuPlace::Workspace, 0)],
        Keys::Global("secondary-o"),
        Scope::Workspace,
    ),
    command(
        id(SettingsCommand::ShowPalette),
        &[(MenuPlace::View, 7)],
        Keys::Global("secondary-k"),
        Scope::Window,
    ),
    pane(SettingsPane::General),
    pane(SettingsPane::Models),
    pane(SettingsPane::Harnesses),
    pane(SettingsPane::Memory),
    pane(SettingsPane::Environment),
    pane(SettingsPane::Git),
    pane(SettingsPane::Appearance),
    pane(SettingsPane::Integrations),
    pane(SettingsPane::Environments),
    pane(SettingsPane::Automations),
    pane(SettingsPane::Diagnostics),
    pane(SettingsPane::Shortcuts),
    pane(SettingsPane::Experimental),
    pane(SettingsPane::About),
    theme(ThemeChoice::System),
    theme(ThemeChoice::Light),
    theme(ThemeChoice::Dark),
    command(
        id(SettingsCommand::RunSetupWizard),
        &[(MenuPlace::Help, 1)],
        Keys::None,
        Scope::Window,
    ),
    command(
        id(SettingsCommand::RecheckSetup),
        &[(MenuPlace::Help, 1)],
        Keys::None,
        Scope::Window,
    ),
    command(
        id(SettingsCommand::CopyDiagnosticsBundle),
        &[(MenuPlace::Help, 2)],
        Keys::None,
        Scope::Window,
    ),
    command(
        id(SettingsCommand::OpenConfigFile),
        &[(MenuPlace::Help, 2)],
        Keys::None,
        Scope::Window,
    ),
    command(
        id(SettingsCommand::OpenInMenu),
        &[(MenuPlace::Workspace, 0)],
        Keys::None,
        Scope::Workspace,
    ),
    command(
        id(SettingsCommand::CopyWorkspacePath),
        &[(MenuPlace::Workspace, 1)],
        Keys::None,
        Scope::Workspace,
    ),
    // Beside Repository Secrets…, in the Workspace menu's Repository ▸.
    command(
        id(SettingsCommand::OpenRepoSettings),
        &[(MenuPlace::Workspace, 2)],
        Keys::None,
        Scope::Workspace,
    ),
    command(
        id(SettingsCommand::OpenRepoAutomations),
        &[(MenuPlace::Workspace, 2)],
        Keys::None,
        Scope::Workspace,
    ),
];

/// Every id this table holds, data ones once per value, for the tests.
#[cfg(test)]
pub(crate) fn every_id() -> Vec<CommandId> {
    let mut ids: Vec<CommandId> = [
        SettingsCommand::OpenSettings,
        SettingsCommand::CloseSettings,
        SettingsCommand::OpenRepoSettings,
        SettingsCommand::OpenRepoAutomations,
        SettingsCommand::ShowPalette,
        SettingsCommand::RunSetupWizard,
        SettingsCommand::RecheckSetup,
        SettingsCommand::CopyDiagnosticsBundle,
        SettingsCommand::OpenConfigFile,
        SettingsCommand::OpenInPrimary,
        SettingsCommand::OpenInMenu,
        SettingsCommand::CopyWorkspacePath,
        SettingsCommand::OpenHostedProject,
        SettingsCommand::QuickStartProject,
    ]
    .map(id)
    .to_vec();
    ids.extend(SettingsPane::YOU.map(|pane| id(SettingsCommand::OpenSettingsPane(pane))));
    ids.extend(ThemeChoice::ALL.map(|theme| id(SettingsCommand::SetTheme(theme))));
    ids
}

/// The command whose action `command` shares: a data command's every
/// value stands for itself once.
#[cfg(test)]
pub(crate) const fn family(command: SettingsCommand) -> SettingsCommand {
    match command {
        SettingsCommand::OpenSettingsPane(_) => {
            SettingsCommand::OpenSettingsPane(SettingsPane::General)
        }
        SettingsCommand::SetTheme(_) => SettingsCommand::SetTheme(ThemeChoice::System),
        SettingsCommand::OpenInTarget(_) => SettingsCommand::OpenInTarget(0),
        command => command,
    }
}

/// Whether `command` can run in `ctx`: one arm per command. App-scope ones
/// are always live, as phase 7's are.
pub(crate) fn availability(command: SettingsCommand, ctx: &Ctx) -> Availability {
    use Availability::{Disabled, Live};
    let window = |live: Availability| {
        if ctx.window_open {
            live
        } else {
            Disabled(DisabledReason::NoWindow)
        }
    };
    let daemon = || {
        if ctx.connected {
            Live
        } else {
            Disabled(DisabledReason::Disconnected)
        }
    };
    let on_target = |needs_daemon: bool| {
        if ctx.selected.is_none() {
            Disabled(DisabledReason::NothingSelected)
        } else if needs_daemon && !ctx.connected {
            Disabled(DisabledReason::Disconnected)
        } else {
            Live
        }
    };
    match command {
        SettingsCommand::OpenSettings
        | SettingsCommand::OpenSettingsPane(_)
        | SettingsCommand::OpenHostedProject
        | SettingsCommand::QuickStartProject => Live,
        SettingsCommand::CloseSettings
        | SettingsCommand::ShowPalette
        | SettingsCommand::OpenConfigFile => window(Live),
        SettingsCommand::RunSetupWizard
        | SettingsCommand::RecheckSetup
        | SettingsCommand::CopyDiagnosticsBundle
        | SettingsCommand::SetTheme(_) => window(daemon()),
        SettingsCommand::OpenInPrimary | SettingsCommand::OpenInTarget(_) => {
            window(on_target(true))
        }
        SettingsCommand::OpenInMenu
        | SettingsCommand::CopyWorkspacePath
        | SettingsCommand::OpenRepoSettings
        | SettingsCommand::OpenRepoAutomations => window(on_target(false)),
    }
}

/// The action `command` dispatches.
pub(crate) fn action(command: SettingsCommand) -> Box<dyn Action> {
    match command {
        SettingsCommand::OpenSettings => Box::new(OpenSettings),
        SettingsCommand::CloseSettings => Box::new(CloseSettings),
        SettingsCommand::OpenSettingsPane(pane) => Box::new(OpenSettingsPane { pane }),
        SettingsCommand::OpenRepoSettings => Box::new(OpenRepoSettings),
        SettingsCommand::OpenRepoAutomations => Box::new(OpenRepoAutomations),
        SettingsCommand::ShowPalette => Box::new(ShowPalette),
        SettingsCommand::RunSetupWizard => Box::new(RunSetupWizard),
        SettingsCommand::RecheckSetup => Box::new(RecheckSetup),
        SettingsCommand::CopyDiagnosticsBundle => Box::new(CopyDiagnosticsBundle),
        SettingsCommand::OpenConfigFile => Box::new(OpenConfigFile),
        SettingsCommand::SetTheme(theme) => Box::new(SetTheme { theme }),
        SettingsCommand::OpenInPrimary => Box::new(OpenInPrimary),
        SettingsCommand::OpenInMenu => Box::new(OpenInMenu),
        SettingsCommand::OpenInTarget(index) => Box::new(OpenInTarget { index }),
        SettingsCommand::CopyWorkspacePath => Box::new(CopyWorkspacePath),
        SettingsCommand::OpenHostedProject => Box::new(OpenHostedProject),
        SettingsCommand::QuickStartProject => Box::new(QuickStartProject),
    }
}

/// Returns `root` with this table's Window- and Workspace-scope handlers,
/// which act on `app` and `layout` where `ctx` says they are live.
pub(crate) fn attach(root: Div, ctx: &Ctx, app: &Entity<AppState>, layout: &Entity<Layout>) -> Div {
    let root = shell::attach(root, ctx, app);
    tools::attach(root, ctx, app, layout)
}

/// Registers this table's App-scope handlers.
pub(crate) fn app_actions(app: &Entity<AppState>, cx: &mut App) {
    shell::app_actions(app, cx);
    tools::app_actions(app, cx);
}

/// Runs `command`, a Workspace-scope one of this table, on `workspace`, from
/// its row or card menu in `window`, over `app` through `cx`.
pub(crate) fn run(
    command: SettingsCommand,
    app: &Entity<AppState>,
    workspace: WorkspaceId,
    window: &mut Window,
    cx: &mut App,
) {
    match command {
        SettingsCommand::OpenRepoSettings => {
            open_repo(app, workspace, SettingsPane::RepoEnvironment, cx);
        }
        SettingsCommand::OpenRepoAutomations => {
            open_repo(app, workspace, SettingsPane::RepoAutomations, cx);
        }
        _ => tools::run(command, app, workspace, window, cx),
    }
}
