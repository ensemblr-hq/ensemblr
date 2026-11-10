//! The right panel (DL §3.1; plan §3.3): the pull request's status band
//! over a 36 px strip of three tabs, All files, Changes and Checks, on the
//! shared tab strip, and the tab that shows. The band shows whichever tab
//! is in front, for a GitHub repository; outside GitHub its one line shows
//! on Checks alone. Each tab is a view of its own, so a change to the
//! Checks tab draws nothing in Changes. The tab is remembered per
//! Workspace. The Changes tab counts its files; the Checks tab wears the
//! pull request's mark.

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
    /// The band last drew with the Workspace's agents inside a turn.
    working: bool,
    _subscriptions: Vec<Subscription>,
}

impl RightPanel {
    /// The panel for `review`.
    pub(crate) fn new(review: Entity<ReviewState>, cx: &mut Context<'_, Self>) -> Self {
        let files = cx.new(|cx| FilesTab::new(review.clone(), cx));
        let changes = cx.new(|cx| ChangesTab::new(review.clone(), cx));
        let checks = cx.new(|cx| ChecksTab::new(review.clone(), cx));
        let app = review.read(cx).app().clone();
        let subscriptions = vec![
            cx.observe(&review, |_, _, cx| cx.notify()),
            // Every daemon update notifies the app: draw again only when
            // the band's spinner comes or goes.
            cx.observe(&app, |this: &mut Self, _, cx| {
                if agents_working(&this.review, cx) != this.working {
                    cx.notify();
                }
            }),
        ];
        Self {
            review,
            files,
            changes,
            checks,
            working: false,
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

/// Whether one of the shown Workspace's agents is inside a turn: the band's
/// action waits.
pub(crate) fn agents_working(review: &Entity<ReviewState>, cx: &gpui::App) -> bool {
    let state = review.read(cx);
    state
        .shown()
        .workspace
        .is_some_and(|workspace| state.app().read(cx).store().turns_running(workspace))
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
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        self.working = agents_working(&self.review, cx);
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
        // Outside GitHub the band's one line says so on Checks alone.
        let checks = self.review.read(cx).shown().checks.clone();
        let band = (shown == PanelTab::Checks
            || checks.as_ref().is_none_or(|checks| checks.github))
        .then(|| super::checks::pinned(&self.review, checks.as_deref(), self.working, window, cx));
        v_flex()
            .size_full()
            .children(band)
            .child(
                tab_strip::strip("right-panel-tabs", cx)
                    .children(tabs)
                    .children(tools.map(|tools| {
                        h_flex()
                            .flex_1()
                            .min_w_0()
                            .justify_end()
                            .pr_2()
                            .child(tools)
                    })),
            )
            .child(div().flex_1().min_h_0().child(body))
            .into_any_element()
    }
}
