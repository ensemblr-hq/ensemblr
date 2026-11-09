//! Checkpoints, attachments and linked directories (phase 11, Builder C;
//! DL §4.1): the composer's attach and link button, the linked row under
//! the chips, the prompt's "Restore files to before this turn…", the
//! checkpoint picker and the 560 restore dialog (gpui-component's
//! `WindowExt::open_dialog` through the window's `Root`). Every word
//! through `strings::agent::files`.
//!
//! The prompt's Restore item is live exactly when Restore Checkpoint… is:
//! it asks the window whether that command has a handler, which the
//! command table attaches only while no turn of the Workspace runs, and
//! picking it runs the command with the prompt's checkpoint in hand.

mod dialog;
mod linked;
#[cfg(test)]
mod tests;

use ensemblr_core::checkpoint::TurnId;
use ensemblr_core::{SessionId, WorkspaceId};
use ensemblr_ui::menu::Menu;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{App, Entity, IntoElement, ParentElement as _, Styled as _, Window, div, px};
use gpui_component::menu::PopupMenuItem;
use gpui_component::{ActiveTheme as _, Icon, IconName, v_flex};

#[cfg(any(test, feature = "ui-snapshots"))]
pub(crate) use self::dialog::{show_picker, show_restore};
#[cfg(any(test, feature = "ui-snapshots"))]
pub(crate) use self::linked::open_menu;
pub(crate) use self::linked::{attach_button, link_offer, linked_chips};
use crate::command::agent::{AgentCommand, AttachFolder, RestoreCheckpoint};
use crate::model::agent::files::{Blocked, blocked};
use crate::state::agent::files::{files, pick_to_attach, pick_to_link, set_pending, take_pending};
use crate::state::app::AppState;
use crate::state::chat::composer::ComposerState;
use crate::strings::agent::files as words;
use crate::ui::chat::view::ChatTabsView;

/// A prompt's checkpoint, which its menu's Restore item restores.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RestorePoint {
    /// The Workspace.
    pub(crate) workspace: WorkspaceId,
    /// The checkpoint.
    pub(crate) turn: TurnId,
}

/// `rows` with a prompt's "Restore files to before this turn…" item,
/// disabled with its reason under it while a turn runs or once the ref is
/// pruned: a sentence, too long to sit beside the label.
pub(crate) fn restore_item(rows: Menu, point: RestorePoint, window: &Window, cx: &App) -> Menu {
    // Off, it takes no click and the keyboard skips it, as it looks.
    let off = why_not(point, window, cx).is_some();
    rows.separator().tall_item(
        PopupMenuItem::element(move |window, cx| item(point, window, cx))
            .icon(Icon::new(IconName::Undo2))
            .disabled(off)
            .on_click(move |_, window, cx| restore_to(point, window, cx)),
        // The reason's line under the label, when it shows.
        if off { REASON_LINE } else { 0 },
    )
}

/// The pixels the Restore item's reason takes under its label.
const REASON_LINE: u32 = 18;

/// Why `point` can't be restored now, if it can't.
pub(crate) fn why_not(point: RestorePoint, window: &Window, cx: &App) -> Option<Blocked> {
    let pruned = files(cx).is_some_and(|files| files.pruned(point.workspace, point.turn));
    blocked(
        window.is_action_available(&RestoreCheckpoint, cx),
        window.is_action_available(&AttachFolder, cx),
        pruned,
    )
}

/// The Restore item's label, and its reason under it while it is off.
fn item(point: RestorePoint, window: &Window, cx: &App) -> impl IntoElement + use<> {
    let why = why_not(point, window, cx);
    let muted = cx.theme().muted_foreground;
    v_flex()
        .child(
            div()
                .when(why.is_some(), |label| label.text_color(muted))
                .child(words::RESTORE_ITEM),
        )
        .when_some(why, |item, why| {
            item.child(
                div()
                    .max_w(px(280.))
                    .text_small()
                    .text_color(muted)
                    .child(words::blocked(why)),
            )
        })
}

/// Restore files to before `point`'s turn was picked: Restore
/// Checkpoint… runs with it, unless it can't be restored now.
pub(crate) fn restore_to(point: RestorePoint, window: &mut Window, cx: &mut App) {
    if why_not(point, window, cx).is_some() {
        return;
    }
    set_pending(Some((point.workspace, point.turn)), cx);
    window.dispatch_action(Box::new(RestoreCheckpoint), cx);
    // Runs after the dispatch: whatever no handler took goes.
    cx.defer(|cx| set_pending(None, cx));
}

/// Runs one of Builder C's commands on the selected Workspace's open tab.
pub(crate) fn run(
    id: AgentCommand,
    app: &Entity<AppState>,
    chat: &Entity<ChatTabsView>,
    window: &mut Window,
    cx: &mut App,
) {
    match id {
        AgentCommand::RestoreCheckpoint => restore(app, chat, window, cx),
        AgentCommand::AttachFolder => {
            if let Some(composer) = composer(chat, cx) {
                pick_to_attach(&composer, window, cx);
            }
        }
        AgentCommand::LinkDirectory => {
            if let Some(composer) = composer(chat, cx) {
                pick_to_link(&composer, window, cx);
            }
        }
        AgentCommand::TogglePlanMode
        | AgentCommand::ToggleAfkMode
        | AgentCommand::ApprovePlan
        | AgentCommand::RefinePlan
        | AgentCommand::HandOffPlan
        | AgentCommand::OpenPlan
        | AgentCommand::ShowComputeQueue => {
            tracing::warn!(?id, "Builder A's command reached Builder C's run");
        }
    }
}

/// The open tab's composer.
fn composer(chat: &Entity<ChatTabsView>, cx: &App) -> Option<Entity<ComposerState>> {
    chat.read(cx).current()?.read(cx).composer().cloned()
}

/// The open tab's Session, when its Harness can branch it.
fn branchable(chat: &Entity<ChatTabsView>, cx: &App) -> Option<SessionId> {
    let composer = composer(chat, cx)?;
    let timeline = composer.read(cx).timeline()?.read(cx);
    timeline
        .detail()
        .is_some_and(|detail| detail.can_branch)
        .then(|| timeline.session())
}

/// Restore Checkpoint…: the dialog of the prompt whose item was picked
/// (its row is the open tab's), else the picker of the selected Workspace.
fn restore(app: &Entity<AppState>, chat: &Entity<ChatTabsView>, window: &mut Window, cx: &mut App) {
    let branchable = branchable(chat, cx);
    match take_pending(cx) {
        Some(point) => {
            dialog::open_restore(app.clone(), point, None, branchable.is_some(), window, cx);
        }
        None => {
            if let Some(workspace) = app.read(cx).selected() {
                dialog::open_picker(app.clone(), workspace, branchable, window, cx);
            }
        }
    }
}
