//! Shortcuts: the shortcut reference, the same table as the ⌘/ dialog (B's
//! `ui::shortcuts`), read-only (phase 15 §1.8, Builder C).

use ensemblr_ui::parts::Dense as _;
use gpui::{
    AnyView, App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render,
    Styled as _, Subscription, Window, div, px,
};
use gpui_component::input::{Input, InputEvent, InputState};
use gpui_component::{Icon, IconName, Sizable as _, v_flex};

use super::pane::PaneContext;
use crate::strings::settings_rows as words;

/// How wide the filter is.
const FILTER_WIDTH: f32 = 320.;

/// The pane.
pub(super) fn pane(context: &PaneContext, window: &mut Window, cx: &mut App) -> AnyView {
    let _ = context;
    cx.new(|cx| {
        let filter = cx.new(|cx| InputState::new(window, cx).placeholder(words::FILTER_SHORTCUTS));
        let changes = cx.subscribe(&filter, |_, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        });
        ShortcutsPane {
            filter,
            _changes: changes,
        }
    })
    .into()
}

/// Shortcuts, while it shows.
struct ShortcutsPane {
    filter: Entity<InputState>,
    _changes: Subscription,
}

impl std::fmt::Debug for ShortcutsPane {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ShortcutsPane").finish_non_exhaustive()
    }
}

impl Render for ShortcutsPane {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let filter = self.filter.read(cx).value().to_string();
        v_flex()
            .gap_3()
            .child(
                div().w(px(FILTER_WIDTH)).max_w_full().child(
                    Input::new(&self.filter)
                        .dense()
                        .cleanable(true)
                        .prefix(Icon::new(IconName::Search).small()),
                ),
            )
            .child(crate::ui::shortcuts::table(&filter, window, cx))
    }
}
