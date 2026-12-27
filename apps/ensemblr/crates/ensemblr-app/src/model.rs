//! What the UI shows, as plain data folded from the daemon's answers: no
//! GPUI, no I/O. The types below are what the parts share; each module is
//! one part's (phase 7: B `workspaces`, `sidebar`, `board`, `status`,
//! `health`, `switch`; A `layout`; C `tray`; phase 9: C `terminal`,
//! `dock`; phase 10's C `review`). Phase 15: the lead's
//! `settings` with A's `settings/repo` and C's `settings/{panes,rows,root}`;
//! B `setup`, `palette`, `shortcuts`, `open_in`; C `onboarding`,
//! `appearance`. Phase 8: `chat`, the chat tabs).

pub(crate) mod activity_marks;
pub(crate) mod agent;
pub(crate) mod agents;
pub(crate) mod appearance;
pub(crate) mod automation_machines;
pub(crate) mod automations;
pub(crate) mod board;
pub(crate) mod branch_picker;
pub(crate) mod chat;
pub(crate) mod control;
pub(crate) mod create_from;
pub(crate) mod cutover;
pub(crate) mod daemon_down;
pub(crate) mod dictation;
pub(crate) mod dock;
pub(crate) mod environment;
pub(crate) mod environment_picker;
#[cfg(test)]
mod fix_flow_tests;
pub(crate) mod fix_row;
pub(crate) mod fleet;
pub(crate) mod folder_browser;
pub(crate) mod forges;
pub(crate) mod health;
pub(crate) mod integrations;
pub(crate) mod issue_mark;
pub(crate) mod issues;
pub(crate) mod layout;
pub(crate) mod linear;
pub(crate) mod linear_script;
pub(crate) mod moving;
pub(crate) mod notifications;
pub(crate) mod onboarding;
pub(crate) mod open_in;
pub(crate) mod open_remote;
pub(crate) mod palette;
pub(crate) mod pickup;
pub(crate) mod pickup_choices;
pub(crate) mod project;
pub(crate) mod review;
pub(crate) mod secrets;
pub(crate) mod settings;
pub(crate) mod setup;
pub(crate) mod shortcuts;
pub(crate) mod sidebar;
pub(crate) mod status;
pub(crate) mod switch;
pub(crate) mod terminal;
pub(crate) mod trackers;
pub(crate) mod tray;
pub(crate) mod work_state;
pub(crate) mod workspace_mark;
pub(crate) mod workspaces;
pub(crate) mod worktree_marks;

/// The item one place from `from` in `order`, forward or back, wrapping
/// round the ends; the first (or last, going back) when `from` isn't in it:
/// the sidebar's Workspaces, the chat tabs and the dock's tabs.
pub(crate) fn step<T: Copy + PartialEq>(order: &[T], from: Option<T>, forward: bool) -> Option<T> {
    let count = order.len();
    if count == 0 {
        return None;
    }
    let at = from.and_then(|from| order.iter().position(|item| *item == from));
    let next = match (at, forward) {
        (None, true) => 0,
        (None, false) => count - 1,
        (Some(at), true) => (at + 1) % count,
        (Some(at), false) => (at + count - 1) % count,
    };
    order.get(next).copied()
}

/// What the centre of the Main window shows.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum View {
    /// The selected Workspace's chat tabs.
    #[default]
    Workspace,
    /// The Board.
    Board,
    /// Archived Workspaces.
    History,
    /// The issues of every connected Tracker account.
    Issues,
    /// Settings, over the whole window: the sidebar's place holds its nav
    /// (phase 15).
    Settings(settings::Route),
    /// The first-run wizard, over the whole window (phase 15).
    Onboarding,
    /// The one-time Release cutover review, over the whole window.
    Cutover,
}

impl View {
    /// Whether it covers the whole window, the sidebar's place included:
    /// Settings and the wizard. Leaving one goes back to the view under
    /// it.
    pub(crate) const fn covers_window(self) -> bool {
        matches!(self, Self::Settings(_) | Self::Onboarding | Self::Cutover)
    }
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
