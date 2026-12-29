//! The right panel (DL §3.1; plan §3.3): a 36 px strip of four tabs, Agents,
//! All files, Changes and Checks, on the shared tab strip, in line with the
//! chat's, and the tab that shows. The pull request's band sits in the
//! title band (ADR 0155). Each tab is a view of its own, so a change to the
//! Checks tab draws nothing in Changes. The tab is remembered per
//! Workspace. A tab is its icon, its label and what trails it: the Agents
//! tab counts the Sessions that are open, the Changes tab its files, and the
//! Checks tab wears the pull request's mark.
//!
//! `model::review::strip` lays the strip out for the width the Main window
//! gives the panel (ADR 0291). Up to 560 px the tabs fill the strip and the
//! shown tab's tools float over the top of its content on one island, the
//! same size and in the same place on every tab (ADR 0313); the content
//! starts below it and scrolls under it. On a wider panel the tabs keep to the left,
//! and the tools sit at the strip's end once every label and all of them
//! fit. While the labels don't fit, the tabs behind keep their icon and what
//! trails it, named in a tooltip, and the shown tab keeps its label.

use ensemblr_core::review::DiffSource;
use ensemblr_ui::focus::ring_when_on;
use ensemblr_ui::tab_strip;
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, StatefulInteractiveElement as _, Styled as _, Subscription, Window,
    div, px,
};
use gpui_component::{ActiveTheme as _, Icon, h_flex, v_flex};

use super::agents::AgentsTab;
use super::changes::ChangesTab;
use super::checks::ChecksTab;
use super::files::FilesTab;
use super::{parts, worktree_picker};
use crate::model::layout::RIGHT_MIN;
use crate::model::review::PanelTab;
use crate::model::review::strip::{self, COMPACT_GAP, COMPACT_PAD, StripLayout, Trailing};
use crate::state::review::ReviewState;
use crate::strings::review::panel as words;
use crate::ui::chat::view::ChatTabsView;
use crate::ui::focus_set::FocusSet;
use crate::ui::status_mark::TAB_ICON;

/// The right panel: its four tabs and the one that shows.
pub(crate) struct RightPanel {
    review: Entity<ReviewState>,
    agents: Entity<AgentsTab>,
    files: Entity<FilesTab>,
    changes: Entity<ChangesTab>,
    checks: Entity<ChecksTab>,
    tab_focus: FocusSet<PanelTab>,
    /// The panel's width, as the Main window gives it before the panel
    /// draws.
    width: f32,
    /// The Agents tab's open and closed counts as the strip and the tools last
    /// drew them.
    agents_count: (usize, usize),
    _subscriptions: Vec<Subscription>,
}

/// A tab's icon.
const fn icon(tab: PanelTab) -> &'static str {
    match tab {
        PanelTab::Agents => "icons/bot.svg",
        PanelTab::AllFiles => "icons/folder.svg",
        PanelTab::Changes => "icons/file-diff.svg",
        PanelTab::Checks => "icons/list-checks.svg",
    }
}

impl RightPanel {
    /// The panel for `review`, its Agents tab opening Sessions in `chat`.
    /// The strip observes Agents separately and redraws when its count changes.
    pub(crate) fn new(
        review: Entity<ReviewState>,
        chat: Entity<ChatTabsView>,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let agents = cx.new(|cx| AgentsTab::new(review.clone(), chat, cx));
        let counts = |agents: &AgentsTab| (agents.open_count(), agents.closed_count());
        let agents_count = counts(agents.read(cx));
        let files = cx.new(|cx| FilesTab::new(review.clone(), cx));
        let changes = cx.new(|cx| ChangesTab::new(review.clone(), cx));
        let checks = cx.new(|cx| ChecksTab::new(review.clone(), cx));
        let subscriptions = vec![
            cx.observe(&review, |_, _, cx| cx.notify()),
            cx.observe(&agents, move |this, agents, cx| {
                let count = counts(agents.read(cx));
                if this.agents_count != count {
                    this.agents_count = count;
                    cx.notify();
                }
            }),
        ];
        Self {
            review,
            agents,
            files,
            changes,
            checks,
            tab_focus: FocusSet::default(),
            width: RIGHT_MIN,
            agents_count,
            _subscriptions: subscriptions,
        }
    }

    /// The panel is `width` wide from now on: where its tools go and which
    /// tabs keep their label follow.
    pub(crate) fn resized(&mut self, width: f32, cx: &mut Context<'_, Self>) {
        self.width = width;
        cx.notify();
    }

    /// The tools of the `shown` tab, `floating` or in the strip; none for a
    /// tab without any now.
    fn tools(&self, shown: PanelTab, floating: bool, cx: &App) -> Option<AnyElement> {
        match shown {
            PanelTab::Changes => super::changes::tools(&self.changes, floating, cx),
            PanelTab::Checks => super::checks::tools(&self.checks, floating, cx),
            PanelTab::Agents => super::agents::tools(&self.agents, floating, cx),
            PanelTab::AllFiles => Some(super::files::tools(&self.files, floating, cx)),
        }
    }

    /// The room the `shown` tab's tools need in the strip, a `source` other
    /// than All changes showing as a chip.
    fn tools_need(&self, shown: PanelTab, source: DiffSource, cx: &App) -> f32 {
        strip::tools_room(shown, source != DiffSource::AllChanges)
            + self.tools_extra(shown, source, cx)
    }

    /// The room the tools take beyond the guess while All files or Changes
    /// shows: a source chip's label longer than it, and the worktree picker
    /// while the Workspace has a Child worktree.
    fn tools_extra(&self, shown: PanelTab, source: DiffSource, cx: &App) -> f32 {
        if !matches!(shown, PanelTab::Changes | PanelTab::AllFiles) {
            return 0.;
        }
        let state = self.review.read(cx);
        let chip = match (shown, source) {
            (PanelTab::Changes, DiffSource::Uncommitted) => Some(words::UNCOMMITTED_SHORT.get()),
            _ => None,
        };
        let picker = state
            .shown()
            .workspace
            .and_then(|workspace| worktree_picker::label(state, workspace, cx));
        strip::tools_extra(chip, picker.as_deref())
    }

    /// What follows `tab`'s label, and its width: a count, the pull
    /// request's mark, or nothing.
    fn trailing(&self, tab: PanelTab, cx: &App) -> (Trailing, Option<AnyElement>) {
        let state = self.review.read(cx);
        match tab {
            PanelTab::Agents => count(self.agents.read(cx).open_count(), cx),
            PanelTab::Changes => count(
                state
                    .shown()
                    .changes
                    .as_ref()
                    .map_or(0, |list| list.files.len()),
                cx,
            ),
            PanelTab::Checks => match pill(&self.review, cx).and_then(parts::pr_mark) {
                Some((shape, tone)) => (
                    Trailing::Mark,
                    Some(ensemblr_ui::status_mark::mark(shape, tone, cx)),
                ),
                None => (Trailing::Nothing, None),
            },
            PanelTab::AllFiles => (Trailing::Nothing, None),
        }
    }

    /// One tab of the strip laid out as `strip`: its icon, its label unless
    /// it gave it up, and what trails it, `width` wide. A tab that gave its
    /// label up is named in its tooltip; a labelled one keeps room for its
    /// icon and trailing content. Stretched tabs share what the strip has
    /// left evenly, their content centred. Each tab is reachable by keyboard
    /// at either width in `window`.
    fn tab(
        &mut self,
        tab: PanelTab,
        shown: PanelTab,
        strip: StripLayout,
        (width, trailing): (Trailing, Option<AnyElement>),
        window: &Window,
        cx: &mut App,
    ) -> impl IntoElement + use<> {
        let focus = self.tab_focus.of(tab, cx).tab_stop(true);
        let active = tab == shown;
        let name = words::tab(tab);
        let compact = !strip.labelled && !active;
        let review = self.review.clone();
        let workspace = review.read(cx).shown().workspace;
        let ink = if active {
            cx.theme().foreground
        } else {
            cx.theme().muted_foreground
        };
        let element = tab_strip::tab(name, active, cx)
            .aria_label(name)
            .track_focus(&focus)
            .on_mouse_down(gpui::MouseButton::Left, |_, window, _| {
                window.prevent_default();
            })
            .child(
                Icon::default()
                    .path(icon(tab))
                    .size(px(TAB_ICON))
                    .text_color(ink)
                    .flex_none(),
            )
            .when(strip.stretched, |tab| tab.flex_grow(1.).justify_center())
            .when(compact, |tab| {
                tab.px(px(COMPACT_PAD)).gap(px(COMPACT_GAP)).tip(name)
            })
            .when(!compact, |tab| {
                tab.flex_shrink(1.)
                    .min_w(px(strip::least_width(width)))
                    .child(tab_strip::label(name, active, cx))
            })
            .children(trailing)
            .when(active, |tab| tab.child(tab_strip::underline(cx)))
            .on_click(move |_, _, cx| {
                if let Some(workspace) = workspace {
                    review.update(cx, |review, cx| {
                        review.update_view(workspace, |view| view.tab = tab, cx);
                    });
                }
            });
        ring_when_on(element, &focus, window, cx)
    }
}

/// A tab's count; nothing for none.
fn count(n: usize, cx: &App) -> (Trailing, Option<AnyElement>) {
    if n == 0 {
        return (Trailing::Nothing, None);
    }
    let shown = div()
        .text_small()
        .font_features(parts::tnum())
        .text_color(cx.theme().muted_foreground)
        .child(n.to_string())
        .into_any_element();
    (
        Trailing::Count(u32::try_from(n).unwrap_or(u32::MAX)),
        Some(shown),
    )
}

/// The pull request's pill: the Checks tab's view of it, else the
/// summary's.
fn pill(review: &Entity<ReviewState>, cx: &App) -> Option<ensemblr_core::review::pr::PrPill> {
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
    /// Draws the tab strip and the shown tab in `window`, the tab's tools at
    /// the strip's end or floating over the content. Floating, they paint
    /// after the content but come before it for Tab: the content is a tab
    /// group, whose stops follow those outside one. In both places nothing
    /// with an id is around them, so a tool's focus follows it from one to the
    /// other.
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let state = self.review.read(cx);
        if state.shown().workspace.is_none() {
            return v_flex()
                .size_full()
                .child(parts::quiet(words::NO_WORKSPACE, cx).pt_3())
                .into_any_element();
        }
        let (shown, source) = {
            let view = state.view();
            (view.tab, view.source)
        };
        let facts: Vec<(PanelTab, Trailing, Option<AnyElement>)> = PanelTab::ALL
            .into_iter()
            .map(|tab| {
                let (width, element) = self.trailing(tab, cx);
                (tab, width, element)
            })
            .collect();
        let widths: Vec<_> = facts
            .iter()
            .map(|(tab, width, _)| (words::tab(*tab), *width))
            .collect();
        let strip = strip::layout(self.width, self.tools_need(shown, source, cx), &widths);
        let tools = self.tools(shown, strip.floating, cx);
        let (floating, in_strip) = if strip.floating {
            (tools, None)
        } else {
            (None, tools)
        };
        if self.review.read(cx).tools_float() != floating.is_some() {
            self.review.update(cx, |review, cx| {
                review.set_tools_float(floating.is_some(), cx);
            });
        }
        let tabs: Vec<_> = facts
            .into_iter()
            .map(|(tab, width, element)| {
                self.tab(tab, shown, strip, (width, element), window, cx)
                    .into_any_element()
            })
            .collect();
        let body = match shown {
            PanelTab::Agents => self.agents.clone().into_any_element(),
            PanelTab::AllFiles => self.files.clone().into_any_element(),
            PanelTab::Changes => self.changes.clone().into_any_element(),
            PanelTab::Checks => self.checks.clone().into_any_element(),
        };
        v_flex()
            .size_full()
            .child(
                h_flex()
                    .flex_none()
                    .w_full()
                    .child(
                        tab_strip::strip("right-panel-tabs", cx)
                            .flex_1()
                            .min_w_0()
                            .children(tabs),
                    )
                    .children(in_strip.map(|tools| parts::strip_tools(tools, cx))),
            )
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(div().size_full().tab_group().child(body))
                    .children(floating.map(|tools| parts::floating_tools(tools, cx))),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests;
