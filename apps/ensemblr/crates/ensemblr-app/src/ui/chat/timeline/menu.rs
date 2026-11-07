//! What a right click on a row's text offers (06-agents §Right-clicking
//! text; Concierge's `ui/task_view/menu.rs`): Copy, for what was selected
//! when the menu opened, since the press on Copy clears the selection;
//! Select All, the text under the pointer; and on a prompt, Branch from here
//! when the Harness can branch. Branching goes through the client.

use ensemblr_core::timeline::TimelineSeq;
use ensemblr_ui::menu::{Menu, Row};
use gpui::base::TextSelection;
use gpui::{App, ClipboardItem, Div, Entity, IntoElement, Stateful, Window};
use gpui_component::input::Copy;
use gpui_component::menu::ContextMenuExt as _;
use gpui_component::text::TextViewState;
use gpui_component::{Icon, IconName};

use super::row;
use crate::state::chat::timeline::SessionTimeline;
use crate::strings::chat::timeline as words;
use crate::ui::agent::files::RestorePoint;

/// Lucide's branch (ISC licence, `crates/ensemblr-ui/assets/icons/LICENSE-LUCIDE`).
const GIT_BRANCH: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><line x1="6" x2="6" y1="3" y2="15"/><circle cx="18" cy="6" r="3"/><circle cx="6" cy="18" r="3"/><path d="M18 9a9 9 0 0 1-9 9"/></svg>"##;

/// `element`, whose right click opens the text menu for `text`, with Branch
/// from here at `branching` and phase 11's Restore item at `restoring`.
pub(super) fn with_menu(
    element: Stateful<Div>,
    text: Entity<TextViewState>,
    branching: Option<(Entity<SessionTimeline>, TimelineSeq)>,
    restoring: Option<RestorePoint>,
) -> impl IntoElement {
    element.context_menu(move |menu, window, cx| {
        let selected = TextSelection::selected_text(window, cx).trim().to_owned();
        let text = text.clone();
        let rows = Menu::new()
            .row(
                Row::new(words::COPY)
                    .icon(IconName::Copy)
                    .shortcut(Box::new(Copy))
                    .disabled(selected.is_empty())
                    .on_click(move |_, _, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(selected.clone()));
                    }),
            )
            // No chord: nothing binds ⌘A to a transcript's text.
            .row(Row::new(words::SELECT_ALL).on_click(move |_, _, cx| {
                text.update(cx, TextViewState::select_all);
            }));
        let rows = match branching.clone() {
            Some((timeline, seq)) => rows.separator().row(
                Row::new(words::BRANCH)
                    .icon(Icon::default().data(GIT_BRANCH))
                    .disabled(timeline.read(cx).branching())
                    .on_click(move |_, window, cx| branch(&timeline, seq, window, cx)),
            ),
            None => rows,
        };
        let rows = match restoring {
            Some(point) => crate::ui::agent::files::restore_item(rows, point, window, cx),
            None => rows,
        };
        rows.build(menu, window, cx)
    })
}

/// Branches `timeline`'s Session at its prompt `seq`
/// (`state::chat::branch`): its tab opens at once, and a refusal is said
/// under the prompt.
pub(super) fn branch(
    timeline: &Entity<SessionTimeline>,
    seq: TimelineSeq,
    window: &mut Window,
    cx: &mut App,
) {
    if let Some(app) = row::app(cx) {
        crate::state::chat::branch::start(&app, timeline, seq, window.window_handle(), cx);
    }
}
