//! Each command's label and each reason one is disabled (phase 7,
//! Builder B). The menu bar, the in-app menus, the tray and the palette
//! show these. The labels are a table rather than one arm per command, as
//! forty-odd arms make a function rust-doctor calls too complex; the
//! command tests hold that none is missing.

use ensemblr_core::BoardColumn;

use crate::command::{CommandId, DisabledReason};

/// What each command is called, but the columns' and the tray's data
/// items. A test holds that every command has its words here.
const LABELS: [(CommandId, &str); 46] = [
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
        CommandId::Sync(id) => super::sync::label(id),
        CommandId::Integrations(id) => super::integrations::label(id),
        CommandId::Cutover(id) => crate::command::cutover::label(id),
        id => LABELS
            .iter()
            .find(|(listed, _)| *listed == id)
            .map_or("", |(_, label)| label),
    }
}

/// `PinWorkspace` in a menu for one Workspace, which says which way it
/// goes.
pub(crate) const fn pin(pinned: bool) -> &'static str {
    if pinned { "Unpin" } else { "Pin" }
}

/// The submenu the five `MoveToColumn` items sit in.
pub(crate) const MOVE_TO: &str = "Move to";

/// A Workspace menu's submenu of what it copies.
pub(crate) const COPY_SUBMENU: &str = "Copy";

/// A Workspace menu's submenu of its Project's repository.
pub(crate) const REPOSITORY_SUBMENU: &str = "Repository";

/// A Workspace menu's submenu of its lease and Collaborators (phase 16).
pub(crate) const SYNC_SUBMENU: &str = "Sync";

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
        DisabledReason::Disconnected => "Ensemblr isn't connected to its daemon.",
        DisabledReason::NothingSelected => "Select a workspace first.",
        DisabledReason::NoWindow => "Open the Ensemblr window first.",
        DisabledReason::NotOnBoard => "Works on the Board.",
        DisabledReason::NoSidebar => "This view has no sidebar.",
        DisabledReason::WrongChannel => "Only a Release build can move Ensemblr 0.2.",
        DisabledReason::NothingWaits => "No agent is waiting for you.",
        DisabledReason::Connected => "Ensemblr is connected to its daemon.",
        DisabledReason::NoChatTabs => "Works in a workspace's chat tabs.",
        DisabledReason::NoTurn => "No turn is running in this tab.",
        DisabledReason::Terminal(reason) => super::terminals::reason(reason),
        DisabledReason::Review(reason) => super::review::reason(reason),
        DisabledReason::Sync(why) => super::sync::reason(why),
        DisabledReason::Integrations(why) => super::integrations::reason(why),
        DisabledReason::NoPlan => "No plan is waiting for review in this tab.",
        DisabledReason::TurnsRunning => "Wait for this workspace's agents to finish.",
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
/// `Ctrl+Alt+Down` on Linux.
pub(crate) fn chord(chord: &str) -> String {
    let mac = MAC_KEYS.load(std::sync::atomic::Ordering::Relaxed);
    let mut parts: Vec<&str> = chord.split('-').collect();
    let key = key_name(parts.pop().unwrap_or_default(), mac);
    // macOS's order is Control, Option, Shift, Command; Linux's the same.
    let order = ["ctrl", "alt", "shift", "secondary", "cmd"];
    let held: Vec<&str> = order
        .iter()
        .filter(|modifier| parts.contains(modifier))
        .map(|modifier| modifier_name(modifier, mac))
        .collect();
    if mac {
        held.concat() + &key
    } else {
        held.into_iter()
            .map(str::to_owned)
            .chain(std::iter::once(key))
            .collect::<Vec<_>>()
            .join("+")
    }
}

/// A modifier's name or glyph.
const fn modifier_name(modifier: &str, mac: bool) -> &'static str {
    match (modifier.as_bytes(), mac) {
        (b"ctrl", true) => "\u{2303}",
        (b"alt", true) => "\u{2325}",
        (b"shift", true) => "\u{21e7}",
        (b"secondary" | b"cmd", true) => "\u{2318}",
        (b"ctrl" | b"secondary", false) => "Ctrl",
        (b"alt", false) => "Alt",
        (b"shift", false) => "Shift",
        _ => "Super",
    }
}

/// A key's name or glyph.
fn key_name(key: &str, mac: bool) -> String {
    let named = match (key, mac) {
        ("up", true) => "\u{2191}",
        ("down", true) => "\u{2193}",
        ("left", true) => "\u{2190}",
        ("right", true) => "\u{2192}",
        ("enter", true) => "\u{21a9}",
        ("escape", true) => "\u{238b}",
        ("up", false) => "Up",
        ("down", false) => "Down",
        ("left", false) => "Left",
        ("right", false) => "Right",
        ("enter", false) => "Enter",
        ("escape", false) => "Esc",
        _ => return key.to_uppercase(),
    };
    named.to_owned()
}
