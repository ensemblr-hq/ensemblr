//! The Main window (phase 7, Builder A; the design language, §3): the
//! title band over the sidebar and the content panel, which holds the
//! centre (the selected Workspace's chat tabs from phase 8, the Board or
//! History), the right panel and, under both, the dock. It keeps one focus
//! handle, so a key always reaches the window's handlers, cycles the
//! regions with F6 and closes the nearest layer with Escape.
//!
//! Each region is its own view, embedded with `.cached(..)` ([`region`]):
//! GPUI draws the whole window on any notify, and while an agent streams
//! that is every frame, so a region draws again only when its own view
//! notifies (phase 8, the plan's §3.5; the input-latency budget rests on
//! it). A region view must therefore notify itself whenever what it shows
//! changes; none may count on this window drawing it.
//!
//! - `title_band`: what the band holds, on `ensemblr_ui::title_bar`.
//! - `centre`: what the centre shows for the connection and the view, and
//!   its empty, loading and error states.
//! - `panels`: the right panel, whose tabs arrive with phase 10. The dock
//!   is `ui::dock`'s, a region of its own (phase 9).
//! - `overlay`: Settings and the wizard, which cover the body (phase 15).
//! - `star`: when the invite to star the repository opens (ADR 0286).

mod centre;
mod overlay;
mod panels;
mod star;
#[cfg(test)]
mod tests;
mod title_band;
mod work_state;

use ensemblr_ui::chrome;
use ensemblr_ui::title_bar::Chrome;
use ensemblr_ui::type_ramp::TypeRamp as _;
use ensemblr_ui::window_frame;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, AnyView, AppContext as _, Context, DismissEvent, Entity, FocusHandle,
    Focusable as _, InteractiveElement as _, IntoElement, ParentElement as _, Render,
    StyleRefinement, Styled as _, Subscription, Window, div, px,
};
use gpui_component::menu::PopupMenu;
use gpui_component::{ActiveTheme as _, WindowExt as _, h_flex, v_flex};

use crate::app::window::place_known;
use crate::command::agent::handlers as agent_handlers;
use crate::command::chat::handlers as chat_handlers;
use crate::command::cutover::handlers as cutover_handlers;
use crate::command::environments::handlers as environment_handlers;
use crate::command::integrations::handlers as integrations_handlers;
use crate::command::{
    CommandId, Ctx, Dismiss, NextRegion, PreviousRegion, WINDOW_CONTEXT, handlers, menus,
};
use crate::model::layout::{self, Regions};
use crate::model::work_state::Standing;
use crate::model::{Connection, View};
use crate::state::app::AppState;
use crate::state::layout::{Layout, SavedWindow};
use crate::state::review::ReviewState;
use crate::ui::board::BoardView;
use crate::ui::chat::view::ChatTabsView;
use crate::ui::dock::{self, DockView};
use crate::ui::history::HistoryView;
use crate::ui::integrations::issues::IssuesView;
use crate::ui::lockup::Lockup;
use crate::ui::review::RightPanel;
use crate::ui::sidebar::Sidebar;
use panels::Side;

/// A region F6 moves to, in the order it moves (the design language,
/// §4.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Area {
    Sidebar,
    Centre,
    RightPanel,
    Dock,
}

impl Area {
    const ALL: [Self; 4] = [Self::Sidebar, Self::Centre, Self::RightPanel, Self::Dock];
}

/// One `T` for each [`Area`].
#[derive(Default)]
struct Areas<T> {
    sidebar: T,
    centre: T,
    right_panel: T,
    dock: T,
}

impl<T> Areas<T> {
    /// `area`'s.
    const fn of(&self, area: Area) -> &T {
        match area {
            Area::Sidebar => &self.sidebar,
            Area::Centre => &self.centre,
            Area::RightPanel => &self.right_panel,
            Area::Dock => &self.dock,
        }
    }

    /// `area`'s, to change.
    const fn of_mut(&mut self, area: Area) -> &mut T {
        match area {
            Area::Sidebar => &mut self.sidebar,
            Area::Centre => &mut self.centre,
            Area::RightPanel => &mut self.right_panel,
            Area::Dock => &mut self.dock,
        }
    }
}

/// The Main window's root view.
pub(crate) struct MainWindow {
    app: Entity<AppState>,
    layout: Entity<Layout>,
    chrome: Chrome,
    /// The chrome is the real window's, so it follows it (full screen on
    /// macOS drops the lights' reserve); a snapshot's stays as it was given.
    follows_window: bool,
    sidebar: Entity<Sidebar>,
    board: Entity<BoardView>,
    chat: Entity<ChatTabsView>,
    history: Entity<HistoryView>,
    issues: Entity<IssuesView>,
    /// The dock, under the centre and the right panel (phase 9).
    dock: Entity<DockView>,
    /// The review side: the shown Workspace's changes, comments and pull
    /// request (phase 10), and the right panel that shows them.
    review: Entity<ReviewState>,
    right_panel: Entity<RightPanel>,
    /// The right panel's width as this window last gave it.
    right_width: Option<f32>,
    /// The welcome screen's lockup, its own view so it reads the window's
    /// scale.
    lockup: Entity<Lockup>,
    /// The window's own focus, where the keyboard goes when nothing else
    /// has it, so window-scope commands always reach their handlers.
    focus: FocusHandle,
    /// Each region's focus, and what had the keyboard there last.
    areas: Areas<FocusHandle>,
    last: Areas<Option<FocusHandle>>,
    /// The Linux title band's menu, while it is open.
    main_menu: Option<Entity<PopupMenu>>,
    /// Settings and the wizard, while one shows (phase 15).
    overlays: overlay::Overlays,
    /// The no-daemon screen shows the log's last lines.
    log_details: bool,
    _subscriptions: Vec<Subscription>,
}

impl MainWindow {
    /// The window for `app`, laid out as `layout` says, in `chrome`: the
    /// window's own on a real window, the snapshot's in a snapshot.
    /// Uses `cx` to construct the view and subscribe to Window and layout
    /// changes. Activation refreshes GitHub, and lost focus returns to the
    /// review or Main window.
    pub(crate) fn new(
        app: Entity<AppState>,
        layout: Entity<Layout>,
        chrome: Chrome,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        window_frame::round(window, cx);
        let sidebar = cx.new(|cx| Sidebar::new(app.clone(), layout.clone(), cx));
        let board = cx.new(|cx| BoardView::new(app.clone(), cx));
        let chat = cx.new(|cx| ChatTabsView::new(app.clone(), &layout, cx));
        let history = cx.new(|cx| HistoryView::new(app.clone(), cx));
        let issues = cx.new(|cx| IssuesView::new(app.clone(), layout.clone(), cx));
        let dock = cx.new(|cx| DockView::new(app.clone(), layout.clone(), window, cx));
        let review = cx.new(|cx| ReviewState::new(app.clone(), cx).laid_out_by(layout.clone(), cx));
        let right_panel = cx.new(|cx| RightPanel::new(review.clone(), chat.clone(), cx));
        chat.update(cx, |chat, cx| chat.follow_review(review.clone(), cx));
        crate::ui::environments::askpass::serve(&app, window, cx);
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        let subscriptions = vec![
            cx.observe(&app, |_, _, cx| cx.notify()),
            crate::ui::integrations::linear::script::ask_when_refused(&app, window, cx),
            cx.observe(&layout, |_, _, cx| cx.notify()),
            cx.observe(&review, {
                let mut seen = None;
                move |_, review, cx| {
                    let now = (
                        review.read(cx).view().tab == crate::model::review::PanelTab::Checks,
                        crate::ui::review::pr_band::seen(&review, cx),
                    );
                    if seen.as_ref() != Some(&now) {
                        seen = Some(now);
                        cx.notify();
                    }
                }
            }),
            cx.observe_window_bounds(window, |this, window, cx| this.keep_bounds(window, cx)),
            cx.on_focus_lost(window, Self::restore_focus),
            cx.on_focus_in(&focus, window, |this, _, cx| {
                if this.app.read(cx).cutover_needs_frame() {
                    cx.notify();
                }
            }),
            cx.observe_window_activation(window, |this, window, cx| {
                let active = window.is_window_active();
                this.app
                    .update(cx, |app, cx| app.set_window_active(active, cx));
                this.review.update(cx, ReviewState::report_visibility);
            }),
        ];
        app.update(cx, |app, cx| {
            app.set_window_active(window.is_window_active(), cx);
        });
        let subscriptions = subscriptions
            .into_iter()
            .chain(Self::watch_for_star_invite(&app, window, cx))
            .collect();
        Self {
            app,
            layout,
            follows_window: chrome == Chrome::of(window),
            chrome,
            sidebar,
            board,
            chat,
            history,
            issues,
            dock,
            review,
            right_panel,
            right_width: None,
            lockup: cx.new(|_| Lockup),
            focus,
            areas: Areas {
                sidebar: cx.focus_handle(),
                centre: cx.focus_handle(),
                right_panel: cx.focus_handle(),
                dock: cx.focus_handle(),
            },
            last: Areas::default(),
            main_menu: None,
            overlays: overlay::Overlays::default(),
            log_details: false,
            _subscriptions: subscriptions,
        }
    }

    /// The sidebar, for the bench to type into its filter and the scenes
    /// to open its menus.
    #[cfg(any(test, feature = "bench", feature = "ui-snapshots"))]
    pub(crate) const fn sidebar(&self) -> &Entity<Sidebar> {
        &self.sidebar
    }

    /// The chat tabs, for the bench to open a transcript and type into the
    /// composer (phase 8).
    #[cfg(any(test, feature = "bench", feature = "ui-snapshots"))]
    pub(crate) const fn chat(&self) -> &Entity<ChatTabsView> {
        &self.chat
    }

    /// The dock, for the snapshots to show terminals in and the tests to
    /// open.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) const fn dock(&self) -> &Entity<DockView> {
        &self.dock
    }

    /// The app's state, for a scene to add to what another scene built.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) const fn app(&self) -> &Entity<AppState> {
        &self.app
    }

    /// History, for the scenes to tick its rows.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) const fn history(&self) -> &Entity<HistoryView> {
        &self.history
    }

    /// The window's layout, for a terminal chip to open the Dock on its
    /// terminal.
    pub(crate) const fn layout(&self) -> &Entity<Layout> {
        &self.layout
    }

    /// The review side, for the bench to open a diff, the scenes to fill
    /// the right panel (phase 10) and phase 11's views to open a file in a
    /// preview tab.
    pub(crate) const fn review(&self) -> &Entity<ReviewState> {
        &self.review
    }

    /// Keeps the window's size, maximized state and, where the platform
    /// reports one, its place, for the next start.
    fn keep_bounds(&self, window: &Window, cx: &mut Context<'_, Self>) {
        let kept = SavedWindow::of(window.window_bounds(), place_known(cx));
        self.layout.update(cx, |layout, cx| {
            layout.update(|saved| saved.window = Some(kept), cx);
        });
    }

    /// The regions shown now, for a window `window` big.
    fn regions(&self, window: &Window, cx: &Context<'_, Self>) -> (Regions, bool) {
        let app = self.app.read(cx);
        let saved = self.layout.read(cx).saved();
        // The right panel and the dock belong to one Workspace; the Board
        // and History take the whole panel.
        let workspace = app.connection() == Connection::Ready
            && app.view() == View::Workspace
            && app.selected().is_some();
        let size = window.viewport_size();
        let regions = layout::regions(
            size.width.as_f32(),
            size.height.as_f32(),
            saved.sidebar_width,
            (saved.open.sidebar, saved.open.right_panel && workspace),
            saved.right_panel_width,
            // Checks reads in sentences, and an empty chat tab needs only
            // its composer: give the panel the room the chat leaves.
            self.review.read(cx).view().tab == crate::model::review::PanelTab::Checks
                || chat_is_empty(app),
        );
        (regions, workspace)
    }

    /// Tells the right panel it is `width` wide before it draws, so its tabs
    /// and tools never lay out for the width before this one; nothing while
    /// it is closed. Only a new width is written: a write in every draw would
    /// draw the panel in every frame.
    fn size_right_panel(&mut self, width: Option<f32>, cx: &mut Context<'_, Self>) {
        if let Some(width) = width.filter(|_| self.right_width != width) {
            self.right_width = Some(width);
            self.right_panel
                .update(cx, |panel, cx| panel.resized(width, cx));
        }
    }

    /// The regions F6 can reach now, in order.
    fn shown(&self, window: &Window, cx: &Context<'_, Self>) -> Vec<Area> {
        let (regions, workspace) = self.regions(window, cx);
        Area::ALL
            .into_iter()
            .filter(|area| match area {
                Area::Sidebar => regions.sidebar.is_some(),
                Area::Centre => true,
                Area::RightPanel => regions.right_panel.is_some(),
                Area::Dock => workspace,
            })
            .collect()
    }

    /// The region that holds the keyboard, by name, for the keyboard tests.
    #[cfg(test)]
    pub(crate) fn focused_area(&self, window: &Window, cx: &gpui::App) -> Option<&'static str> {
        Area::ALL
            .into_iter()
            .find(|area| self.areas.of(*area).contains_focused(window, cx))
            .map(|area| match area {
                Area::Sidebar => "sidebar",
                Area::Centre => "centre",
                Area::RightPanel => "right panel",
                Area::Dock => "dock",
            })
    }

    /// Restores focus to the review or Main when a control disappears from `window`.
    fn restore_focus(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if super::cutover::dialog_open(window, cx) {
            return;
        }
        self.cutover_focus(cx)
            .unwrap_or_else(|| self.focus.clone())
            .focus(window, cx);
    }

    /// Cycles focus forward or backward in `window`, keeping it in a visible review.
    /// The Main regions restore their last focused control when it is still present.
    fn cycle(&mut self, forward: bool, window: &mut Window, cx: &mut Context<'_, Self>) {
        if self.app.read(cx).view() == View::Cutover {
            self.restore_focus(window, cx);
            return;
        }
        let shown = self.shown(window, cx);
        let here = shown
            .iter()
            .position(|area| self.areas.of(*area).contains_focused(window, cx));
        if let Some(&area) = here.and_then(|here| shown.get(here)) {
            *self.last.of_mut(area) = window.focused(cx);
        }
        let count = shown.len();
        let next = match (here, forward) {
            (Some(here), true) => here + 1,
            (Some(here), false) => here + count.saturating_sub(1),
            (None, true) => 0,
            (None, false) => count.saturating_sub(1),
        };
        let Some(&next) = shown.get(next % count.max(1)) else {
            return;
        };
        let area = self.areas.of(next);
        let target = self
            .last
            .of(next)
            .clone()
            .filter(|last| area.contains(last, window))
            .unwrap_or_else(|| area.clone());
        target.focus(window, cx);
        cx.notify();
    }

    /// Escape: closes the nearest open layer the window owns, the title
    /// band's menu, then a dialog; with nothing open it unticks History's
    /// rows, if it shows, and otherwise does nothing (the design language,
    /// §4.3). Menus, fields and the Board's drag close their own first,
    /// inside.
    fn dismiss(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if self.main_menu.take().is_some() {
            self.focus.focus(window, cx);
            cx.notify();
        } else if window.has_active_dialog(cx) {
            ensemblr_ui::dialog::dismiss(window, cx);
        } else if self.app.read(cx).view() == View::History {
            self.history.update(cx, HistoryView::clear_selection);
        }
    }

    /// Opens the Linux title band's menu, built from the command table.
    pub(crate) fn open_main_menu(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let ctx = Ctx::of(self.app.read(cx), self.layout.read(cx).saved(), true, cx);
        let focus = self.focus.clone();
        let menu = PopupMenu::build(window, cx, move |menu, window, cx| {
            menus::main_menu(menu.action_context(focus), &ctx, window, cx)
        });
        cx.subscribe_in(&menu, window, |this, _, _: &DismissEvent, _, cx| {
            this.main_menu = None;
            cx.notify();
        })
        .detach();
        menu.focus_handle(cx).focus(window, cx);
        self.main_menu = Some(menu);
        cx.notify();
    }

    /// Closes the title band's menu.
    fn close_main_menu(&mut self, cx: &mut Context<'_, Self>) {
        if self.main_menu.take().is_some() {
            cx.notify();
        }
    }

    /// The content panel: the centre and the right panel side by side,
    /// and the dock under both. Over the open Workspace while it is busy, a
    /// cover; over its centre while its worktree is gone, a banner.
    ///
    /// The dock is a tab group after the right panel's content, which is one
    /// too, so Tab leaves the panel for the dock.
    ///
    /// Open, the dock takes the height it was dragged to, else its share of the
    /// panel, never so much that the timeline runs under its least (the design
    /// language, §3.1).
    fn panel(
        &self,
        regions: Regions,
        workspace: bool,
        ctx: &Ctx,
        window: &Window,
        cx: &Context<'_, Self>,
    ) -> impl IntoElement {
        let shown = self.app.read(cx).selected().filter(|_| workspace);
        let standing = shown.map(|id| (id, self.app.read(cx).standing(id)));
        let missing = standing
            .filter(|(_, standing)| *standing == Standing::Missing)
            .map(|(id, _)| work_state::missing(&self.app, id, window, cx));
        let busy = standing.and_then(|(_, standing)| standing.busy());
        v_flex()
            .size_full()
            .relative()
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .child(
                        v_flex()
                            .id("centre")
                            .track_focus(self.areas.of(Area::Centre))
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .children(missing)
                            .child(
                                div()
                                    .relative()
                                    .w_full()
                                    .flex_1()
                                    .min_h_0()
                                    .child(self.centre(ctx, cx))
                                    .children(self.centre_header(window, cx).and_then(|top| {
                                        ensemblr_ui::toast::stack(px(top), px(0.), self.toasts(cx))
                                    })),
                            ),
                    )
                    .when_some(regions.right_panel, |row, width| {
                        row.child(
                            panels::hairline(div(), Side::Left, window, cx)
                                .track_focus(self.areas.of(Area::RightPanel))
                                .relative()
                                .w(px(width))
                                .h_full()
                                .flex_none()
                                .child(region(self.right_panel.clone()))
                                .child(panels::right_edge(self.layout.clone())),
                        )
                    }),
            )
            .when(workspace, |column| {
                let saved = self.layout.read(cx).saved();
                let height = if shown.is_some_and(|workspace| saved.dock_open(workspace)) {
                    layout::dock_height(&regions, saved.dock_height).max(dock::BAR)
                } else {
                    dock::BAR
                };
                column.child(
                    div()
                        .relative()
                        .flex_none()
                        .h(px(height))
                        .child(
                            panels::hairline(div(), Side::Top, window, cx)
                                .track_focus(self.areas.of(Area::Dock))
                                .tab_index(1)
                                .tab_group()
                                .size_full()
                                .child(region(self.dock.clone())),
                        )
                        .child(panels::dock_edge(self.layout.clone(), shown, cx)),
                )
            })
            .when_some(busy, |panel, busy| panel.child(work_state::cover(busy, cx)))
    }

    /// The height of the fixed top of the view the centre shows in
    /// `window`, read with `cx`: what each view says its own is. The toasts
    /// float below it. None while that top hasn't drawn yet: a toast placed
    /// then would cover it and jump down a frame later. A connection screen
    /// takes the chosen view's place until the daemon is ready, so it gets
    /// the strip's height at once.
    fn centre_header(&self, window: &Window, cx: &Context<'_, Self>) -> Option<f32> {
        if self.app.read(cx).connection() != Connection::Ready {
            return Some(crate::ui::chat::tabs::STRIP_HEIGHT);
        }
        match self.app.read(cx).view() {
            View::Board => Some(self.board.read(cx).top_height(cx)),
            View::History => self.history.read(cx).top_height(),
            View::Issues => {
                let width = window.viewport_size().width.as_f32();
                self.issues.read(cx).top_height(width, cx)
            }
            View::Workspace if self.app.read(cx).selected().is_some() => {
                self.chat.read(cx).top_height(cx)
            }
            _ => Some(crate::ui::chat::tabs::STRIP_HEIGHT),
        }
    }

    /// The toasts this window keeps up while their state lasts: the request
    /// to reopen the app for a newer daemon, then the update notice. Read
    /// from the app and its update controls through `cx` on every draw, so
    /// each comes and goes with them.
    fn toasts(&self, cx: &Context<'_, Self>) -> Vec<AnyElement> {
        let app = self.app.read(cx);
        app.local_daemon_newer()
            .then(|| ensemblr_ui::updates::reopen_toast(cx))
            .into_iter()
            .chain(
                app.updates()
                    .and_then(|controls| ensemblr_ui::updates::toast(controls, cx)),
            )
            .collect()
    }
}

impl MainWindow {
    /// Gives the app a chance to present an offer after this Main window draws.
    fn check_cutover(&self, window: &Window, cx: &gpui::App) {
        if self.app.read(cx).cutover_needs_frame() {
            let app = self.app.clone();
            window.on_next_frame(move |window, cx| {
                let dialog_open = super::cutover::dialog_open(window, cx);
                crate::state::cutover::main_ready(&app, dialog_open, cx);
            });
        }
    }
}

impl Render for MainWindow {
    /// Draws the Main `window` using `cx` and returns its full element tree.
    ///
    /// The window context lets focused controls and overlays handle their
    /// own keys first. Regions that contain long text opt into reading size.
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        if self.follows_window {
            self.chrome = Chrome::of(window);
        }
        self.check_cutover(window, cx);
        let (regions, workspace) = self.regions(window, cx);
        self.size_right_panel(regions.right_panel, cx);
        let ctx = Ctx::of(self.app.read(cx), self.layout.read(cx).saved(), true, cx);
        let root = v_flex()
            .size_full()
            .key_context(WINDOW_CONTEXT)
            .track_focus(&self.focus)
            .text_body()
            .text_color(cx.theme().foreground);
        let root = handlers::attach(root, &ctx, &self.app, &self.layout);
        let root = chat_handlers::attach(root, &ctx, &self.chat);
        let root = crate::ui::review::commands::attach(root, &ctx, &self.review);
        let root = dock::attach(root, &ctx, &self.dock, &self.chat);
        let root = agent_handlers::attach(root, &ctx, &self.app, &self.chat);
        let root = integrations_handlers::attach(root, &ctx, &self.app);
        let root = cutover_handlers::attach(root, &ctx, &self.app);
        let root = crate::command::updates::attach(root, &ctx, &self.app);
        let root = environment_handlers::attach(root, &ctx, &self.app);
        let root = crate::command::fixes::attach(root, &ctx);
        let root =
            crate::command::worktrees::attach(root, &ctx, &self.app, &self.review, &self.chat);
        let root = handlers::on(
            root,
            CommandId::NextRegion,
            &ctx,
            cx.listener(|this, _: &NextRegion, window, cx| this.cycle(true, window, cx)),
        );
        let root = handlers::on(
            root,
            CommandId::PreviousRegion,
            &ctx,
            cx.listener(|this, _: &PreviousRegion, window, cx| this.cycle(false, window, cx)),
        );
        let root = handlers::on(
            root,
            CommandId::Dismiss,
            &ctx,
            cx.listener(|this, _: &Dismiss, window, cx| this.dismiss(window, cx)),
        );
        let root = root.child(self.title_band(&ctx, window, cx));
        if let Some(body) = self.overlay(window, cx) {
            return root.child(v_flex().relative().flex_1().min_h_0().child(body).children(
                ensemblr_ui::toast::stack(px(0.), px(chrome::PANEL_INSET), self.toasts(cx)),
            ));
        }
        root.child(
            h_flex()
                .flex_1()
                .min_h_0()
                .when_some(regions.sidebar, |row, width| {
                    row.child(
                        div()
                            .track_focus(self.areas.of(Area::Sidebar))
                            .w(px(width))
                            .h_full()
                            .flex_none()
                            .child(region(self.sidebar.clone())),
                    )
                })
                .child(chrome::panel(
                    regions.sidebar.is_none(),
                    self.panel(regions, workspace, &ctx, window, cx)
                        .into_any_element(),
                    cx,
                )),
        )
    }
}

/// `view` as a region: drawn again only when it notifies (phase 8).
pub(super) fn region(view: impl Into<AnyView>) -> AnyElement {
    view.into()
        .cached(StyleRefinement::default().size_full())
        .into_any_element()
}

/// Whether the selected Workspace's open chat tab is a draft: no Session,
/// nothing to read yet.
fn chat_is_empty(app: &AppState) -> bool {
    let chat = crate::model::chat::ChatCtx::of(app.store(), app.chat(), app.selected());
    matches!(chat.active, Some(crate::model::chat::TabKey::Draft(_)))
}
