//! The command table (phase 7, spec item 2; ADR 0116): every command the
//! app has, once, with its menu places, its keys and its scope. The macOS
//! menu bar, the Linux title-band menu, the row and card menus, the tray
//! and, from phase 15, the palette are all built from [`COMMANDS`], and
//! every key is bound from it (Builder B).
//!
//! - An item whose command has no handler where it is shown is disabled,
//!   never hidden and never dead: [`availability`] says which, and
//!   [`handlers::on`] attaches a handler exactly when it is
//!   [`Availability::Live`], so GPUI's `is_action_available`, which AppKit
//!   asks for every menu item, agrees with it.
//! - A command gets a chord in a menu only when that chord means one
//!   thing app-wide ([`Keys::Global`]): AppKit claims a menu item's key
//!   equivalent before the view sees the key (Ensemblr 0.2 ADR 0046). A
//!   chord that means something only in one key context, the Board's
//!   arrows say, is [`Keys::Context`] and shows in no menu.

pub(crate) mod handlers;
pub(crate) mod keys;
pub(crate) mod menus;

use ensemblr_core::{BoardColumn, WorkspaceId};
use gpui::{Action, actions};

use crate::model::View;
use crate::state::app::AppState;
use crate::state::layout::SavedLayout;

actions!(
    ensemblr,
    [
        /// Creates a Workspace from the selected Project's default branch
        /// (phase 7 Q4).
        NewWorkspace,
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
        /// Archives the selected Workspace, after asking.
        ArchiveWorkspace,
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
    ArchiveWorkspace,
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
}

/// Where a command shows in a menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum MenuPlace {
    /// The app menu (macOS), or the Linux menu's first group.
    App,
    /// File.
    File,
    /// Edit.
    Edit,
    /// View.
    View,
    /// Window.
    Window,
    /// Help.
    Help,
    /// A Workspace row's and a card's context menu.
    Workspace,
    /// The tray's menu.
    Tray,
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

/// The table, in menu order within each place.
///
/// Phase 7 step 0 leaves it empty; Builder B writes it.
pub(crate) const COMMANDS: &[Command] = &[];

/// What a command's availability depends on, as plain data.
#[derive(Debug, Clone, PartialEq, Eq)]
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
}

impl Ctx {
    /// The context `app` and `layout` make, with the Main window open or
    /// not.
    #[expect(clippy::unimplemented, reason = "phase 7 step 0: Builder B implements")]
    pub(crate) fn of(app: &AppState, layout: &SavedLayout, window_open: bool) -> Self {
        let _ = (app, layout, window_open);
        unimplemented!("phase 7, Builder B")
    }
}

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
    /// It arrives with a later phase (the right panel in 10, the dock in
    /// 9).
    NotYet,
    /// No Workspace waits for the user.
    NothingWaits,
    /// Nothing runs.
    NothingRuns,
}

/// Whether `id` can run in `ctx`: one arm per command.
#[expect(clippy::unimplemented, reason = "phase 7 step 0: Builder B implements")]
pub(crate) fn availability(id: CommandId, ctx: &Ctx) -> Availability {
    let _ = (id, ctx);
    unimplemented!("phase 7, Builder B")
}

/// The action `id` dispatches.
#[expect(clippy::unimplemented, reason = "phase 7 step 0: Builder B implements")]
pub(crate) fn action(id: CommandId) -> Box<dyn Action> {
    let _ = id;
    unimplemented!("phase 7, Builder B")
}
