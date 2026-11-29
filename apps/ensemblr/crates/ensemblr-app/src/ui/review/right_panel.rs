//! The right panel (DL §3.1; plan §3.3): a 36 px strip of four tabs, Agents,
//! All files, Changes and Checks, on the shared tab strip, in line with the
//! chat's, and the tab that shows. The pull request's band sits in the
//! title band (ADR 0155). Each tab is a view of its own, so a change to the
//! Checks tab draws nothing in Changes. The tab is remembered per
//! Workspace. A tab is its icon, its label and what trails it: the Agents
//! tab counts the Sessions that are open, the Changes tab its files, and the
//! Checks tab wears the pull request's mark.
//!
//! The strip measures itself, and while the panel is too narrow for every
//! label and the shown tab's tools (`model::review::strip`), the tabs
//! behind keep their icon and what trails it, named in a tooltip, and the
//! shown tab keeps its label. The shown tab's tools keep their width at the
//! strip's end; a panel narrower still cuts the labels short instead.

use ensemblr_core::review::DiffSource;
use ensemblr_ui::focus::ring_when_on;
use ensemblr_ui::tab_strip;
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AppContext as _, Bounds, Context, Entity, InteractiveElement as _,
    IntoElement, ParentElement as _, Pixels, Render, StatefulInteractiveElement as _, Styled as _,
    Subscription, Window, canvas, div, px,
};
use gpui_component::{ActiveTheme as _, Icon, h_flex, v_flex};

use super::agents::AgentsTab;
use super::changes::ChangesTab;
use super::checks::ChecksTab;
use super::files::FilesTab;
use super::parts;
use crate::model::review::PanelTab;
use crate::model::review::strip::{
    self, COMPACT_GAP, COMPACT_PAD, Trailing, labels_fit, tools_room,
};
use crate::state::review::ReviewState;
use crate::strings::review::panel as words;
use crate::ui::chat::view::ChatTabsView;
use crate::ui::focus_set::FocusSet;
use crate::ui::review::agents::dialogs::live_children;
use crate::ui::status_mark::TAB_ICON;

/// How readily a labelled tab gives way, next to the tools' 1: so much more
/// that the shown tab cuts its label first, and only then a chip or the
/// worktree picker cuts theirs. A tool button never shrinks.
const TAB_SHRINK: f32 = 1000.;

/// The right panel: its four tabs and the one that shows.
pub(crate) struct RightPanel {
    review: Entity<ReviewState>,
    agents: Entity<AgentsTab>,
    files: Entity<FilesTab>,
    changes: Entity<ChangesTab>,
    checks: Entity<ChecksTab>,
    tab_focus: FocusSet<PanelTab>,
    /// The strip's width as it last drew; until it has drawn, every tab
    /// keeps its label.
    width: f32,
    /// The Agents tab's count as the strip last drew it.
    agents_count: usize,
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
        let agents_count = agents.read(cx).open_count();
        let files = cx.new(|cx| FilesTab::new(review.clone(), cx));
        let changes = cx.new(|cx| ChangesTab::new(review.clone(), cx));
        let checks = cx.new(|cx| ChecksTab::new(review.clone(), cx));
        let subscriptions = vec![
            cx.observe(&review, |_, _, cx| cx.notify()),
            cx.observe(&agents, |this, agents, cx| {
                let count = agents.read(cx).open_count();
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
            width: f32::MAX,
            agents_count,
            _subscriptions: subscriptions,
        }
    }

    /// The strip drew `width` wide: which tabs keep their label follows.
    fn resized(&mut self, width: f32, cx: &mut Context<'_, Self>) {
        if (self.width - width).abs() > 0.5 {
            self.width = width;
            cx.notify();
        }
    }

    /// The room Changes' tools take beyond the guess while Changes shows:
    /// a source chip's label longer than it, and the worktree picker while
    /// the Workspace has a Child worktree.
    fn changes_extra(&self, shown: PanelTab, source: DiffSource, cx: &App) -> f32 {
        if shown != PanelTab::Changes {
            return 0.;
        }
        let state = self.review.read(cx);
        let chip = match source {
            DiffSource::AllChanges | DiffSource::Commit { .. } => None,
            DiffSource::Uncommitted => Some(words::UNCOMMITTED_SHORT.get()),
        };
        let children = state
            .shown()
            .workspace
            .map(|workspace| live_children(state.app().read(cx), workspace))
            .unwrap_or_default();
        let picked = state
            .view()
            .worktree
            .and_then(|id| children.iter().find(|child| child.id == id))
            .map(|child| child.name.as_str());
        strip::changes_extra(chip, !children.is_empty(), picked)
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

    /// One tab of the strip: its icon, its label unless it gave it up, and
    /// what trails it, `width` wide. A tab that gave its label up is named
    /// in its tooltip; a labelled one keeps room for its icon and trailing
    /// content. Each tab is reachable by keyboard at either width in `window`.
    fn tab(
        &mut self,
        tab: PanelTab,
        shown: PanelTab,
        labelled: bool,
        (width, trailing): (Trailing, Option<AnyElement>),
        window: &Window,
        cx: &mut App,
    ) -> impl IntoElement + use<> {
        let focus = self.tab_focus.of(tab, cx).tab_stop(true);
        let active = tab == shown;
        let name = words::tab(tab);
        let compact = !labelled && !active;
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
            .when(compact, |tab| {
                tab.flex_none()
                    .px(px(COMPACT_PAD))
                    .gap(px(COMPACT_GAP))
                    .tip(name)
            })
            .when(!compact, |tab| {
                tab.flex_shrink(TAB_SHRINK)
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
    /// Draws the tab strip and the shown tab in `window`, with the tab's tools
    /// at the strip's end. When space is short, inactive tabs give up their
    /// labels. The strip's first child measures the room available.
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
        let chip = source != DiffSource::AllChanges;
        let widths: Vec<_> = facts
            .iter()
            .map(|(tab, width, _)| (words::tab(*tab), *width))
            .collect();
        let room = tools_room(shown, chip) + self.changes_extra(shown, source, cx);
        let labelled = labels_fit(self.width, room, &widths);
        let tabs: Vec<_> = facts
            .into_iter()
            .map(|(tab, width, element)| {
                self.tab(tab, shown, labelled, (width, element), window, cx)
                    .into_any_element()
            })
            .collect();
        let tools = match shown {
            PanelTab::Changes => super::changes::tools(&self.changes, cx),
            PanelTab::Checks => super::checks::tools(&self.checks, cx),
            PanelTab::Agents => super::agents::tools(&self.agents, cx),
            PanelTab::AllFiles => Some(super::files::tools(&self.files, cx)),
        };
        let body = match shown {
            PanelTab::Agents => self.agents.clone().into_any_element(),
            PanelTab::AllFiles => self.files.clone().into_any_element(),
            PanelTab::Changes => self.changes.clone().into_any_element(),
            PanelTab::Checks => self.checks.clone().into_any_element(),
        };
        let measured = cx.entity().downgrade();
        v_flex()
            .size_full()
            .child(
                tab_strip::strip("right-panel-tabs", cx)
                    .child(
                        canvas(
                            move |bounds: Bounds<Pixels>, _, cx| {
                                let width = f32::from(bounds.size.width);
                                let _gone = measured.update(cx, |this, cx| {
                                    this.resized(width, cx);
                                });
                            },
                            |_, (), _, _| {},
                        )
                        .absolute()
                        .top_0()
                        .left_0()
                        .size_full(),
                    )
                    .children(tabs)
                    .children(tools.map(|tools| {
                        h_flex()
                            .flex_grow(1.)
                            .min_w_0()
                            .flex_shrink(1.)
                            .justify_end()
                            .pr_2()
                            .child(tools)
                    })),
            )
            .child(div().flex_1().min_h_0().child(body))
            .into_any_element()
    }
}
