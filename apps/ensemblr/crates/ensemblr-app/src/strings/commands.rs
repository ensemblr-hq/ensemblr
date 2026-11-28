//! Each command's label and each reason one is disabled (phase 7,
//! Builder B). The menu bar, the in-app menus, the tray and the palette
//! show these. The labels are a table rather than one arm per command, as
//! forty-odd arms make a function rust-doctor calls too complex; the
//! command tests hold that none is missing.

use ensemblr_core::BoardColumn;

use crate::command::{CommandId, DisabledReason};

/// What each command is called, but the columns' and the tray's data
/// items. A test holds that every command has its words here.
const LABELS: [(CommandId, &str); 47] = [
    (CommandId::NewWorkspace, "New Workspace"),
    (CommandId::CreateWorkspaceFrom, "Create Workspace from…"),
    (CommandId::OpenProject, "Open Project…"),
    (CommandId::ShowBoard, "Board"),
    (CommandId::ShowHistory, "History"),
    (CommandId::JumpToNeedsYou, "Jump to Needs You"),
    (CommandId::NextWorkspace, "Next Workspace"),
    (CommandId::PreviousWorkspace, "Previous Workspace"),
    (CommandId::MoveWorkspaceDown, "Move Workspace Down"),
    (CommandId::MoveWorkspaceUp, "Move Workspace Up"),
    (CommandId::ToggleSidebar, "Toggle Sidebar"),
    (CommandId::ToggleRightPanel, "Toggle Right Panel"),
    (CommandId::ToggleDock, "Toggle Dock"),
    (CommandId::SearchWorkspaces, "Search Workspaces"),
    (CommandId::PinWorkspace, "Pin"),
    (CommandId::RenameWorkspace, "Rename…"),
    (CommandId::ChangeBaseBranch, "Change Base Branch…"),
    (CommandId::ArchiveWorkspace, "Archive…"),
    (CommandId::RestoreWorkspace, "Restore"),
    (CommandId::DeleteWorkspace, "Delete…"),
    (CommandId::CopyBranchName, "Copy Branch Name"),
    (CommandId::OpenWorkspace, "Open"),
    (CommandId::SelectLeft, "Select Left"),
    (CommandId::SelectRight, "Select Right"),
    (CommandId::SelectUp, "Select Up"),
    (CommandId::SelectDown, "Select Down"),
    (CommandId::MoveCardLeft, "Move Card Left"),
    (CommandId::MoveCardRight, "Move Card Right"),
    (CommandId::MoveCardUp, "Move Card Up"),
    (CommandId::MoveCardDown, "Move Card Down"),
    (CommandId::CardMenu, "Card Menu"),
    (CommandId::NextRegion, "Next Region"),
    (CommandId::PreviousRegion, "Previous Region"),
    (CommandId::Dismiss, "Close"),
    (CommandId::ShowMainWindow, "Open Ensemblr"),
    (CommandId::OpenAtLogin, "Open at Login"),
    (CommandId::About, "About Ensemblr"),
    (CommandId::HideApp, "Hide Ensemblr"),
    (CommandId::HideOthers, "Hide Others"),
    (CommandId::ShowAll, "Show All"),
    (CommandId::Quit, "Quit Ensemblr"),
    (CommandId::StopAllAndQuit, "Stop All Agents and Quit…"),
    (CommandId::CloseWindow, "Close Window"),
    (CommandId::Minimize, "Minimize"),
    (CommandId::Zoom, "Zoom"),
    (CommandId::ShowShortcuts, "Keyboard Shortcuts"),
    (CommandId::Retry, "Retry Connecting"),
];

/// What `id` is called in every menu.
pub(crate) fn label(id: CommandId) -> &'static str {
    match id {
        CommandId::MoveToColumn(column) => column_label(column),
        CommandId::OpenWorkspaceById(_) => "Open Workspace",
        CommandId::Terminal(command) => super::terminals::label(command),
        CommandId::Review(command) => super::review::label(command),
        CommandId::Settings(command) => super::settings::label(command),
        CommandId::ChatTab(id) => super::chat::label(id),
        CommandId::Agent(id) => super::agent::label(id),
        CommandId::Integrations(id) => super::integrations::label(id),
        CommandId::Cutover(id) => crate::command::cutover::label(id),
        CommandId::Environment(id) => crate::command::environments::label(id),
        CommandId::Fixes(id) => crate::command::fixes::label(id),
        CommandId::Activity(id) => activity_label(id),
        CommandId::Failure(crate::command::failures::FailureCommand::Restart) => "Restart Agent",
        CommandId::Worktree(id) => crate::command::worktrees::label(id),
        id => LABELS
            .iter()
            .find(|(listed, _)| *listed == id)
            .map_or("", |(_, label)| label),
    }
}

/// What `id` is called on a button: its menu label without the trailing
/// "…", which only menus carry.
pub(crate) fn button_label(id: CommandId) -> &'static str {
    label(id).trim_end_matches('…')
}

/// `PinWorkspace` in a menu for one Workspace, which says which way it
/// goes.
pub(crate) const fn pin(pinned: bool) -> &'static str {
    if pinned { "Unpin" } else { "Pin" }
}

/// The palette's prefix of the five `MoveToColumn` items: "Move to In
/// review".
pub(crate) const MOVE_TO: &str = "Move to";

/// The submenu the five `MoveToColumn` items sit in. A Workspace's column is
/// its status; "Move to…" beside it moves it to another Environment.
pub(crate) const STATUS_SUBMENU: &str = "Change Status";

/// A Workspace menu's submenu of what it copies.
pub(crate) const COPY_SUBMENU: &str = "Copy";

/// A Workspace menu's submenu of its Project's repository.
pub(crate) const REPOSITORY_SUBMENU: &str = "Repository";

/// What `id` is called inside a Workspace menu's submenu, which already
/// says the rest: Copy ▸ Branch Name, Repository ▸ Settings….
pub(crate) const fn in_workspace_submenu(id: CommandId) -> Option<&'static str> {
    use crate::command::integrations::IntegrationsCommand;
    use crate::command::settings::SettingsCommand;
    match id {
        CommandId::CopyBranchName => Some("Branch Name"),
        CommandId::Settings(SettingsCommand::CopyWorkspacePath) => Some("Path"),
        CommandId::Settings(SettingsCommand::OpenRepoSettings) => Some("Settings…"),
        CommandId::Integrations(IntegrationsCommand::ShowRepoSecrets) => Some("Secrets…"),
        _ => None,
    }
}

/// The menu bar's menus, and the Linux title-band menu's submenus.
pub(crate) const MENU_FILE: &str = "File";
/// Edit.
pub(crate) const MENU_EDIT: &str = "Edit";
/// View.
pub(crate) const MENU_VIEW: &str = "View";
/// Window.
pub(crate) const MENU_WINDOW: &str = "Window";
/// Help.
pub(crate) const MENU_HELP: &str = "Help";
/// The app menu: the app's name.
pub(crate) const MENU_APP: &str = super::tray::APP_NAME;
/// macOS's Services submenu.
pub(crate) const MENU_SERVICES: &str = "Services";

/// Edit's items, which macOS's text fields answer themselves.
pub(crate) const UNDO: &str = "Undo";
/// Redo.
pub(crate) const REDO: &str = "Redo";
/// Cut.
pub(crate) const CUT: &str = "Cut";
/// Copy.
pub(crate) const COPY: &str = "Copy";
/// Paste.
pub(crate) const PASTE: &str = "Paste";
/// Select All.
pub(crate) const SELECT_ALL: &str = "Select All";

/// A Board column, as a menu item.
const fn column_label(column: BoardColumn) -> &'static str {
    match column {
        BoardColumn::Backlog => "Backlog",
        BoardColumn::InProgress => "In Progress",
        BoardColumn::InReview => "In Review",
        BoardColumn::Done => "Done",
        BoardColumn::Canceled => "Canceled",
    }
}

/// Why a command is disabled, for its tooltip and the palette.
pub(crate) const fn reason(reason: DisabledReason) -> &'static str {
    match reason {
        DisabledReason::SubAgent => super::chat::sub_agent::NO_COMPOSER,
        DisabledReason::Terminal(reason) => super::terminals::reason(reason),
        DisabledReason::Review(reason) => super::review::reason(reason),
        DisabledReason::Integrations(why) => super::integrations::reason(why),
        DisabledReason::Busy(busy) => super::work_state::waits(busy),
        plain => plain_reason(plain),
    }
}

/// The words of a reason whose words live here; [`reason`] sends the rest to
/// their own modules, so each match stays within rust-doctor's complexity.
const fn plain_reason(plain: DisabledReason) -> &'static str {
    match plain {
        DisabledReason::Disconnected => "Ensemblr isn't connected to its daemon.",
        DisabledReason::NothingSelected => "Select a Workspace first.",
        DisabledReason::NoWindow => "Open the Ensemblr window first.",
        DisabledReason::NotOnBoard => "Works on the Board.",
        DisabledReason::NoSidebar => "This view has no sidebar.",
        DisabledReason::WrongChannel => "Only a Release build can move Ensemblr 0.2.",
        DisabledReason::AllConnected => "Every Environment is connected.",
        DisabledReason::NoSetupRun => "No Install or Sign-in is running.",
        DisabledReason::NoChildWorktree => "This Workspace has no child worktrees.",
        DisabledReason::NoOtherEnvironment => "No other Environment is connected.",
        DisabledReason::NotUntouched => "Only a Workspace with no message and no changes can move.",
        other => tab_reason(other),
    }
}

/// The words of the reasons about Settings, the daemon and a Chat tab.
const fn tab_reason(plain: DisabledReason) -> &'static str {
    match plain {
        DisabledReason::NotInSettings => "Open Settings first.",
        DisabledReason::NotInIntegrations => "Open Settings, Integrations first.",
        DisabledReason::NothingWaits => "No agent is waiting for you.",
        DisabledReason::Connected => "Ensemblr is connected to its daemon.",
        DisabledReason::ActivityUnavailable => {
            "This activity action is unavailable in the focused Session."
        }
        DisabledReason::NoHarnessRunning => "The agent isn't running in this Session.",
        DisabledReason::NoChatTabs => "Works in a Workspace's Chat tabs.",
        DisabledReason::NoTurn => "No turn is running in this tab.",
        DisabledReason::NoClosedTab => "No tab was closed in this Workspace.",
        DisabledReason::NoPlan => "No plan is waiting for review in this tab.",
        DisabledReason::TurnsRunning => "Wait for this Workspace's agents to finish.",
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
const fn activity_label(command: crate::command::activity::ActivityCommand) -> &'static str {
    use crate::command::activity::ActivityCommand;
    match command {
        ActivityCommand::Background => "Show Background Work",
        ActivityCommand::Set => "Set Goal…",
        ActivityCommand::Clear => "Clear Goal",
        ActivityCommand::Pause => "Pause Goal",
        ActivityCommand::Resume => "Resume Goal",
    }
}
