//! The sidebar (phase 7, Builder B; the design language, §3.5): New
//! workspace and search, Board, History and Needs you, then the Projects
//! and their Workspaces in a virtualized list (only what is on screen
//! renders), and the footer's health. It reads summaries only (ADR 0108).
//!
//! The rows are worked out when the store's revision, the layout or the
//! filter change; one Workspace changing in place re-lays out its row
//! alone (`model::sidebar::splice`).

pub(crate) mod dialogs;
pub(crate) mod environments;
mod footer;
mod globe;
mod header_actions;
mod inbox;
mod keys;
pub(crate) mod menu;
pub(crate) mod nav;
mod project_menu;
pub(crate) mod rows;
mod running;
mod second_line;

use std::cell::Cell;
use std::rc::Rc;

use ensemblr_ui::language::FollowsLanguage as _;
use ensemblr_ui::probe::Probe as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AppContext as _, Context, Entity, FocusHandle, InteractiveElement as _, IntoElement,
    ListAlignment, ListState, ParentElement as _, Pixels, Point, Render, Styled as _, Subscription,
    Window, canvas, div, list, point, px,
};
use gpui_component::input::{InputEvent, InputState};
use gpui_component::{ActiveTheme as _, v_flex};

use crate::command::{Ctx, SIDEBAR_CONTEXT};
use crate::model::project::AppProject;
use crate::model::sidebar::{self, Row};
use crate::state::app::{AppState, Ask};
use crate::state::layout::Layout;
use crate::ui::sidebar::menu::OpenMenu;

/// How far the list draws past its edges, so a fast scroll shows rows.
const OVERDRAW: f32 = 200.;

/// The list's inset each side, `px_2`: a row's margin from the sidebar.
const ROW_INSET: f32 = 8.;

/// Between a row's right edge and the menu it opens.
const MENU_GAP: f32 = 4.;

/// The sidebar's view.
#[expect(
    clippy::struct_excessive_bools,
    reason = "each flag is one independent piece of view state"
)]
pub(crate) struct Sidebar {
    app: Entity<AppState>,
    layout: Entity<Layout>,
    list: ListState,
    rows: Vec<Row>,
    /// The Projects the rows were made from: one for each origin, however
    /// many Environments hold a clone.
    projects: Vec<AppProject>,
    /// The store's revision the rows were worked out at.
    revision: Option<u64>,
    /// The filter field, made with the first frame (it needs the window).
    filter: Option<Entity<InputState>>,
    filter_text: String,
    /// The filter shows: the search button was pressed, or it holds text.
    searching: bool,
    /// `SearchWorkspaces` asked for the filter's focus.
    focus_asked: bool,
    /// The list's own focus, for its keys (`MoveWorkspaceUp`, `Down`).
    focus: FocusHandle,
    /// Each reachable row's focus, for ↑ and ↓ and the controls a row
    /// shows while the keyboard is on it.
    row_focus: keys::RowFocus,
    health_open: bool,
    /// The message bell's popover is open.
    inbox_open: bool,
    menu: Option<OpenMenu>,
    /// The Workspace the open menu is for.
    menu_for: Option<ensemblr_core::WorkspaceId>,
    /// The Environments popover is open.
    environments_open: bool,
    /// The Project the open menu is for: its header's.
    project_menu_for: Option<ensemblr_core::ProjectId>,
    /// Kept for as long as the view lives.
    subscriptions: Vec<Subscription>,
    /// The compute queue's panel above the footer (phase 11, Builder A).
    queue: Entity<crate::ui::agent::modes::QueuePanel>,
    /// The list's right edge in the window, measured each frame: where a
    /// row's menu opens, from the mouse or the keyboard alike.
    list_right: Rc<Cell<Option<Pixels>>>,
    /// The sidebar's bottom edge in the window, measured each frame.
    bottom: Rc<Cell<Option<Pixels>>>,
    /// Rows run on past the list's foot, as the last frame laid it out:
    /// only then does the list end in a fade.
    below: Rc<Cell<bool>>,
    /// Rows run on past the list's head, as the last frame laid it out:
    /// only then does the list start in a fade.
    above: Rc<Cell<bool>>,
    /// The open health popover's top edge in the window, as it last
    /// painted: where the rows it covers are hidden from.
    popover_top: Option<Pixels>,
}

impl Sidebar {
    /// The sidebar of `app`, in `layout`'s order and collapse.
    pub(crate) fn new(
        app: Entity<AppState>,
        layout: Entity<Layout>,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let subscriptions = vec![
            cx.observe(&app, |this, _, cx| {
                this.refresh(false, cx);
                cx.notify();
            }),
            cx.observe(&layout, |this, _, cx| {
                this.refresh(true, cx);
                cx.notify();
            }),
            cx.subscribe(&app, |this, _, ask: &Ask, cx| match *ask {
                Ask::SearchWorkspaces => {
                    this.searching = true;
                    this.focus_asked = true;
                    cx.notify();
                }
                // A Workspace arrived in a folded Project: unfold it, so
                // its row shows.
                Ask::LastEnvironment(made) => {
                    let held = this
                        .projects
                        .iter()
                        .find(|held| held.holds(made.id))
                        .cloned();
                    this.layout.update(cx, |layout, cx| {
                        if let Some(held) = held {
                            layout.update(|saved| saved.set_last_environment(&held, made.env), cx);
                        }
                    });
                }
                Ask::Reveal(project) => {
                    let held = this
                        .projects
                        .iter()
                        .find(|held| held.holds(project))
                        .cloned();
                    this.layout.update(cx, |layout, cx| {
                        if let Some(held) = held.filter(|held| layout.saved().is_collapsed(held)) {
                            layout.update(|saved| saved.set_collapsed(&held, false), cx);
                        }
                    });
                }
                _ => {}
            }),
        ];
        let mut subscriptions = subscriptions;
        // The footer's phrase reads the setup checks too.
        if let Some(setup) = crate::state::prefs::Prefs::get(cx).map(|prefs| prefs.setup.clone()) {
            subscriptions.push(cx.observe(&setup, |_, _, cx| cx.notify()));
        }
        let queue = cx.new(|cx| crate::ui::agent::modes::QueuePanel::new(app.clone(), cx));
        let mut sidebar = Self {
            queue,
            list_right: Rc::default(),
            bottom: Rc::default(),
            below: Rc::default(),
            above: Rc::default(),
            popover_top: None,
            app,
            layout,
            list: ListState::new(0, ListAlignment::Top, px(OVERDRAW)),
            rows: Vec::new(),
            projects: Vec::new(),
            revision: None,
            filter: None,
            filter_text: String::new(),
            searching: false,
            focus_asked: false,
            focus: cx.focus_handle(),
            row_focus: keys::RowFocus::default(),
            health_open: false,
            inbox_open: false,
            menu: None,
            menu_for: None,
            environments_open: false,
            project_menu_for: None,
            subscriptions,
        };
        sidebar.refresh(true, cx);
        sidebar
    }

    /// Focuses the filter field: `SearchWorkspaces`, and the bench's typing
    /// target (phase 7 Q6).
    pub(crate) fn focus_filter(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.searching = true;
        let filter = self.filter_field(window, cx);
        filter.update(cx, |filter, cx| filter.focus(window, cx));
        cx.notify();
    }

    /// Works the rows out again when the store or, with `force`, the
    /// layout or filter changed, and splices what changed into the list.
    fn refresh(&mut self, force: bool, cx: &mut Context<'_, Self>) {
        let app = self.app.read(cx);
        let revision = app.store().revision();
        if !force && self.revision == Some(revision) {
            return;
        }
        let layout = self.layout.read(cx).saved();
        let projects = app.projects(layout);
        let rows = sidebar::rows(app.store(), &projects, layout, &self.filter_text);
        let changed = match app.last_change() {
            Some(crate::model::workspaces::Changed::Workspace(id)) => Some(id),
            _ => None,
        };
        if self.list.item_count() != self.rows.len() {
            self.list.reset(rows.len());
        } else if let Some((range, count)) = sidebar::splice(&self.rows, &rows, changed) {
            self.list.splice(range, count);
        }
        keys::keep(&mut self.row_focus, &rows);
        self.rows = rows;
        self.projects = projects;
        self.revision = Some(revision);
    }

    /// The filter field, made once.
    fn filter_field(
        &mut self,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Entity<InputState> {
        if let Some(filter) = &self.filter {
            return filter.clone();
        }
        let filter = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder_following(window, cx, || crate::strings::sidebar::FILTER_PLACEHOLDER)
        });
        let changes = cx.subscribe_in(
            &filter,
            window,
            |this, filter, event: &InputEvent, window, cx| match event {
                InputEvent::Change => {
                    this.filter_text = filter.read(cx).value().to_string();
                    this.refresh(true, cx);
                    cx.notify();
                }
                InputEvent::Blur if this.filter_text.trim().is_empty() => {
                    this.searching = false;
                    cx.notify();
                }
                // Enter opens the first match, with the keyboard on its row.
                InputEvent::PressEnter { .. } => this.open_first_match(window, cx),
                InputEvent::Blur | InputEvent::Focus => {}
            },
        );
        self.subscriptions.push(changes);
        self.filter = Some(filter.clone());
        filter
    }

    /// Empties the filter and puts it away.
    fn clear_filter(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if let Some(filter) = &self.filter {
            filter.update(cx, |filter, cx| filter.set_value("", window, cx));
        }
        self.filter_text.clear();
        self.searching = false;
        self.refresh(true, cx);
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// Where a row's menu opens for a press at `at`: beside the row, its
    /// left edge [`MENU_GAP`] past the row's right, level with the press.
    /// The same from a right-click, the row's … button or the keyboard.
    fn beside_row(&self, at: Point<Pixels>) -> Point<Pixels> {
        self.list_right
            .get()
            // The list's own inset, `px_2`, is the row's right margin.
            .map_or(at, |right| point(right - px(ROW_INSET) + px(MENU_GAP), at.y))
    }

    /// Opens `workspace`'s menu at `at`.
    pub(crate) fn open_menu(
        &mut self,
        workspace: ensemblr_core::WorkspaceId,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(pinned) = self
            .app
            .read(cx)
            .store()
            .workspace(workspace)
            .map(|summary| summary.pinned)
        else {
            return;
        };
        let ctx = Ctx::of(self.app.read(cx), self.layout.read(cx).saved(), true, cx);
        let app = self.app.clone();
        self.menu = Some(OpenMenu::open(
            self.beside_row(at),
            window,
            cx,
            move |menu, window, cx| {
                let run = menu::runner(app.clone());
                crate::command::menus::workspace_items(
                    menu, &ctx, workspace, pinned, &run, window, cx,
                )
            },
            |this: &mut Self, cx| {
                this.menu = None;
                this.menu_for = None;
                cx.notify();
            },
        ));
        self.project_menu_for = None;
        self.menu_for = Some(workspace);
        cx.notify();
    }

    /// The clone of the Project `project` is a header of that `+` makes a
    /// Workspace in: the one on the Environment last used for it, else the
    /// own (`model::environment_picker::target`).
    pub(crate) fn create_in(
        &self,
        project: ensemblr_core::ProjectId,
        cx: &gpui::App,
    ) -> ensemblr_core::ProjectId {
        let layout = self.layout.read(cx).saved();
        self.projects
            .iter()
            .find(|held| held.rep() == project)
            .map_or(project, |held| {
                self.app.read(cx).create_target(held, layout)
            })
    }

    /// Opens `project`'s header menu at `at`.
    pub(crate) fn open_project_menu(
        &mut self,
        project: ensemblr_core::ProjectId,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let app = self.app.clone();
        // New workspace and Create from… act on the clone `+` would use.
        let create_in = self.create_in(project, cx);
        self.menu = Some(OpenMenu::open(
            self.beside_row(at),
            window,
            cx,
            move |menu, window, cx| {
                project_menu::items(menu, &app, (project, create_in), window, cx)
            },
            |this: &mut Self, cx| {
                this.menu = None;
                this.project_menu_for = None;
                cx.notify();
            },
        ));
        self.menu_for = None;
        self.project_menu_for = Some(project);
        cx.notify();
    }

    /// The health popover painted with its top at `top`.
    fn popover_painted(&mut self, top: Pixels, cx: &mut Context<'_, Self>) {
        if self.popover_top != Some(top) {
            self.popover_top = Some(top);
            cx.notify();
        }
    }

    /// What hides the rows under the open health popover, so none shows
    /// half drawn above it or peeks out below it: a fade above the
    /// popover's top, then the sidebar's chrome down to the footer.
    fn under_popover(&self, cx: &Context<'_, Self>) -> Option<gpui::Div> {
        let (top, bottom) = (self.popover_top?, self.bottom.get()?);
        if !(self.health_open || self.environments_open || self.inbox_open) {
            return None;
        }
        let chrome = ensemblr_ui::window_frame::see_through(cx.theme().sidebar, cx);
        let fade = px(ensemblr_ui::chrome::OVERLAY_FADE);
        Some(
            v_flex()
                .absolute()
                .left_0()
                .right_0()
                .bottom(px(footer::HEIGHT))
                .h((bottom - top + fade - px(footer::HEIGHT)).max(px(0.)))
                .child(ensemblr_ui::chrome::fade_into(chrome).relative())
                .child(div().flex_1().bg(chrome)),
        )
    }

    /// What measures the list each frame, laid over the whole of it: its
    /// right edge, where a row's menu opens, and whether rows run on past
    /// its head or its foot. A scroll or a new layout that leaves or reaches
    /// either end redraws the sidebar (`cx`'s view), so its fades follow.
    ///
    /// Both ends ask for rows past them, not for a row cut in half: a cut
    /// row comes and goes each time a row's edge scrolls past, and a fade
    /// that followed it flickered on and off the whole scroll long.
    ///
    /// It goes after the list among the area's children: the list settles
    /// a pending scroll, such as a row the keyboard reveals, while it lays
    /// out, and a probe before it would read the offset of the frame
    /// before.
    fn list_probe(&self, cx: &Context<'_, Self>) -> impl IntoElement {
        let right = self.list_right.clone();
        let (above, below) = (self.above.clone(), self.below.clone());
        let rows = self.list.clone();
        let sidebar = cx.entity().downgrade();
        canvas(
            move |bounds, _, cx| {
                right.set(Some(bounds.right()));
                let scrolled = -rows.scroll_px_offset_for_scrollbar().y;
                let past_head = scrolled > px(1.);
                let past_foot = rows.max_offset_for_scrollbar().y - scrolled > px(1.);
                let head_moved = above.replace(past_head) != past_head;
                let foot_moved = below.replace(past_foot) != past_foot;
                if head_moved || foot_moved {
                    let sidebar = sidebar.clone();
                    cx.defer(move |cx| {
                        let _gone = sidebar.update(cx, |_, cx| cx.notify());
                    });
                }
            },
            |_, (), _, _| {},
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full()
    }

    /// Opens or closes the Environments popover; one popover is open at a time.
    pub(crate) fn set_environments_open(&mut self, open: bool, cx: &mut Context<'_, Self>) {
        if self.environments_open != open {
            self.environments_open = open;
            if open {
                self.health_open = false;
                self.inbox_open = false;
            }
            self.popover_top = None;
            cx.notify();
        }
    }

    /// Opens or closes the message bell's popover; one popover is open at a time.
    pub(crate) fn set_inbox_open(&mut self, open: bool, cx: &mut Context<'_, Self>) {
        if self.inbox_open != open {
            self.inbox_open = open;
            if open {
                self.health_open = false;
                self.environments_open = false;
            }
            self.popover_top = None;
            cx.notify();
        }
    }

    /// Opens or closes the health popover.
    pub(crate) fn set_health_open(&mut self, open: bool, cx: &mut Context<'_, Self>) {
        if self.health_open != open {
            self.health_open = open;
            if open {
                self.environments_open = false;
                self.inbox_open = false;
            }
            self.popover_top = None;
            cx.notify();
        }
    }
}

impl Render for Sidebar {
    /// The sidebar in `window`, with no background of its own: it is the
    /// frame's chrome. Its list starts in a fade under the nav while rows
    /// run on above, and ends in one above the queue or the footer while
    /// rows run on below, never on a row cut in half; at an end with
    /// nothing past it, no fade, which would only shade the chrome. The list's scrollbar lies
    /// over the fades at the sidebar's edge and shows while the list
    /// scrolls, as Concierge's does. Where the skeleton, the empty sidebar
    /// or No matches stands in for the list, neither fade nor bar shows:
    /// the list's offsets are the last ones it had.
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let filter = self.filter_field(window, cx);
        if std::mem::take(&mut self.focus_asked) {
            filter.update(cx, |filter, cx| filter.focus(window, cx));
        }
        let app = self.app.read(cx);
        let body = rows::body(self, app, cx);
        let listed = body.is_none();
        let chrome = ensemblr_ui::window_frame::see_through(cx.theme().sidebar, cx);
        let under_popover = self.under_popover(cx);
        ensemblr_ui::parts::no_text_selection(v_flex())
            .id("sidebar")
            .relative()
            .key_context(SIDEBAR_CONTEXT)
            .track_focus(&self.focus)
            .size_full()
            .min_w_0()
            .child({
                let bottom = self.bottom.clone();
                canvas(
                    move |bounds, _, _| bottom.set(Some(bounds.bottom())),
                    |_, (), _, _| {},
                )
                .absolute()
                .top_0()
                .left_0()
                .size_full()
            })
            .child(nav::top(self, &filter, cx))
            .child(nav::nav(app, cx))
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .px(px(ROW_INSET))
                    .probe("sidebar-list")
                    .on_key_down(cx.listener(Self::arrow))
                    .child(body.unwrap_or_else(|| {
                        let view = cx.processor(move |this: &mut Self, ix: usize, window, cx| {
                            rows::row(this, ix, window, cx)
                        });
                        list(self.list.clone(), view).size_full().into_any_element()
                    }))
                    .child(self.list_probe(cx))
                    .when(listed, |area| {
                        area.when(self.above.get(), |area| {
                            area.child(ensemblr_ui::chrome::fade_from(chrome).top_0())
                        })
                        .when(self.below.get(), |area| {
                            area.child(ensemblr_ui::chrome::fade_into(chrome).bottom_0())
                        })
                        .child(ensemblr_ui::scrollbars::pane_edge(&self.list))
                    }),
            )
            .child(self.queue.clone())
            .children(under_popover)
            .child(footer::footer(self, app, cx))
            .when_some(self.menu.as_ref(), |sidebar, menu| {
                sidebar.child(menu.render())
            })
    }
}

#[cfg(test)]
mod tests;
