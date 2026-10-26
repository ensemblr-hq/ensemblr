//! The palette's words: its groups, its placeholder, Recent (phase 15,
//! Builder B), and the names commands go by in it.

use crate::command::CommandId;
use crate::command::settings::SettingsCommand;
use crate::model::palette::Group;
use crate::strings::{commands, settings};

/// What the empty field says.
pub(crate) const PLACEHOLDER: &str = "Search commands, workspaces, chats and files";

/// What the palette says when nothing matches.
pub(crate) const NOTHING: &str = "Nothing matches.";

/// While the Workspace's files are still being listed.
pub(crate) const INDEXING: &str = "Still listing this workspace's files.";

/// The keys at the foot of the palette.
pub(crate) const HINT_MOVE: &str = "move";
/// Enter.
pub(crate) const HINT_OPEN: &str = "open";
/// Escape.
pub(crate) const HINT_CLOSE: &str = "close";

/// The palette's accessible name.
pub(crate) const NAME: &str = "Command palette";

/// A group's heading.
pub(crate) const fn group(group: Group) -> &'static str {
    match group {
        Group::Recent => "Recent",
        Group::Opened => "Recently opened",
        Group::Commands => "Commands",
        Group::Workspaces => "Workspaces",
        Group::Projects => "Projects",
        Group::Chats => "Chats",
        Group::Files => "Files",
    }
}

/// What a command is called in the palette: its menu label without the
/// ellipsis, and a data command with the menu it sits in ("Settings:
/// Models", "Theme: Dark").
pub(crate) fn command(id: CommandId) -> String {
    match id {
        CommandId::Settings(SettingsCommand::OpenSettingsPane(pane)) => {
            format!("Settings: {}", settings::pane_name(pane))
        }
        CommandId::Settings(SettingsCommand::SetTheme(theme)) => {
            format!("Theme: {}", settings::theme_name(theme))
        }
        CommandId::MoveToColumn(_) => format!("{} {}", commands::MOVE_TO, commands::label(id)),
        id => commands::label(id).trim_end_matches('…').to_owned(),
    }
}

/// What ↵ on a disabled command says, in a toast.
pub(crate) fn disabled(label: &str, why: &str) -> String {
    format!("{label} can't run now. {why}")
}

/// A chat's detail line: the Workspace it is in.
pub(crate) fn chat_in(workspace: &str) -> String {
    format!("in {workspace}")
}
