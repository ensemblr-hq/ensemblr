//! What the UI shows, as plain data folded from the daemon's answers: no
//! GPUI, no I/O. The types below are what the parts share; each module is
//! one part's (phase 7: B `workspaces`, `sidebar`, `board`, `status`,
//! `health`, `switch`; A `layout`; C `tray`; phase 9: C `terminal`,
//! `dock`; phase 10's C `review`).

pub(crate) mod board;
pub(crate) mod dock;
pub(crate) mod health;
pub(crate) mod layout;
pub(crate) mod review;
pub(crate) mod sidebar;
pub(crate) mod status;
pub(crate) mod switch;
pub(crate) mod terminal;
pub(crate) mod tray;
pub(crate) mod workspaces;

/// What the centre of the Main window shows.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum View {
    /// The selected Workspace: its landing card in phase 7, its chat tabs
    /// from phase 8.
    #[default]
    Workspace,
    /// The Board.
    Board,
    /// Archived Workspaces.
    History,
}

/// Where the app's connection to the daemon stands.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Connection {
    /// It is connecting, or starting the daemon.
    #[default]
    Connecting,
    /// It is connected and follows every summary.
    Ready,
    /// The daemon can't be reached; the app retries.
    Unreachable,
    /// The daemon speaks another protocol version.
    Incompatible,
}
