//! Which of phase 7's own commands can run: the shell's half of
//! [`super::availability`].

use super::{Availability, CommandId, Ctx, DisabledReason, terminals};
use crate::model::View;

/// Toggle Sidebar: not where the window shows no sidebar.
fn sidebar_toggle(ctx: &Ctx) -> Availability {
    if matches!(
        ctx.view,
        View::Settings(_) | View::Onboarding | View::Cutover
    ) {
        Availability::Disabled(DisabledReason::NoSidebar)
    } else {
        Availability::Live
    }
}

/// Retry: only while the daemon is out of reach.
const fn retry(ctx: &Ctx) -> Availability {
    if ctx.connected {
        Availability::Disabled(DisabledReason::Connected)
    } else {
        Availability::Live
    }
}

/// Jump to Needs You: only while something waits.
const fn jump_to_needs_you(ctx: &Ctx) -> Availability {
    if ctx.needs_you > 0 {
        Availability::Live
    } else {
        Availability::Disabled(DisabledReason::NothingWaits)
    }
}

/// Lock: only on archived Workspaces, History's ticked rows or one row's,
/// and with a daemon.
const fn on_ticked(ctx: &Ctx) -> Availability {
    if ctx.ticked.is_empty() {
        Availability::Disabled(DisabledReason::NothingSelected)
    } else if ctx.connected {
        Availability::Live
    } else {
        Availability::Disabled(DisabledReason::Disconnected)
    }
}

/// [`super::availability`] of phase 7's own commands, apart from the later
/// tables' so neither grows past rust-doctor's complexity limit.
pub(super) fn availability(id: CommandId, ctx: &Ctx) -> Availability {
    use Availability::{Disabled, Live};
    let window = |live: Availability| {
        if ctx.window_open {
            live
        } else {
            Disabled(DisabledReason::NoWindow)
        }
    };
    let selected = || ctx.selected.is_some();
    let on_selection = |needs_daemon: bool| {
        if !selected() {
            Disabled(DisabledReason::NothingSelected)
        } else if needs_daemon && !ctx.connected {
            Disabled(DisabledReason::Disconnected)
        } else {
            Live
        }
    };
    let on_board = |live: Availability| {
        if ctx.view == View::Board {
            live
        } else {
            Disabled(DisabledReason::NotOnBoard)
        }
    };
    match id {
        CommandId::NewWorkspace
        | CommandId::CreateWorkspaceFrom
        | CommandId::OpenProject
        | CommandId::OpenWorkspaceById(_)
        | CommandId::ShowMainWindow
        | CommandId::OpenAtLogin
        | CommandId::About
        | CommandId::HideApp
        | CommandId::HideOthers
        | CommandId::ShowAll
        | CommandId::Quit
        | CommandId::StopAllAndQuit => Live,
        CommandId::ShowBoard
        | CommandId::ShowHistory
        | CommandId::NextWorkspace
        | CommandId::PreviousWorkspace
        | CommandId::SearchWorkspaces
        | CommandId::NextRegion
        | CommandId::PreviousRegion
        | CommandId::Dismiss
        | CommandId::CloseWindow
        | CommandId::Minimize
        | CommandId::Zoom
        | CommandId::ShowShortcuts => window(Live),
        CommandId::ToggleSidebar => window(sidebar_toggle(ctx)),
        CommandId::ToggleDock | CommandId::ToggleRightPanel => window(workspace_region(id, ctx)),
        CommandId::Retry => window(retry(ctx)),
        CommandId::JumpToNeedsYou => window(jump_to_needs_you(ctx)),
        CommandId::SelectLeft
        | CommandId::SelectRight
        | CommandId::SelectUp
        | CommandId::SelectDown => window(on_board(Live)),
        CommandId::MoveCardLeft
        | CommandId::MoveCardRight
        | CommandId::MoveCardUp
        | CommandId::MoveCardDown => window(on_board(on_selection(true))),
        CommandId::CardMenu => window(on_board(on_selection(false))),
        CommandId::PinWorkspace
        | CommandId::RenameWorkspace
        | CommandId::ChangeBaseBranch
        | CommandId::ArchiveWorkspace
        | CommandId::RestoreWorkspace
        | CommandId::DeleteWorkspace
        | CommandId::MoveToColumn(_) => window(on_selection(true)),
        CommandId::LockWorkspace => window(on_ticked(ctx)),
        CommandId::CopyBranchName
        | CommandId::OpenWorkspace
        | CommandId::MoveWorkspaceUp
        | CommandId::MoveWorkspaceDown => window(on_selection(false)),
        CommandId::Terminal(_)
        | CommandId::Review(_)
        | CommandId::Settings(_)
        | CommandId::ChatTab(_)
        | CommandId::Agent(_)
        | CommandId::Integrations(_)
        | CommandId::LinearScript(_)
        | CommandId::Cutover(_)
        | CommandId::RestartToUpdate
        | CommandId::CheckForUpdates
        | CommandId::Environment(_)
        | CommandId::Fixes(_)
        | CommandId::Activity(_)
        | CommandId::Failure(_)
        | CommandId::Worktree(_) => super::availability(id, ctx),
    }
}

/// The dock and the right panel show under a Workspace's view (phases 9
/// and 10): nothing to toggle on the welcome screen, the Board or History.
fn workspace_region(id: CommandId, ctx: &Ctx) -> Availability {
    if matches!(id, CommandId::ToggleDock) {
        terminals::dock_shown(ctx)
    } else if ctx.view == View::Workspace && ctx.selected.is_some() {
        Availability::Live
    } else {
        Availability::Disabled(DisabledReason::NothingSelected)
    }
}
