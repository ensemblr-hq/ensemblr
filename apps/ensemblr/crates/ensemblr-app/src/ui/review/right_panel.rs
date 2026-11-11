//! The right panel (DL §3.1; plan §3.3): a 36 px strip of three tabs, All
//! files, Changes and Checks, on the shared tab strip, in line with the
//! chat's, and the tab that shows. The pull request's band sits in the
//! title band (ADR 0155). Each tab is a view of its own, so a change to the
//! Checks tab draws nothing in Changes. The tab is remembered per
//! Workspace. The Changes tab counts its files; the Checks tab wears the
//! pull request's mark. The shown tab's tools keep their width at the
//! strip's end; on a narrow panel the tabs' labels are cut short instead.

use ensemblr_ui::tab_strip;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render,
    StatefulInteractiveElement as _, Styled as _, Subscription, Window, div,
};
use gpui_component::{ActiveTheme as _, h_flex, v_flex};

use super::changes::ChangesTab;
use super::checks::ChecksTab;
use super::files::FilesTab;
use super::parts;
use crate::model::review::PanelTab;
use crate::state::review::ReviewState;
use crate::strings::review::panel as words;

/// The right panel: its three tabs and the one that shows.
pub(crate) struct RightPanel {
    review: Entity<ReviewState>,
    files: Entity<FilesTab>,
    changes: Entity<ChangesTab>,
    checks: Entity<ChecksTab>,
    _subscriptions: Vec<Subscription>,
}

impl RightPanel {
    /// The panel for `review`.
    pub(crate) fn new(review: Entity<ReviewState>, cx: &mut Context<'_, Self>) -> Self {
        let files = cx.new(|cx| FilesTab::new(review.clone(), cx));
        let changes = cx.new(|cx| ChangesTab::new(review.clone(), cx));
        let checks = cx.new(|cx| ChecksTab::new(review.clone(), cx));
        let subscriptions = vec![cx.observe(&review, |_, _, cx| cx.notify())];
        Self {
            review,
            files,
            changes,
            checks,
            _subscriptions: subscriptions,
        }
    }

    /// One tab of the strip.
    fn tab(&self, tab: PanelTab, shown: PanelTab, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let active = tab == shown;
        let review = self.review.clone();
        let state = review.read(cx);
        let trailing: Option<AnyElement> = match tab {
            PanelTab::Changes => state
                .shown()
                .changes
                .as_ref()
                .filter(|list| !list.files.is_empty())
                .map(|list| {
                    div()
                        .text_small()
                        .font_features(parts::tnum())
                        .text_color(cx.theme().muted_foreground)
                        .child(list.files.len().to_string())
                        .into_any_element()
                }),
            PanelTab::Checks => pill(&review, cx)
                .and_then(parts::pr_mark)
                .map(|(shape, tone)| ensemblr_ui::status_mark::mark(shape, tone, cx)),
            PanelTab::AllFiles => None,
        };
        let workspace = state.shown().workspace;
        tab_strip::tab(words::tab(tab), active, cx)
            // A narrow panel cuts the labels short, so the tools at the
            // strip's end keep their room instead of drawing over the tabs.
            .flex_shrink(1.)
            .min_w_0()
            .child(tab_strip::label(words::tab(tab), active, cx))
            .children(trailing)
            .when(active, |tab| tab.child(tab_strip::underline(cx)))
            .on_click(move |_, _, cx| {
                if let Some(workspace) = workspace {
                    review.update(cx, |review, cx| {
                        review.update_view(workspace, |view| view.tab = tab, cx);
                    });
                }
            })
    }
}

/// The pull request's pill: the Checks tab's view of it, else the
/// summary's.
fn pill(review: &Entity<ReviewState>, cx: &gpui::App) -> Option<ensemblr_core::review::pr::PrPill> {
    let state = review.read(cx);
    state
        .shown()
        .checks
        .as_ref()
        .and_then(|checks| checks.pill)
        .or_else(|| {
            let app = state.app().read(cx);
            state
                .shown()
                .workspace
                .and_then(|workspace| app.store().workspace(workspace))
                .and_then(|summary| summary.pr)
        })
}

impl Render for RightPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let state = self.review.read(cx);
        if state.shown().workspace.is_none() {
            return v_flex()
                .size_full()
                .child(parts::quiet(words::NO_WORKSPACE, cx).pt_3())
                .into_any_element();
        }
        let shown = state.view().tab;
        let tabs: Vec<_> = PanelTab::ALL
            .into_iter()
            .map(|tab| self.tab(tab, shown, cx).into_any_element())
            .collect();
        // The shown tab's tools sit at the strip's end: Changes' grouping
        // and source, Checks' pull request.
        let tools = match shown {
            PanelTab::Changes => super::changes::tools(&self.changes, cx),
            PanelTab::Checks => super::checks::tools(&self.checks, cx),
            PanelTab::AllFiles => None,
        };
        let body = match shown {
            PanelTab::AllFiles => self.files.clone().into_any_element(),
            PanelTab::Changes => self.changes.clone().into_any_element(),
            PanelTab::Checks => self.checks.clone().into_any_element(),
        };
        v_flex()
            .size_full()
            .child(
                tab_strip::strip("right-panel-tabs", cx)
                    .children(tabs)
                    .children(tools.map(|tools| {
                        // As wide as the tools at least: the tabs give way.
                        h_flex()
                            .flex_grow(1.)
                            .flex_shrink_0()
                            .justify_end()
                            .pr_2()
                            .child(tools)
                    })),
            )
            .child(div().flex_1().min_h_0().child(body))
            .into_any_element()
    }
}
