//! The bar of tabs under the header, each with the dot that says it holds
//! something unsaved, red when it holds something Save would refuse.

use gpui::{Context, IntoElement, Styled as _, div, px};
use gpui_component::tab::{Tab, TabBar};
use gpui_component::{ActiveTheme as _, Sizable as _};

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
            let tab = Tab::new().label(tab.label());
            match dot {
                Some(dot) => tab.suffix(dot),
                None => tab,
            }
        });
        TabBar::new("automation-tabs")
            .underline()
            .small()
            .px(px(INSET))
            .selected_index(self.tab.index())
            .children(tabs)
            .on_click(cx.listener(|this, index: &usize, window, cx| {
                if let Some(tab) = AutomationTab::at(*index) {
                    this.show_tab(tab, window, cx);
                }
            }))
    }
}
