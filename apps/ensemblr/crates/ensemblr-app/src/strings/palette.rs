//! The palette's words: its groups, its placeholder, Recent (phase 15,
//! Builder B), and the names commands go by in it, from the catalogue's
//! `palette.ftl`.

use crate::command::CommandId;
use crate::command::settings::SettingsCommand;
use crate::model::palette::Group;
use crate::strings::{commands, msg, settings, tr, tr_with};
use ensemblr_lang::Msg;

/// What the empty field says.
pub(crate) const PLACEHOLDER: Msg = msg("palette-placeholder");

/// What the palette says when nothing matches.
pub(crate) const NOTHING: Msg = msg("palette-nothing");

/// While the Workspace's files are still being listed.
pub(crate) const INDEXING: Msg = msg("palette-indexing");

/// The keys at the foot of the palette.
pub(crate) const HINT_MOVE: Msg = msg("palette-hint-move");
/// Enter.
pub(crate) const HINT_OPEN: Msg = msg("palette-hint-open");
/// Escape.
pub(crate) const HINT_CLOSE: Msg = msg("palette-hint-close");

/// A group's heading.
pub(crate) fn group(group: Group) -> &'static str {
    match group {
        Group::Recent => tr("palette-group-recent"),
        Group::Opened => tr("palette-group-opened"),
        Group::Commands => tr("palette-group-commands"),
        Group::Workspaces => tr("palette-group-workspaces"),
        Group::Projects => tr("palette-group-projects"),
        Group::Chats => tr("palette-group-chats"),
        Group::Files => tr("palette-group-files"),
    }
}

/// What a command is called in the palette: its menu label without the
/// ellipsis, and a data command with the menu it sits in ("Settings:
/// Models", "Theme: Dark").
pub(crate) fn command(id: CommandId) -> String {
    match id {
        CommandId::Settings(SettingsCommand::OpenSettingsPane(pane)) => tr_with(
            "palette-settings-pane",
            &[("pane", settings::pane_name(pane).into())],
        ),
        CommandId::Settings(SettingsCommand::SetTheme(theme)) => tr_with(
            "palette-theme",
            &[("theme", settings::theme_name(theme).into())],
        ),
        CommandId::MoveToColumn(_) => {
            tr_with("palette-move-to", &[("column", commands::label(id).into())])
        }
        id => commands::label(id).trim_end_matches('…').to_owned(),
    }
}

/// What ↵ on a disabled command says, in a toast.
pub(crate) fn disabled(label: &str, why: &str) -> String {
    tr_with(
        "palette-disabled",
        &[("label", label.into()), ("why", why.into())],
    )
}

/// A chat's detail line: the Workspace it is in.
pub(crate) fn chat_in(workspace: &str) -> String {
    tr_with("palette-chat-in", &[("workspace", workspace.into())])
}
