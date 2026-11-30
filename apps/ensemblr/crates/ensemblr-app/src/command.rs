//! The command table (phase 7, spec item 2; ADR 0116): every command the
//! app has, once, with its menu places, its keys and its scope. The macOS
//! menu bar, the Linux title-band menu, the row and card menus, the tray
//! and, from phase 15, the palette are all built from [`all`], and every
//! key is bound from it (Builder B).
//!
//! - An item whose command has no handler where it is shown is disabled,
//!   never hidden and never dead: [`availability`] says which, and
//!   [`handlers::on`] attaches a handler exactly when it is
//!   [`Availability::Live`], so GPUI's `is_action_available`, which AppKit
//!   asks for every menu item, agrees with it.
//! - A later phase's commands keep a table of their own, registered in
//!   `TABLES` after phase 7's [`COMMANDS`] and read through [`all`]
//!   (phase 9's `terminals`, phase 10's `review`, phase 15's `settings`,
//!   phase 8's `chat`, phase 11's `agent`).
//! - A command gets a chord in a menu only when that chord means one
//!   thing app-wide ([`Keys::Global`]): AppKit claims a menu item's key
//!   equivalent before the view sees the key (Ensemblr 0.2 ADR 0046). A
//!   chord that means something only in one key context, the Board's
//!   arrows say, is [`Keys::Context`] and shows in no menu.
//! - Every command shows in a menu and so in the palette, but a binding: a
//!   context key with no menu place ([`Command::is_binding`]), which the
//!   shortcut reference alone lists (phase 15).

pub(crate) mod activity;
pub(crate) mod agent;
mod availability;
mod busy;
pub(crate) mod chat;
pub(crate) mod cutover;
pub(crate) mod environments;
pub(crate) mod failures;
pub(crate) mod fixes;
pub(crate) mod handlers;
pub(crate) mod integrations;
pub(crate) mod keys;
pub(crate) mod menus;
pub(crate) mod review;
pub(crate) mod settings;
mod shell;
pub(crate) mod terminals;
pub(crate) mod updates;
pub(crate) mod worktrees;

pub(crate) use availability::{Availability, DisabledReason};

use std::collections::BTreeMap;

use ensemblr_core::{BoardColumn, WorkspaceId};
use gpui::{Action, App, actions};

use crate::model::agent::AgentCtx;
use crate::model::chat::ChatCtx;
use crate::model::integrations::IntegrationsCtx;
use crate::model::work_state::Busy;
use crate::model::{Connection, View};
use crate::state::app::AppState;
use crate::state::layout::SavedLayout;

actions!(
    ensemblr,
    [
        /// Creates a Workspace from the selected Project's default branch
        /// (phase 7 Q4).
        NewWorkspace,
        /// Opens Create from… on the selected Project: a Workspace from a
        /// pull request, a branch or an issue.
        CreateWorkspaceFrom,
        /// Opens a git checkout as a Project.
        OpenProject,
        /// Shows the Board.
        ShowBoard,
        /// Shows archived Workspaces.
        ShowHistory,
        /// Selects the Workspace that has waited longest for the user.
        JumpToNeedsYou,
        /// Selects the next Workspace in the sidebar.
        NextWorkspace,
        /// Selects the previous Workspace in the sidebar.
        PreviousWorkspace,
        /// Moves the selected Workspace down in its Project.
        MoveWorkspaceDown,
        /// Moves the selected Workspace up in its Project.
        MoveWorkspaceUp,
        /// Shows or hides the sidebar.
        ToggleSidebar,
        /// Shows or hides the right panel.
        ToggleRightPanel,
        /// Opens or closes the dock.
        ToggleDock,
        /// Focuses the sidebar's filter.
        SearchWorkspaces,
        /// Pins or unpins the selected Workspace.
        PinWorkspace,
        /// Renames the selected Workspace.
        RenameWorkspace,
        /// Opens the picker of the selected Workspace's Base branch.
        ChangeBaseBranch,
        /// Archives the selected Workspace, after asking.
        ArchiveWorkspace,
        /// Puts an archived Workspace's worktree back: History's rows.
        RestoreWorkspace,
        /// Deletes an archived Workspace for good, after asking.
        DeleteWorkspace,
        /// Copies the selected Workspace's branch name.
        CopyBranchName,
        /// Opens the selected card or row.
        OpenWorkspace,
        /// Moves the Board's selection one column left.
        SelectLeft,
        /// Moves the Board's selection one column right.
        SelectRight,
        /// Moves the Board's selection up its column.
        SelectUp,
        /// Moves the Board's selection down its column.
        SelectDown,
        /// Moves the selected card one column left.
        MoveCardLeft,
        /// Moves the selected card one column right.
        MoveCardRight,
        /// Moves the selected card up its column.
        MoveCardUp,
        /// Moves the selected card down its column.
        MoveCardDown,
        /// Opens the selected card's menu.
        CardMenu,
        /// Moves focus to the next region (F6).
        NextRegion,
        /// Moves focus to the previous region.
        PreviousRegion,
        /// Closes the nearest layer: a drag, a menu, a dialog, a field.
        Dismiss,
        /// Shows the Main window.
        ShowMainWindow,
        /// Turns opening at login on or off.
        OpenAtLogin,
        /// Shows what Ensemblr is.
        About,
        /// Hides the app (macOS).
        HideApp,
        /// Hides the other apps (macOS).
        HideOthers,
        /// Shows every app (macOS).
        ShowAll,
        /// Quits the app; the daemon and its agents keep running (ADR
        /// 0105; phase 7 Q2).
        Quit,
        /// Stops every agent and the daemon, after asking, then quits.
        StopAllAndQuit,
        /// Closes the window; the app stays in the tray.
        CloseWindow,
        /// Minimizes the window.
        Minimize,
        /// Zooms the window.
        Zoom,
        /// Shows the keyboard shortcuts.
        ShowShortcuts,
        /// Connects to the daemon again now, rather than at the next try.
        Retry,
    ]
);

/// Moves the selected card, or the one the menu is for, to a column.
#[derive(Debug, Clone, PartialEq, Eq, gpui::Action)]
#[action(namespace = ensemblr, no_json)]
pub(crate) struct MoveToColumn {
    /// The card; `None` for the selected one.
    pub(crate) workspace: Option<WorkspaceId>,
    /// The column.
    pub(crate) column: BoardColumn,
}

/// Opens one Workspace: the tray's and a notification's items.
#[derive(Debug, Clone, PartialEq, Eq, gpui::Action)]
#[action(namespace = ensemblr, no_json)]
pub(crate) struct OpenWorkspaceById {
    /// The Workspace.
    pub(crate) workspace: WorkspaceId,
}

/// Every command, by the name its strings and tests use: one per action,
/// so an exhaustive match on it covers the table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum CommandId {
    NewWorkspace,
    CreateWorkspaceFrom,
    OpenProject,
    ShowBoard,
    ShowHistory,
    JumpToNeedsYou,
    NextWorkspace,
    PreviousWorkspace,
    MoveWorkspaceDown,
    MoveWorkspaceUp,
    ToggleSidebar,
    ToggleRightPanel,
    ToggleDock,
    SearchWorkspaces,
    PinWorkspace,
    RenameWorkspace,
    ChangeBaseBranch,
    ArchiveWorkspace,
    RestoreWorkspace,
    DeleteWorkspace,
    CopyBranchName,
    OpenWorkspace,
    SelectLeft,
    SelectRight,
    SelectUp,
    SelectDown,
    MoveCardLeft,
    MoveCardRight,
    MoveCardUp,
    MoveCardDown,
    CardMenu,
    MoveToColumn(BoardColumn),
    OpenWorkspaceById(WorkspaceId),
    NextRegion,
    PreviousRegion,
    Dismiss,
    ShowMainWindow,
    OpenAtLogin,
    About,
    HideApp,
    HideOthers,
    ShowAll,
    Quit,
    StopAllAndQuit,
    CloseWindow,
    Minimize,
    Zoom,
    ShowShortcuts,
    Retry,
    /// The dock's, the terminals' and the run scripts' (phase 9).
    Terminal(terminals::TerminalCommand),
    /// Phase 10's: review, diff and pull requests (`review`).
    Review(review::ReviewCommand),
    /// Phase 15's: Settings, the palette, setup, Open in and the rest.
    Settings(settings::SettingsCommand),
    /// The chat tabs' commands (phase 8, `command::chat`).
    ChatTab(chat::ChatTabCommand),
    /// Phase 11's: Plan Mode, AFK, the plan's review, checkpoints, folders,
    /// linked directories, the compute queue (`command::agent`).
    Agent(agent::AgentCommand),
    /// Phase 14's: Linear, Infisical, Secrets and the Backlog's Tracker
    /// issues (`command::integrations`).
    Integrations(integrations::IntegrationsCommand),
    /// Phase 17's legacy Release cutover (`command::cutover`).
    Cutover(cutover::CutoverCommand),
    /// Installs the update ready on this Machine.
    RestartToUpdate,
    /// Phase 19's: the app's Environments (`command::environments`).
    Environment(environments::EnvironmentCommand),
    /// Phase 20's: ending an Install or a Sign-in.
    Fixes(fixes::FixCommand),
    /// Phase 21's: Child worktrees (`command::worktrees`).
    Worktree(worktrees::WorktreeCommand),
    /// Activity commands for the focused Session.
    Activity(activity::ActivityCommand),
    /// Failure commands for the focused Session.
    Failure(failures::FailureCommand),
}

/// Where a command shows in a menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum MenuPlace {
    /// The app menu (macOS), or the Linux menu's first group.
    App,
    /// File.
    File,
    /// Edit, after the text fields' own items (phase 8).
    Edit,
    /// View.
    View,
    /// Window.
    Window,
    /// Help.
    Help,
    /// A Workspace row's and a card's context menu.
    Workspace,
    /// An archived Workspace's row in History.
    Archived,
    /// The tray's menu.
    Tray,
    /// A terminal's context menu (phase 9).
    Terminal,
    /// The right panel's and the code surface's own menus (phase 10).
    Review(review::ReviewPlace),
}

/// A command's keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Keys {
    /// None.
    None,
    /// A chord bound with no key context: it means this everywhere, and
    /// menus show it.
    Global(&'static str),
    /// A chord bound in one key context only (its first field, a GPUI
    /// `key_context`), which no menu shows.
    Context(&'static str, &'static str),
    /// A chord with no key context that differs by platform, where one
    /// chord would collide on the other (phase 15: ⌃O on macOS is Alt+O on
    /// Linux, whose Ctrl+O is ⌘O's).
    Platform {
        /// macOS's.
        mac: &'static str,
        /// Linux's.
        linux: &'static str,
    },
}

impl Keys {
    /// The chord this platform binds with no key context, if any.
    pub(crate) const fn global(self) -> Option<&'static str> {
        match self {
            Self::Global(chord) => Some(chord),
            Self::Platform { mac, linux } => Some(if cfg!(target_os = "macos") {
                mac
            } else {
                linux
            }),
            Self::None | Self::Context(..) => None,
        }
    }

    /// The chord this platform binds, in its key context or none: what a
    /// control's tooltip names when the keys work where it is.
    pub(crate) const fn any(self) -> Option<&'static str> {
        match self {
            Self::Context(_, chord) => Some(chord),
            keys => keys.global(),
        }
    }
}

/// Where a command's handler lives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Scope {
    /// The app's: a global `cx.on_action`, run in `cx.defer`, available
    /// with no window.
    App,
    /// The Main window's: on its root element.
    Window,
    /// One Workspace's, from its row or card menu, or the selection.
    Workspace,
}

/// One command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Command {
    /// Which.
    pub(crate) id: CommandId,
    /// The menus it shows in, each with the group it sits in there,
    /// separated from the next group by a line.
    pub(crate) places: &'static [(MenuPlace, u8)],
    /// Its keys.
    pub(crate) keys: Keys,
    /// Where its handler lives.
    pub(crate) scope: Scope,
}

impl Command {
    /// A binding: a context key with no menu place, which the shortcut
    /// reference lists and the palette doesn't. Every other command has a
    /// menu place.
    pub(crate) const fn is_binding(&self) -> bool {
        self.places.is_empty() && matches!(self.keys, Keys::Context(..))
    }
}

/// The Main window's root key context: a chord bound in it works anywhere
/// in the window, yet a field or a menu inside binds the same key first
/// (the shell's Escape).
pub(crate) const WINDOW_CONTEXT: &str = "EnsemblrWindow";

/// The Board's key context.
pub(crate) const BOARD_CONTEXT: &str = "Board";

/// The sidebar's list's key context.
pub(crate) const SIDEBAR_CONTEXT: &str = "Sidebar";

/// A shorthand for the table's entries.
const fn command(
    id: CommandId,
    places: &'static [(MenuPlace, u8)],
    keys: Keys,
    scope: Scope,
) -> Command {
    Command {
        id,
        places,
        keys,
        scope,
    }
}

/// Phase 7's table, in menu order within each place.
///
/// `OpenWorkspaceById` isn't listed: it is data, one per item of the menu
/// that offers it (the tray's), and has no label of its own to show.
pub(crate) const COMMANDS: &[Command] = &[
    // The app menu (macOS); the Linux menu's first group.
    command(
        CommandId::About,
        &[(MenuPlace::App, 0)],
        Keys::None,
        Scope::App,
    ),
    command(
        CommandId::OpenAtLogin,
        &[(MenuPlace::App, 1)],
        Keys::None,
        Scope::App,
    ),
    command(
        CommandId::HideApp,
        &[(MenuPlace::App, 3)],
        Keys::Global("cmd-h"),
        Scope::App,
    ),
    command(
        CommandId::HideOthers,
        &[(MenuPlace::App, 3)],
        Keys::Global("alt-cmd-h"),
        Scope::App,
    ),
    command(
        CommandId::ShowAll,
        &[(MenuPlace::App, 3)],
        Keys::None,
        Scope::App,
    ),
    command(
        CommandId::Quit,
        &[(MenuPlace::App, 4), (MenuPlace::Tray, 2)],
        Keys::Global("secondary-q"),
        Scope::App,
    ),
    command(
        CommandId::StopAllAndQuit,
        &[(MenuPlace::App, 4), (MenuPlace::Tray, 2)],
        Keys::None,
        Scope::App,
    ),
    command(
        CommandId::ShowMainWindow,
        &[(MenuPlace::Tray, 0)],
        Keys::None,
        Scope::App,
    ),
    // File.
    command(
        CommandId::NewWorkspace,
        &[(MenuPlace::File, 0)],
        Keys::Global("secondary-n"),
        Scope::App,
    ),
    command(
        CommandId::CreateWorkspaceFrom,
        &[(MenuPlace::File, 0)],
        Keys::Global("secondary-shift-n"),
        Scope::App,
    ),
    // ⌘O is Open in's (phase 15 Q3).
    command(
        CommandId::OpenProject,
        &[(MenuPlace::File, 0)],
        Keys::None,
        Scope::App,
    ),
    command(
        CommandId::Retry,
        &[(MenuPlace::File, 1)],
        Keys::None,
        Scope::Window,
    ),
    // ⌘W closes a chat tab (phase 8 Q5); Close Window ends File.
    command(
        CommandId::CloseWindow,
        &[(MenuPlace::File, 9)],
        Keys::Global("secondary-shift-w"),
        Scope::Window,
    ),
    // View.
    command(
        CommandId::ShowBoard,
        &[(MenuPlace::View, 0)],
        Keys::None,
        Scope::Window,
    ),
    command(
        CommandId::ShowHistory,
        &[(MenuPlace::View, 0)],
        Keys::None,
        Scope::Window,
    ),
    command(
        CommandId::ToggleSidebar,
        &[(MenuPlace::View, 1)],
        Keys::Global("secondary-b"),
        Scope::Window,
    ),
    command(
        CommandId::ToggleRightPanel,
        &[(MenuPlace::View, 1)],
        Keys::Global("alt-secondary-b"),
        Scope::Window,
    ),
    // ⌘⌥J, as guide 13 has it (phase 15 Q6).
    command(
        CommandId::ToggleDock,
        &[(MenuPlace::View, 1)],
        Keys::Global("alt-secondary-j"),
        Scope::Window,
    ),
    command(
        CommandId::NextWorkspace,
        &[(MenuPlace::View, 2)],
        Keys::Global("alt-secondary-down"),
        Scope::Window,
    ),
    command(
        CommandId::PreviousWorkspace,
        &[(MenuPlace::View, 2)],
        Keys::Global("alt-secondary-up"),
        Scope::Window,
    ),
    command(
        CommandId::JumpToNeedsYou,
        &[(MenuPlace::View, 2)],
        Keys::Global("secondary-j"),
        Scope::Window,
    ),
    command(
        CommandId::SearchWorkspaces,
        &[(MenuPlace::View, 2)],
        Keys::None,
        Scope::Window,
    ),
    command(
        CommandId::MoveWorkspaceUp,
        &[],
        Keys::Context(SIDEBAR_CONTEXT, "alt-up"),
        Scope::Workspace,
    ),
    command(
        CommandId::MoveWorkspaceDown,
        &[],
        Keys::Context(SIDEBAR_CONTEXT, "alt-down"),
        Scope::Workspace,
    ),
    // Window.
    command(
        CommandId::Minimize,
        &[(MenuPlace::Window, 0)],
        Keys::Global("cmd-m"),
        Scope::Window,
    ),
    command(
        CommandId::Zoom,
        &[(MenuPlace::Window, 0)],
        Keys::None,
        Scope::Window,
    ),
    command(
        CommandId::NextRegion,
        &[(MenuPlace::Window, 1)],
        Keys::Global("f6"),
        Scope::Window,
    ),
    command(
        CommandId::PreviousRegion,
        &[(MenuPlace::Window, 1)],
        Keys::Global("shift-f6"),
        Scope::Window,
    ),
    command(
        CommandId::Dismiss,
        &[],
        Keys::Context(WINDOW_CONTEXT, "escape"),
        Scope::Window,
    ),
    // Help.
    command(
        CommandId::ShowShortcuts,
        &[(MenuPlace::Help, 0)],
        Keys::Global("secondary-/"),
        Scope::Window,
    ),
    // A Workspace's row and card menu.
    command(
        CommandId::OpenWorkspace,
        &[(MenuPlace::Workspace, 0)],
        Keys::Context(BOARD_CONTEXT, "enter"),
        Scope::Workspace,
    ),
    command(
        CommandId::PinWorkspace,
        &[(MenuPlace::Workspace, 1)],
        Keys::None,
        Scope::Workspace,
    ),
    command(
        CommandId::RenameWorkspace,
        &[(MenuPlace::Workspace, 1)],
        Keys::None,
        Scope::Workspace,
    ),
    command(
        CommandId::ChangeBaseBranch,
        &[(MenuPlace::Workspace, 1)],
        Keys::None,
        Scope::Workspace,
    ),
    command(
        CommandId::CopyBranchName,
        &[(MenuPlace::Workspace, 1)],
        Keys::None,
        Scope::Workspace,
    ),
    command(
        CommandId::MoveToColumn(BoardColumn::Backlog),
        &[(MenuPlace::Workspace, 2)],
        Keys::None,
        Scope::Workspace,
    ),
    command(
        CommandId::MoveToColumn(BoardColumn::InProgress),
        &[(MenuPlace::Workspace, 2)],
        Keys::None,
        Scope::Workspace,
    ),
    command(
        CommandId::MoveToColumn(BoardColumn::InReview),
        &[(MenuPlace::Workspace, 2)],
        Keys::None,
        Scope::Workspace,
    ),
    command(
        CommandId::MoveToColumn(BoardColumn::Done),
        &[(MenuPlace::Workspace, 2)],
        Keys::None,
        Scope::Workspace,
    ),
    command(
        CommandId::MoveToColumn(BoardColumn::Canceled),
        &[(MenuPlace::Workspace, 2)],
        Keys::None,
        Scope::Workspace,
    ),
    command(
        CommandId::ArchiveWorkspace,
        &[(MenuPlace::Workspace, 3)],
        Keys::None,
        Scope::Workspace,
    ),
    // An archived Workspace's row.
    command(
        CommandId::RestoreWorkspace,
        &[(MenuPlace::Archived, 0)],
        Keys::None,
        Scope::Workspace,
    ),
    command(
        CommandId::DeleteWorkspace,
        &[(MenuPlace::Archived, 0)],
        Keys::None,
        Scope::Workspace,
    ),
    // The Board's keys.
    command(
        CommandId::SelectLeft,
        &[],
        Keys::Context(BOARD_CONTEXT, "left"),
        Scope::Window,
    ),
    command(
        CommandId::SelectRight,
        &[],
        Keys::Context(BOARD_CONTEXT, "right"),
        Scope::Window,
    ),
    command(
        CommandId::SelectUp,
        &[],
        Keys::Context(BOARD_CONTEXT, "up"),
        Scope::Window,
    ),
    command(
        CommandId::SelectDown,
        &[],
        Keys::Context(BOARD_CONTEXT, "down"),
        Scope::Window,
    ),
    command(
        CommandId::MoveCardLeft,
        &[],
        Keys::Context(BOARD_CONTEXT, "alt-left"),
        Scope::Workspace,
    ),
    command(
        CommandId::MoveCardRight,
        &[],
        Keys::Context(BOARD_CONTEXT, "alt-right"),
        Scope::Workspace,
    ),
    command(
        CommandId::MoveCardUp,
        &[],
        Keys::Context(BOARD_CONTEXT, "alt-up"),
        Scope::Workspace,
    ),
    command(
        CommandId::MoveCardDown,
        &[],
        Keys::Context(BOARD_CONTEXT, "alt-down"),
        Scope::Workspace,
    ),
    command(
        CommandId::CardMenu,
        &[],
        Keys::Context(BOARD_CONTEXT, "shift-f10"),
        Scope::Workspace,
    ),
];

/// Every table: phase 7's, then each later phase's own, each in its own
/// file. One line registers one.
const TABLES: &[&[Command]] = &[
    COMMANDS,
    terminals::COMMANDS,
    review::COMMANDS,
    settings::COMMANDS,
    chat::COMMANDS,
    agent::COMMANDS,
    integrations::COMMANDS,
    cutover::COMMANDS,
    environments::COMMANDS,
    fixes::COMMANDS,
    worktrees::COMMANDS,
    activity::COMMANDS,
    failures::COMMANDS,
    updates::COMMANDS,
];

/// Every command of every table, in table order. Menus, keys, the palette
/// and the tests read the commands through this, never one table alone.
pub(crate) fn all() -> impl Iterator<Item = &'static Command> + Clone {
    TABLES.iter().flat_map(|table| table.iter())
}

/// `id`'s entry in the table.
pub(crate) fn find(id: CommandId) -> Option<&'static Command> {
    all().find(|command| command.id == id)
}

/// What a command's availability depends on, as plain data.
#[derive(Debug, Clone, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "plain facts, one for each command's availability"
)]
pub(crate) struct Ctx {
    /// The Main window is open.
    pub(crate) window_open: bool,
    /// The app is connected to the daemon.
    pub(crate) connected: bool,
    /// The selected Workspace.
    pub(crate) selected: Option<WorkspaceId>,
    /// What the centre shows.
    pub(crate) view: View,
    /// How many Sessions run.
    pub(crate) sessions_running: u32,
    /// How many Workspaces wait for the user.
    pub(crate) needs_you: u32,
    /// The sidebar shows.
    pub(crate) sidebar: bool,
    /// What the terminal commands depend on (phase 9).
    pub(crate) terminals: terminals::TerminalCtx,
    /// What phase 10's commands depend on.
    pub(crate) review: review::Facts,
    /// The selected Workspace's chat tabs (phase 8).
    pub(crate) chat: ChatCtx,
    /// The open tab's plan and the Workspace's turns (phase 11).
    pub(crate) agent: AgentCtx,
    /// What phase 14's commands depend on.
    pub(crate) integrations: IntegrationsCtx,
    /// The Workspaces being archived, restored, deleted or made: what acts
    /// on one waits (`busy`).
    pub(crate) busy: BTreeMap<WorkspaceId, Busy>,
    /// What phase 19's commands depend on.
    pub(crate) environments: environments::EnvironmentFacts,
    /// An Install or a Sign-in goes on (phase 20).
    pub(crate) setup_runs: bool,
    /// How many live Child worktrees the selected Workspace has (phase 21).
    pub(crate) live_children: u32,
    /// The focused Session's live activity.
    pub(crate) activity: activity::Facts,
    /// What the focused Session lets its failure commands do.
    pub(crate) failures: failures::Facts,
    /// Whether the local update can currently be requested.
    pub(crate) update_ready: bool,
    /// The local ready update has an action or approval in progress.
    pub(crate) update_busy: bool,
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
            ..Self::with_integrations(app, layout, window_open, IntegrationsCtx::of(app, cx))
        }
    }

    /// A context for pure model tests that have no GPUI entity graph.
    #[cfg(test)]
    pub(crate) fn for_model_test(app: &AppState, layout: &SavedLayout, window_open: bool) -> Self {
        Self::with_integrations(app, layout, window_open, IntegrationsCtx::default())
    }

    fn with_integrations(
        app: &AppState,
        layout: &SavedLayout,
        window_open: bool,
        integrations: IntegrationsCtx,
    ) -> Self {
        let store = app.store();
        let chat = ChatCtx::of(store, app.chat(), app.selected());
        Self {
            window_open,
            connected: app.connection() == Connection::Ready,
            selected: app.target(),
            view: app.view(),
            sessions_running: store.running_sessions(),
            needs_you: store.needs_you(),
            sidebar: layout.open.sidebar,
            terminals: terminals::TerminalCtx::of(app, layout),
            review: review::Facts::of(app),
            agent: AgentCtx::of(store, &chat, app.selected()),
            integrations,
            chat,
            busy: app.busy_workspaces(),
            environments: environments::EnvironmentFacts::of(app),
            setup_runs: false,
            activity: activity::Facts::default(),
            failures: failures::Facts::default(),
            update_ready: false,
            update_busy: false,
            live_children: app
                .target()
                .and_then(|workspace| store.workspace(workspace))
                .map_or(0, |summary| {
                    let live = summary
                        .children
                        .iter()
                        .filter(|child| child.state == ensemblr_core::WorktreeState::Live);
                    u32::try_from(live.count()).unwrap_or(u32::MAX)
                }),
        }
    }

    /// The context of one Workspace's menu: as `self`, with `workspace`
    /// the one commands act on.
    pub(crate) fn for_workspace(&self, workspace: WorkspaceId) -> Self {
        Self {
            selected: Some(workspace),
            ..self.clone()
        }
    }
}

/// Whether `id` can run in `ctx`: one arm per command.
///
/// An App-scope command is always live: its handler is global, so GPUI
/// offers it with no window and whatever the state; run where it can't do
/// its work, it says why.
pub(crate) fn availability(id: CommandId, ctx: &Ctx) -> Availability {
    if let Some(waits) = busy::waits(id, ctx) {
        return waits;
    }
    match id {
        CommandId::Terminal(command) => terminals::availability(command, ctx),
        CommandId::Review(command) => review::availability(command, ctx),
        CommandId::Settings(command) => settings::availability(command, ctx),
        CommandId::ChatTab(id) => chat::availability(id, ctx),
        CommandId::Agent(id) => agent::availability(id, ctx),
        CommandId::Integrations(id) => integrations::availability(id, ctx),
        CommandId::Cutover(id) => cutover::availability(id, ctx),
        CommandId::RestartToUpdate => updates::availability(ctx),
        CommandId::Environment(id) => environments::availability(id, ctx),
        CommandId::Fixes(id) => fixes::availability(id, ctx),
        CommandId::Worktree(id) => worktrees::availability(id, ctx),
        CommandId::Activity(id) => activity::availability(id, ctx),
        CommandId::Failure(id) => failures::availability(id, ctx),
        id => shell::availability(id, ctx),
    }
}

/// Builds one unit action.
type Build = fn() -> Box<dyn Action>;

/// Each command's unit action, built when asked for. A test holds that
/// every command but the two data ones is here.
const UNIT_ACTIONS: [(CommandId, Build); 47] = [
    (CommandId::NewWorkspace, || Box::new(NewWorkspace)),
    (CommandId::CreateWorkspaceFrom, || {
        Box::new(CreateWorkspaceFrom)
    }),
    (CommandId::OpenProject, || Box::new(OpenProject)),
    (CommandId::ShowBoard, || Box::new(ShowBoard)),
    (CommandId::ShowHistory, || Box::new(ShowHistory)),
    (CommandId::JumpToNeedsYou, || Box::new(JumpToNeedsYou)),
    (CommandId::NextWorkspace, || Box::new(NextWorkspace)),
    (CommandId::PreviousWorkspace, || Box::new(PreviousWorkspace)),
    (CommandId::MoveWorkspaceDown, || Box::new(MoveWorkspaceDown)),
    (CommandId::MoveWorkspaceUp, || Box::new(MoveWorkspaceUp)),
    (CommandId::ToggleSidebar, || Box::new(ToggleSidebar)),
    (CommandId::ToggleRightPanel, || Box::new(ToggleRightPanel)),
    (CommandId::ToggleDock, || Box::new(ToggleDock)),
    (CommandId::SearchWorkspaces, || Box::new(SearchWorkspaces)),
    (CommandId::PinWorkspace, || Box::new(PinWorkspace)),
    (CommandId::RenameWorkspace, || Box::new(RenameWorkspace)),
    (CommandId::ChangeBaseBranch, || Box::new(ChangeBaseBranch)),
    (CommandId::ArchiveWorkspace, || Box::new(ArchiveWorkspace)),
    (CommandId::RestoreWorkspace, || Box::new(RestoreWorkspace)),
    (CommandId::DeleteWorkspace, || Box::new(DeleteWorkspace)),
    (CommandId::CopyBranchName, || Box::new(CopyBranchName)),
    (CommandId::OpenWorkspace, || Box::new(OpenWorkspace)),
    (CommandId::SelectLeft, || Box::new(SelectLeft)),
    (CommandId::SelectRight, || Box::new(SelectRight)),
    (CommandId::SelectUp, || Box::new(SelectUp)),
    (CommandId::SelectDown, || Box::new(SelectDown)),
    (CommandId::MoveCardLeft, || Box::new(MoveCardLeft)),
    (CommandId::MoveCardRight, || Box::new(MoveCardRight)),
    (CommandId::MoveCardUp, || Box::new(MoveCardUp)),
    (CommandId::MoveCardDown, || Box::new(MoveCardDown)),
    (CommandId::CardMenu, || Box::new(CardMenu)),
    (CommandId::NextRegion, || Box::new(NextRegion)),
    (CommandId::PreviousRegion, || Box::new(PreviousRegion)),
    (CommandId::Dismiss, || Box::new(Dismiss)),
    (CommandId::ShowMainWindow, || Box::new(ShowMainWindow)),
    (CommandId::OpenAtLogin, || Box::new(OpenAtLogin)),
    (CommandId::About, || Box::new(About)),
    (CommandId::HideApp, || Box::new(HideApp)),
    (CommandId::HideOthers, || Box::new(HideOthers)),
    (CommandId::ShowAll, || Box::new(ShowAll)),
    (CommandId::Quit, || Box::new(Quit)),
    (CommandId::StopAllAndQuit, || Box::new(StopAllAndQuit)),
    (CommandId::CloseWindow, || Box::new(CloseWindow)),
    (CommandId::Minimize, || Box::new(Minimize)),
    (CommandId::Zoom, || Box::new(Zoom)),
    (CommandId::ShowShortcuts, || Box::new(ShowShortcuts)),
    (CommandId::Retry, || Box::new(Retry)),
];

/// The action `id` dispatches.
pub(crate) fn action(id: CommandId) -> Box<dyn Action> {
    match id {
        CommandId::MoveToColumn(column) => Box::new(MoveToColumn {
            workspace: None,
            column,
        }),
        CommandId::OpenWorkspaceById(workspace) => Box::new(OpenWorkspaceById { workspace }),
        CommandId::Terminal(command) => terminals::action(command),
        CommandId::Review(command) => review::action(command),
        CommandId::Settings(command) => settings::action(command),
        CommandId::ChatTab(id) => chat::action(id),
        CommandId::Agent(id) => agent::action(id),
        CommandId::Integrations(id) => integrations::action(id),
        CommandId::Cutover(id) => cutover::action(id),
        CommandId::RestartToUpdate => Box::new(updates::RestartToUpdate),
        CommandId::Environment(id) => environments::action(id),
        CommandId::Fixes(id) => fixes::action(id),
        CommandId::Worktree(id) => worktrees::action(id),
        CommandId::Activity(id) => activity::action(id),
        CommandId::Failure(id) => failures::action(id),
        id => UNIT_ACTIONS
            .iter()
            .find(|(listed, _)| *listed == id)
            .map_or_else(
                || {
                    tracing::error!(?id, "a command with no action");
                    Box::new(gpui::NoAction) as Box<dyn Action>
                },
                |(_, build)| build(),
            ),
    }
}

#[cfg(test)]
pub(crate) mod tests;
