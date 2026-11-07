//! The bar of tabs under the header, each with the dot that says it holds
//! something unsaved, red when it holds something Save would refuse.

use ensemblr_ui::tab_strip;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    Context, IntoElement, ParentElement as _, StatefulInteractiveElement as _, Styled as _, div, px,
};
use gpui_component::ActiveTheme as _;

use super::{AutomationView, INSET};
use crate::model::automations::tabs::{AutomationTab, Mark};

/// How wide a tab's dot is.
const DOT: f32 = 6.;

impl AutomationView {
    pub(super) fn tab_bar(&self, cx: &Context<'_, Self>) -> impl IntoElement {
        let model = self.model.read(cx);
        let theme = cx.theme();
        let tabs = AutomationTab::ALL.map(|tab| {
            let dot = model.mark(tab).map(|mark| {
                let color = match mark {
                    Mark::Unsaved => theme.muted_foreground,
                    Mark::Invalid => theme.danger,
                };
                div().size(px(DOT)).flex_none().rounded_full().bg(color)
            });
            let active = tab == self.tab;
            tab_strip::tab(tab.label(), active, cx)
                .child(tab_strip::label(tab.label(), active, cx))
                .children(dot)
                .when(active, |row| row.child(tab_strip::underline(cx)))
                .on_click(cx.listener(move |this, _, window, cx| this.show_tab(tab, window, cx)))
        });
        // The first label lines up with the Automation's name.
        tab_strip::strip("automation-tabs", cx)
            .pl(px(INSET - tab_strip::TAB_PAD))
            .children(tabs)
    }
}
