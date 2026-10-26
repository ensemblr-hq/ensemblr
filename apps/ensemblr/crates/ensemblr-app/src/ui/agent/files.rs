//! Checkpoints, attachments and linked directories (phase 11, Builder C;
//! DL §4.1): the composer's attach and link button, the linked row under
//! the chips, the prompt's "Restore files to before this turn…", the
//! checkpoint picker and the 560 restore dialog (gpui-component's
//! `WindowExt::open_dialog` through the window's `Root`). Every word
//! through `strings::agent::files`.

use ensemblr_core::WorkspaceId;
use ensemblr_core::checkpoint::TurnId;
use gpui::{AnyElement, App, Entity, Window};
use gpui_component::menu::PopupMenu;

use crate::command::agent::AgentCommand;
use crate::state::app::AppState;
use crate::state::chat::composer::ComposerState;
use crate::ui::chat::view::ChatTabsView;

/// A prompt's checkpoint, which its menu's Restore item restores.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RestorePoint {
    /// The Workspace.
    pub(crate) workspace: WorkspaceId,
    /// The checkpoint.
    pub(crate) turn: TurnId,
}

/// The composer's button beside Attach File: Attach Folder…, Link
/// Directory… and the Recent submenu.
pub(crate) fn attach_button(composer: &Entity<ComposerState>, cx: &App) -> Option<AnyElement> {
    let _ = (composer, cx);
    None
}

/// The labelled row of the open tab's linked directories under the chips
/// ("Linked: ~/code/sibling ×"), with "applies on next send" while
/// pending.
pub(crate) fn linked_row(composer: &Entity<ComposerState>, cx: &App) -> Option<AnyElement> {
    let _ = (composer, cx);
    None
}

/// `menu` with a prompt's "Restore files to before this turn…" item,
/// disabled with its reason while a turn runs or once the ref is pruned.
pub(crate) fn restore_item(menu: PopupMenu, point: RestorePoint) -> PopupMenu {
    let _ = point;
    menu
}

/// Runs one of Builder C's commands on the selected Workspace's open tab.
pub(crate) fn run(
    id: AgentCommand,
    app: &Entity<AppState>,
    chat: &Entity<ChatTabsView>,
    window: &mut Window,
    cx: &mut App,
) {
    let _ = (app, chat, window, cx);
    tracing::info!(?id, "phase 11's Builder C brings this command");
}
