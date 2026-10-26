//! What a right click on a row's text offers (06-agents §Right-clicking
//! text; Concierge's `ui/task_view/menu.rs`): Copy, for what was selected
//! when the menu opened, since the press on Copy clears the selection;
//! Select All, the text under the pointer; and on a prompt, Branch from here
//! when the Harness can branch. Branching goes through the client.

use ensemblr_core::SessionId;
use ensemblr_core::timeline::TimelineSeq;
use gpui::base::TextSelection;
use gpui::{App, ClipboardItem, Div, Entity, IntoElement, Stateful, Window};
use gpui_component::input::{Copy, SelectAll};
use gpui_component::menu::{ContextMenuExt as _, PopupMenuItem};
use gpui_component::notification::Notification;
use gpui_component::text::TextViewState;
use gpui_component::{Icon, IconName, WindowExt as _};

use super::frame::{self, Drawn};
use crate::strings::chat::timeline as words;
use crate::strings::failures;
use crate::ui::agent::files::RestorePoint;

/// `element`, whose right click opens the text menu for `text`, with Branch
/// from here at `branching` and phase 11's Restore item at `restoring`.
pub(super) fn with_menu(
    element: Stateful<Div>,
    text: Entity<TextViewState>,
    branching: Option<(SessionId, TimelineSeq)>,
    restoring: Option<RestorePoint>,
) -> impl IntoElement {
    element.context_menu(move |menu, window, cx| {
        let selected = TextSelection::selected_text(window, cx).trim().to_owned();
        let text = text.clone();
        let menu = menu
            .item(
                PopupMenuItem::new(words::COPY)
                    .icon(IconName::Copy)
                    .action(Box::new(Copy))
                    .disabled(selected.is_empty())
                    .on_click(move |_, _, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(selected.clone()));
                    }),
            )
            .item(
                PopupMenuItem::new(words::SELECT_ALL)
                    .icon(Icon::empty())
                    .action(Box::new(SelectAll))
                    .on_click(move |_, _, cx| {
                        text.update(cx, TextViewState::select_all);
                    }),
            );
        let menu = match branching {
            Some((session, seq)) => menu.separator().item(
                PopupMenuItem::new(words::BRANCH)
                    .icon(Icon::from(Drawn::GitBranch))
                    .on_click(move |_, window, cx| branch(session, seq, window, cx)),
            ),
            None => menu,
        };
        match restoring {
            Some(point) => crate::ui::agent::files::restore_item(menu, point),
            None => menu,
        }
    })
}

/// Branches `session` at its prompt `seq` through the client; a refusal is
/// said in the window. Offline, nothing happens.
pub(super) fn branch(session: SessionId, seq: TimelineSeq, window: &mut Window, cx: &mut App) {
    let Some(app) = frame::app(cx) else {
        return;
    };
    let app = app.read(cx);
    let (Some(client), Some(io)) = (app.client().cloned(), app.io()) else {
        return;
    };
    let running = io.run(async move { client.branch_session(session, seq).await });
    let window = window.window_handle();
    cx.spawn(async move |cx| {
        let Some(Err(error)) = running.await else {
            return;
        };
        tracing::warn!(%error, "the daemon refused to branch");
        let text = failures::of(&error);
        let _closed = window.update(cx, |_, window, cx| {
            window.push_notification(Notification::error(text), cx);
        });
    })
    .detach();
}
