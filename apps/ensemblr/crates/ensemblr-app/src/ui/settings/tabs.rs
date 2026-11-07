//! The tab strip a Settings pane switches one card's content with, a tab
//! per Harness in Models and Harnesses: square tabs with the chosen one
//! underlined, the first label on the card's content edge.
//!
//! shortcut: a stand-in built on gpui-component's underline `TabBar`, the
//! shared tab strip the chat helper is adding to `ensemblr-ui` replaces it;
//! the call sites only name their tabs and what a click does.

use gpui::prelude::FluentBuilder as _;
use gpui::{Styled as _, px};
use gpui_component::Sizable as _;
use gpui_component::tab::{Tab, TabBar};

/// `tabs` in a strip, `chosen` underlined. The caller adds `on_click`.
pub(super) fn strip(
    id: &'static str,
    tabs: impl IntoIterator<Item = Tab>,
    chosen: Option<usize>,
) -> TabBar {
    TabBar::new(id)
        .underline()
        .small()
        .px(px(ensemblr_ui::space::CARD))
        .when_some(chosen, TabBar::selected_index)
        .children(tabs)
}
