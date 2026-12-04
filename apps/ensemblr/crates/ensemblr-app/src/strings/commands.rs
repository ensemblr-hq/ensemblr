//! Each command's label and each reason one is disabled (phase 7,
//! Builder B). The menu bar, the in-app menus, the tray and the palette
//! show these. The labels are a table rather than one arm per command, as
//! forty-odd arms make a function rust-doctor calls too complex; the
//! command tests hold that none is missing. The words are in the
//! catalogue's `commands.ftl`.

use ensemblr_core::BoardColumn;
use ensemblr_lang::Msg;

use crate::command::{CommandId, DisabledReason};
use crate::strings::{msg, tr};

/// What each command is called, but the columns' and the tray's data
/// items. A test holds that every command has its words here.
const LABELS: [(CommandId, Msg); 48] = [
    (CommandId::NewWorkspace, msg("commands-label-new-workspace")),
    (
        CommandId::CreateWorkspaceFrom,
        msg("commands-label-create-workspace-from"),
    ),
    (CommandId::OpenProject, msg("commands-label-open-project")),
    (CommandId::ShowBoard, msg("commands-label-show-board")),
    (CommandId::ShowHistory, msg("commands-label-show-history")),
    (
        CommandId::JumpToNeedsYou,
        msg("commands-label-jump-to-needs-you"),
    ),
    (
        CommandId::NextWorkspace,
        msg("commands-label-next-workspace"),
    ),
    (
        CommandId::PreviousWorkspace,
        msg("commands-label-previous-workspace"),
    ),
    (
        CommandId::MoveWorkspaceDown,
        msg("commands-label-move-workspace-down"),
    ),
    (
        CommandId::MoveWorkspaceUp,
        msg("commands-label-move-workspace-up"),
    ),
    (
        CommandId::ToggleSidebar,
        msg("commands-label-toggle-sidebar"),
    ),
    (
        CommandId::ToggleRightPanel,
        msg("commands-label-toggle-right-panel"),
    ),
    (CommandId::ToggleDock, msg("commands-label-toggle-dock")),
    (
        CommandId::SearchWorkspaces,
        msg("commands-label-search-workspaces"),
    ),
    (CommandId::PinWorkspace, msg("commands-label-pin-workspace")),
    (
        CommandId::RenameWorkspace,
        msg("commands-label-rename-workspace"),
    ),
    (
        CommandId::ChangeBaseBranch,
        msg("commands-label-change-base-branch"),
    ),
    (
        CommandId::ArchiveWorkspace,
        msg("commands-label-archive-workspace"),
    ),
    (
        CommandId::RestoreWorkspace,
        msg("commands-label-restore-workspace"),
    ),
    (
        CommandId::DeleteWorkspace,
        msg("commands-label-delete-workspace"),
    ),
    (
        CommandId::LockWorkspace,
        msg("commands-label-lock-workspace"),
    ),
    (
        CommandId::CopyBranchName,
        msg("commands-label-copy-branch-name"),
    ),
    (
        CommandId::OpenWorkspace,
        msg("commands-label-open-workspace"),
    ),
    (CommandId::SelectLeft, msg("commands-label-select-left")),
    (CommandId::SelectRight, msg("commands-label-select-right")),
    (CommandId::SelectUp, msg("commands-label-select-up")),
    (CommandId::SelectDown, msg("commands-label-select-down")),
    (
        CommandId::MoveCardLeft,
        msg("commands-label-move-card-left"),
    ),
    (
        CommandId::MoveCardRight,
        msg("commands-label-move-card-right"),
    ),
    (CommandId::MoveCardUp, msg("commands-label-move-card-up")),
    (
        CommandId::MoveCardDown,
        msg("commands-label-move-card-down"),
    ),
    (CommandId::CardMenu, msg("commands-label-card-menu")),
    (CommandId::NextRegion, msg("commands-label-next-region")),
    (
        CommandId::PreviousRegion,
        msg("commands-label-previous-region"),
    ),
    (CommandId::Dismiss, msg("commands-label-dismiss")),
    (
        CommandId::ShowMainWindow,
        msg("commands-label-show-main-window"),
    ),
    (CommandId::OpenAtLogin, msg("commands-label-open-at-login")),
    (CommandId::About, msg("commands-label-about")),
    (CommandId::HideApp, msg("commands-label-hide-app")),
    (CommandId::HideOthers, msg("commands-label-hide-others")),
    (CommandId::ShowAll, msg("commands-label-show-all")),
    (CommandId::Quit, msg("commands-label-quit")),
    (
        CommandId::StopAllAndQuit,
        msg("commands-label-stop-all-and-quit"),
    ),
    (CommandId::CloseWindow, msg("commands-label-close-window")),
    (CommandId::Minimize, msg("commands-label-minimize")),
    (CommandId::Zoom, msg("commands-label-zoom")),
    (
        CommandId::ShowShortcuts,
        msg("commands-label-show-shortcuts"),
    ),
    (CommandId::Retry, msg("commands-label-retry")),
];

/// What `id` is called in every menu.
pub(crate) fn label(id: CommandId) -> &'static str {
    match id {
        CommandId::MoveToColumn(column) => column_label(column),
        CommandId::OpenWorkspaceById(_) => tr("commands-label-open-workspace-by-id"),
        CommandId::Terminal(command) => super::terminals::label(command),
        CommandId::Review(command) => super::review::label(command),
        CommandId::Settings(command) => super::settings::label(command),
        CommandId::ChatTab(id) => super::chat::label(id),
        CommandId::Agent(id) => super::agent::label(id),
        CommandId::Integrations(id) => super::integrations::label(id),
        CommandId::LinearScript(id) => crate::command::linear_script::label(id),
        CommandId::Cutover(id) => crate::command::cutover::label(id),
        CommandId::RestartToUpdate => ensemblr_ui::updates::restart_label(),
        CommandId::CheckForUpdates => ensemblr_ui::updates::check_label(),
        CommandId::Environment(id) => crate::command::environments::label(id),
        CommandId::Fixes(id) => crate::command::fixes::label(id),
        CommandId::Activity(id) => activity_label(id),
        CommandId::Failure(crate::command::failures::FailureCommand::Restart) => {
            tr("commands-label-restart-agent")
        }
        CommandId::Worktree(id) => crate::command::worktrees::label(id),
        id => LABELS
            .iter()
            .find(|(listed, _)| *listed == id)
            .map_or("", |(_, label)| label.get()),
    }
}

/// What `id` is called on a button: its menu label without the trailing
/// "…", which only menus carry.
pub(crate) fn button_label(id: CommandId) -> &'static str {
    label(id).trim_end_matches('…')
}

/// `PinWorkspace` in a menu for one Workspace, which says which way it
/// goes.
pub(crate) fn pin(pinned: bool) -> &'static str {
    if pinned {
        tr("commands-unpin")
    } else {
        tr("commands-label-pin-workspace")
    }
}

/// The submenu the five `MoveToColumn` items sit in. A Workspace's column is
/// its status; "Move to…" beside it moves it to another Environment.
pub(crate) const STATUS_SUBMENU: Msg = msg("commands-status-submenu");

/// A Workspace menu's submenu of what it copies.
pub(crate) const COPY_SUBMENU: Msg = msg("commands-copy-submenu");

/// A Workspace menu's submenu of its Project's repository.
pub(crate) const REPOSITORY_SUBMENU: Msg = msg("commands-repository-submenu");

/// What `id` is called inside a Workspace menu's submenu, which already
/// says the rest: Copy ▸ Branch Name, Repository ▸ Settings….
pub(crate) const fn in_workspace_submenu(id: CommandId) -> Option<Msg> {
    use crate::command::integrations::IntegrationsCommand;
    use crate::command::settings::SettingsCommand;
    match id {
        CommandId::CopyBranchName => Some(msg("commands-in-submenu-branch-name")),
        CommandId::Settings(SettingsCommand::CopyWorkspacePath) => {
            Some(msg("commands-in-submenu-path"))
        }
        CommandId::Settings(SettingsCommand::OpenRepoSettings) => {
            Some(msg("commands-in-submenu-settings"))
        }
        CommandId::Integrations(IntegrationsCommand::ShowRepoSecrets) => {
            Some(msg("commands-in-submenu-secrets"))
        }
        _ => None,
    }
}

/// The menu bar's menus, and the Linux title-band menu's submenus.
pub(crate) const MENU_FILE: Msg = msg("commands-menu-file");
/// Edit.
pub(crate) const MENU_EDIT: Msg = msg("commands-menu-edit");
/// View.
pub(crate) const MENU_VIEW: Msg = msg("commands-menu-view");
/// Window.
pub(crate) const MENU_WINDOW: Msg = msg("commands-menu-window");
/// Help.
pub(crate) const MENU_HELP: Msg = msg("commands-menu-help");
/// The app menu: the app's name.
pub(crate) const MENU_APP: &str = super::tray::APP_NAME;
/// macOS's Services submenu.
pub(crate) const MENU_SERVICES: Msg = msg("commands-menu-services");

/// Edit's items, which macOS's text fields answer themselves.
pub(crate) const UNDO: Msg = msg("commands-undo");
/// Redo.
pub(crate) const REDO: Msg = msg("commands-redo");
/// Cut.
pub(crate) const CUT: Msg = msg("commands-cut");
/// Copy.
pub(crate) const COPY: Msg = msg("commands-copy");
/// Paste.
pub(crate) const PASTE: Msg = msg("commands-paste");
/// Select All.
pub(crate) const SELECT_ALL: Msg = msg("commands-select-all");

/// A Board column, as a menu item.
fn column_label(column: BoardColumn) -> &'static str {
    match column {
        BoardColumn::Backlog => tr("commands-column-backlog"),
        BoardColumn::InProgress => tr("commands-column-in-progress"),
        BoardColumn::InReview => tr("commands-column-in-review"),
        BoardColumn::Done => tr("commands-column-done"),
        BoardColumn::Canceled => tr("commands-column-canceled"),
    }
}

/// Why a command is disabled, for its tooltip and the palette.
pub(crate) fn reason(reason: DisabledReason) -> &'static str {
    match reason {
        DisabledReason::SubAgent => super::chat::sub_agent::NO_COMPOSER.get(),
        DisabledReason::Terminal(reason) => super::terminals::reason(reason),
        DisabledReason::Review(reason) => super::review::reason(reason),
        DisabledReason::Integrations(why) => super::integrations::reason(why),
        DisabledReason::Busy(busy) => super::work_state::waits(busy),
        plain => plain_reason(plain),
    }
}

/// The words of a reason whose words live here; [`reason`] sends the rest to
/// their own modules, so each match stays within rust-doctor's complexity.
fn plain_reason(plain: DisabledReason) -> &'static str {
    match plain {
        DisabledReason::Disconnected => tr("commands-reason-disconnected"),
        DisabledReason::NothingSelected => tr("commands-reason-nothing-selected"),
        DisabledReason::NoWindow => tr("commands-reason-no-window"),
        DisabledReason::NotOnBoard => tr("commands-reason-not-on-board"),
        DisabledReason::NoSidebar => tr("commands-reason-no-sidebar"),
        DisabledReason::WrongChannel => tr("commands-reason-wrong-channel"),
        DisabledReason::AllConnected => tr("commands-reason-all-connected"),
        DisabledReason::NoSetupRun => tr("commands-reason-no-setup-run"),
        DisabledReason::NoChildWorktree => tr("commands-reason-no-child-worktree"),
        DisabledReason::NoOtherEnvironment => tr("commands-reason-no-other-environment"),
        DisabledReason::NotUntouched => tr("commands-reason-not-untouched"),
        other => tab_reason(other),
    }
}

/// The words of the reasons about Settings, the daemon and a Chat tab.
fn tab_reason(plain: DisabledReason) -> &'static str {
    match plain {
        DisabledReason::NotInSettings => tr("commands-reason-not-in-settings"),
        DisabledReason::NotInIntegrations => tr("commands-reason-not-in-integrations"),
        DisabledReason::UpdateUnavailable => ensemblr_ui::updates::unavailable_label(),
        DisabledReason::UpdateBusy => ensemblr_ui::updates::busy_label(),
        DisabledReason::UpdateCheckOff => ensemblr_ui::updates::check_off_label(),
        DisabledReason::UpdateCheckUnavailable => ensemblr_ui::updates::check_unavailable_label(),
        DisabledReason::NothingWaits => tr("commands-reason-nothing-waits"),
        DisabledReason::Connected => tr("commands-reason-connected"),
        DisabledReason::ActivityUnavailable => tr("commands-reason-activity-unavailable"),
        DisabledReason::NoHarnessRunning => tr("commands-reason-no-harness-running"),
        DisabledReason::NoChatTabs => tr("commands-reason-no-chat-tabs"),
        DisabledReason::NoTurn => tr("commands-reason-no-turn"),
        DisabledReason::NoClosedTab => tr("commands-reason-no-closed-tab"),
        DisabledReason::NoPlan => tr("commands-reason-no-plan"),
        DisabledReason::TurnsRunning => tr("commands-reason-turns-running"),
        // `reason` never sends these here; asking it again keeps every
        // reason right whoever calls.
        other => reason(other),
    }
}

/// Whether chords are named as macOS names them: this platform's way, or the
/// Mac chrome's in a snapshot of it.
static MAC_KEYS: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(cfg!(target_os = "macos"));

/// Names chords the Mac's way, or Linux's, whatever this platform is: a
/// snapshot draws each chrome with its own keys.
#[cfg(any(test, feature = "ui-snapshots"))]
pub(crate) fn name_keys_for_mac(mac: bool) {
    MAC_KEYS.store(mac, std::sync::atomic::Ordering::Relaxed);
}

/// A chord as the keyboard in front of the user names it: `⌥⌘↓` on macOS,
/// `Ctrl+Alt+Down` on Linux. The caps are [`super::shortcuts::caps`]'s, so
/// every place a chord shows names it one way.
pub(crate) fn chord(chord: &str) -> String {
    let mac = MAC_KEYS.load(std::sync::atomic::Ordering::Relaxed);
    super::shortcuts::caps(chord, mac).join(if mac { "" } else { "+" })
}

/// The menu and palette label for `command`.
fn activity_label(command: crate::command::activity::ActivityCommand) -> &'static str {
    use crate::command::activity::ActivityCommand;
    match command {
        ActivityCommand::Background => tr("commands-activity-background"),
        ActivityCommand::Set => tr("commands-activity-set"),
        ActivityCommand::Clear => tr("commands-activity-clear"),
        ActivityCommand::Pause => tr("commands-activity-pause"),
        ActivityCommand::Resume => tr("commands-activity-resume"),
    }
}
