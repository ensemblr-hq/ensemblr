//! What a right click on a row's text offers (06-agents §Right-clicking
//! text; Concierge's `ui/task_view/menu.rs`): Copy, for what was selected
//! when the menu opened, since the press on Copy clears the selection;
//! Select All, the text under the pointer; and on a prompt, Branch from here
//! when the Harness can branch. Branching goes through the client.

use ensemblr_core::timeline::TimelineSeq;
use ensemblr_ui::menu::{Menu, Row};
use ensemblr_ui::timeline::GIT_BRANCH;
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
