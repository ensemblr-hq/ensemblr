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

use super::row;
use crate::strings::chat::timeline as words;
use crate::strings::failures;
use crate::ui::agent::files::RestorePoint;

/// Lucide's branch (ISC licence, `crates/ensemblr-ui/assets/icons/LICENSE-LUCIDE`).
const GIT_BRANCH: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><line x1="6" x2="6" y1="3" y2="15"/><circle cx="18" cy="6" r="3"/><circle cx="6" cy="18" r="3"/><path d="M18 9a9 9 0 0 1-9 9"/></svg>"##;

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
                    .icon(Icon::default().data(GIT_BRANCH))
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
    let Some(app) = row::app(cx) else {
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
