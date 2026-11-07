//! The right panel (DL §3.1; plan §3.3): a 36 px strip of three tabs,
//! All files, Changes and Checks, Concierge's underline tabs, and the tab
//! that shows. Each tab is a view of its own, so a change to the Checks
//! tab draws nothing in Changes. The tab is remembered per Workspace. The
//! Changes tab counts its files; the Checks tab wears the pull request's
//! mark, so a pull request ready to merge shows its blue diamond even
//! while another tab is open.

use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::{
    AnyElement, AppContext as _, Context, Entity, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, StatefulInteractiveElement as _, Styled as _, Subscription, Window,
    div, px,
};
use gpui_component::{ActiveTheme as _, h_flex, v_flex};

use super::changes::ChangesTab;
use super::checks::ChecksTab;
use super::files::FilesTab;
use super::parts;
use crate::model::review::PanelTab;
use crate::state::review::ReviewState;
use crate::strings::review::panel as words;
use crate::ui::status_mark::status_mark;

/// The strip's height (DL §2.8).
const STRIP: f32 = 36.;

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
                .map(|mark| status_mark(mark, cx).into_any_element()),
            PanelTab::AllFiles => None,
        };
        let workspace = state.shown().workspace;
        let (fg, muted) = (cx.theme().foreground, cx.theme().muted_foreground);
        h_flex()
            .id(words::tab(tab))
            .h_full()
            .px_2()
            .gap_2()
            .items_center()
            .border_b_2()
            .border_color(if active {
                fg
            } else {
                gpui::transparent_black()
            })
            .text_body()
            .font_weight(if active {
                FontWeight::MEDIUM
            } else {
                FontWeight::NORMAL
            })
            .text_color(if active { fg } else { muted })
            .hover(|style| style.text_color(fg))
            .cursor_pointer()
            .child(words::tab(tab))
            .children(trailing)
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
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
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
        // The pull request's tools sit at the strip's end while Checks shows.
        let tools = (shown == PanelTab::Checks)
            .then(|| super::checks::tools(&self.checks, cx))
            .flatten();
        let body = match shown {
            PanelTab::AllFiles => self.files.clone().into_any_element(),
            PanelTab::Changes => self.changes.clone().into_any_element(),
            PanelTab::Checks => self.checks.clone().into_any_element(),
        };
        v_flex()
            .size_full()
            .child(
                parts::hairline_bottom(h_flex(), window, cx)
                    .h(px(STRIP))
                    .flex_none()
                    .px_2()
                    .gap_1()
                    .children(tabs)
                    .children(
                        tools.map(|tools| h_flex().flex_1().min_w_0().justify_end().child(tools)),
                    ),
            )
            .child(div().flex_1().min_h_0().child(body))
            .into_any_element()
    }
}
