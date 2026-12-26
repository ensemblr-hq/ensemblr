//! The Board (phase 7, Builder B; the design language, §3.4): five
//! columns, each a virtualized list of cards in the daemon's order, drag
//! and keyboard moves through `SetColumn`, and the card menu from the
//! command table. The app holds no Board state of its own (ADR 0105).
//!
//! The columns are worked out when the store's revision or the filter
//! changes; a drag only moves its placeholder. The Board measures its own
//! width to decide how many columns are expanded.

mod card;
mod column;
mod issue;
mod selector;
mod toolbar;

use std::cell::Cell;
use std::rc::Rc;

use ensemblr_core::integrations::TrackerKey;
use ensemblr_core::{BoardColumn, ProjectId, WorkspaceId};
use ensemblr_ui::language::FollowsLanguage as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyWindowHandle, AppContext as _, Bounds, Context, Entity, FocusHandle,
    InteractiveElement as _, IntoElement, ListAlignment, ListState, MouseButton,
    ParentElement as _, Pixels, Point, Render, ScrollHandle, ScrollStrategy, Styled as _,
    Subscription, UniformListScrollHandle, Window, canvas, px,
};
use gpui_component::input::{InputEvent, InputState};
use gpui_component::v_flex;

use crate::command::{BOARD_CONTEXT, Ctx, Dismiss};
use crate::model::board::{self, COLUMNS, Column, Direction};
use crate::model::trackers::Filters;
use crate::state::app::{AppState, Ask};
use crate::state::board::BoardState;
use crate::state::layout::SavedLayout;
use crate::ui::sidebar::menu::{OpenMenu, runner};

/// The selected card's Workspace and where it was last laid out.
type CursorBounds = Cell<Option<(WorkspaceId, Bounds<Pixels>)>>;

/// The Board's view.
pub(crate) struct BoardView {
    app: Entity<AppState>,
    columns: [Column; 5],
    /// The store's and the Backlog's revisions and the language's epoch the columns were made at.
    revision: Option<(u64, u64, u64)>,
    state: BoardState,
    filter: Option<Entity<InputState>>,
    filter_text: String,
    /// A collapsed column the user opened.
    opened: Option<BoardColumn>,
    /// A collapsed well's compact list.
    scrolls: [UniformListScrollHandle; 5],
    /// An expanded well's cards, each as tall as its content.
    lists: [ListState; 5],
    /// The wells' sideways scroll, where an opened column runs past.
    columns_scroll: ScrollHandle,
    /// The first column a paged Board shows.
    first: usize,
    /// The Board's own width, measured each frame.
    width: Rc<Cell<f32>>,
    /// The Board's top left corner in the window, measured each frame.
    origin: Rc<Cell<Point<Pixels>>>,
    focus: FocusHandle,
    menu: Option<OpenMenu>,
    menu_asked: bool,
    /// The selected card's bounds, for a menu opened from the keyboard.
    cursor_bounds: Rc<CursorBounds>,
    window: Option<AnyWindowHandle>,
    /// A lifted card is drawn over its placeholder: snapshots only, where
    /// no pointer drags (a real drag's preview follows the pointer).
    lifted: bool,
    /// Kept for as long as the view lives.
    subscriptions: Vec<Subscription>,
}

impl BoardView {
    /// How far down the Board's fixed top reaches, read with `cx`: its
    /// toolbar, the source banners under it, a paged Board's column picker
    /// and the columns' headers, which a click opens and closes. A toast
    /// floats below it.
    pub(crate) fn top_height(&self, cx: &gpui::App) -> f32 {
        let picker = column::paged(self).map_or(0., |_| selector::BLOCK);
        toolbar::height(self, cx) + picker + column::HEADER
    }

    /// The Board of `app`'s Workspaces.
    pub(crate) fn new(app: Entity<AppState>, cx: &mut Context<'_, Self>) -> Self {
        let subscriptions = vec![
            cx.observe(&app, |this, _, cx| {
                this.refresh(false, cx);
                cx.notify();
            }),
            cx.subscribe(&app, |this, _, ask: &Ask, cx| this.asked(*ask, cx)),
            ensemblr_ui::language::observe(cx, |this, cx| {
                this.refresh(false, cx);
                cx.notify();
            }),
        ];
        let mut view = Self {
            app,
            columns: COLUMNS.map(|kind| Column {
                kind,
                cards: Vec::new(),
            }),
            revision: None,
            state: BoardState::default(),
            filter: None,
            filter_text: String::new(),
            opened: None,
            scrolls: std::array::from_fn(|_| UniformListScrollHandle::new()),
            lists: std::array::from_fn(|_| ListState::new(0, ListAlignment::Top, px(200.))),
            columns_scroll: ScrollHandle::new(),
            first: 0,
            width: Rc::new(Cell::new(0.)),
            origin: Rc::default(),
            focus: cx.focus_handle(),
            menu: None,
            menu_asked: false,
            cursor_bounds: Rc::default(),
            window: None,
            lifted: false,
            subscriptions,
        };
        view.refresh(true, cx);
        view
    }

    /// Rebuilds the columns and remeasures the cards when the store in `cx`
    /// changes, or with `force` when the filter or facet changes. A selected
    /// Tracker issue the filters or the facet now hide is no longer selected.
    fn refresh(&mut self, force: bool, cx: &mut Context<'_, Self>) {
        let app = self.app.read(cx);
        let backlog = &app.trackers.backlog;
        let revision = (
            app.store().revision(),
            backlog.revision(),
            ensemblr_ui::language::epoch(cx),
        );
        if !force && self.revision == Some(revision) {
            return;
        }
        let faceted = backlog.board_project.and_then(|facet| {
            crate::model::project::merge(app.project_stores())
                .into_iter()
                .find(|project| project.holds(facet))
        });
        let columns = board::columns(app.store(), &self.filter_text, faceted.as_ref());
        let issues = crate::model::trackers::shown(
            backlog.issues(),
            &backlog.board,
            backlog.board_project,
            &self.filter_text,
        );
        let selection_hidden = backlog.selected.as_ref().is_some_and(|key| {
            !issues.iter().any(|index| {
                backlog
                    .issues()
                    .get(*index)
                    .is_some_and(|issue| issue.key == *key)
            })
        });
        self.columns = board::with_issues(columns, &issues);
        self.revision = Some(revision);
        for list in &self.lists {
            list.remeasure();
        }
        if selection_hidden {
            self.app.update(cx, |app, cx| {
                app.trackers.backlog.selected = None;
                cx.notify();
            });
        }
    }

    /// What a command asked of the Board.
    fn asked(&mut self, ask: Ask, cx: &mut Context<'_, Self>) {
        match ask {
            Ask::Select(direction) => self.step(direction, cx),
            Ask::Move(direction) => self.keyboard_move(direction, cx),
            Ask::CardMenu => {
                self.menu_asked = true;
                cx.notify();
            }
            Ask::SearchWorkspaces
            | Ask::Reveal(_)
            | Ask::LastEnvironment(_)
            | Ask::OpenEnvironmentPicker => {}
            #[cfg(any(test, feature = "ui-snapshots"))]
            Ask::ShowDrag {
                workspace,
                column,
                index,
            } => {
                self.state.drag_over(workspace, column, index);
                // A drag only lands on a well in view.
                self.reveal_column(column, cx);
                self.lifted = true;
                cx.notify();
            }
        }
    }

    /// Moves the selection, and scrolls its column to it.
    fn step(&mut self, direction: Direction, cx: &mut Context<'_, Self>) {
        let from = self.app.read(cx).cursor();
        let Some(next) = board::step(&self.columns, from, direction) else {
            return;
        };
        if let Some((at, index)) = board::position(&self.columns, next) {
            if let Some(kind) = COLUMNS.get(at) {
                self.reveal_column(*kind, cx);
            }
            if let Some(scroll) = self.scrolls.get(at) {
                scroll.scroll_to_item(index, ScrollStrategy::Nearest);
            }
            if let Some(list) = self.lists.get(at) {
                list.scroll_to_reveal_item(index);
            }
        }
        self.app
            .update(cx, |app, cx| app.set_cursor(Some(next), cx));
    }

    /// Brings `column`'s well wholly into view: pages to it on a paged
    /// Board, scrolls the wells sideways on another.
    pub(super) fn reveal_column(&mut self, column: BoardColumn, cx: &mut Context<'_, Self>) {
        let at = column::position(column);
        if let Some(page) = column::paged(self) {
            self.show_page(page.revealing(at), cx);
            return;
        }
        let width = column::widths(self)
            .get(at)
            .copied()
            .flatten()
            .unwrap_or(board::COLLAPSED);
        let scroll = &self.columns_scroll;
        let start = f32::from(-scroll.offset().x);
        let max = board::content_width(&column::widths(self)) - self.width.get();
        let to = board::reveal(
            start,
            self.width.get(),
            (column::left_of(self, column), width),
            max,
        );
        if (to - start).abs() > 0.5 {
            scroll.set_offset(gpui::point(px(-to), px(0.)));
            cx.notify();
        }
    }

    /// Pages a paged Board to start at column `first`.
    fn show_page(&mut self, first: usize, cx: &mut Context<'_, Self>) {
        if self.first != first {
            self.first = first;
            cx.notify();
        }
    }

    /// Moves the selected card a step, through the daemon.
    fn keyboard_move(&mut self, direction: Direction, cx: &mut Context<'_, Self>) {
        let Some(card) = self.app.read(cx).cursor() else {
            return;
        };
        let same_daemon = {
            let app = self.app.read(cx);
            let env = app.key(card).env;
            move |other| app.key(other).env == env
        };
        if let Some((column, before)) =
            board::keyboard_move(&self.columns, card, direction, same_daemon)
        {
            let window = self.window;
            self.app.update(cx, |app, cx| {
                app.set_column(card, column, before, window, cx).detach();
            });
        }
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
                .placeholder_following(window, cx, || crate::strings::board::FILTER_PLACEHOLDER)
        });
        let changes = cx.subscribe(&filter, |this, filter, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                this.filter_text = filter.read(cx).value().to_string();
                this.refresh(true, cx);
                cx.notify();
            }
        });
        self.subscriptions.push(changes);
        self.filter = Some(filter.clone());
        filter
    }

    /// Shows one Project's cards, or every Project's.
    pub(crate) fn set_facet(&mut self, facet: Option<ProjectId>, cx: &mut Context<'_, Self>) {
        self.app.update(cx, |app, cx| {
            app.trackers.backlog.board_project = facet;
            cx.notify();
        });
        self.refresh(true, cx);
        cx.notify();
    }

    /// Applies the Backlog's source, Assignee and ordering controls.
    pub(crate) fn set_issue_filters(&mut self, filters: Filters, cx: &mut Context<'_, Self>) {
        self.app.update(cx, |app, cx| {
            app.trackers.backlog.board = filters;
            cx.notify();
        });
        self.refresh(true, cx);
        cx.notify();
    }

    /// Selects one Tracker issue for the command table.
    fn select_issue(&mut self, key: TrackerKey, cx: &mut Context<'_, Self>) {
        self.app.update(cx, |app, cx| {
            app.trackers.backlog.selected = Some(key);
            app.set_cursor(None, cx);
        });
        cx.notify();
    }

    /// Applies the meaning of an issue dropped on a Board well.
    fn drop_issue(
        &mut self,
        key: TrackerKey,
        column: BoardColumn,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let issue = self.app.read(cx).trackers.backlog.issue(&key).cloned();
        let Some(issue) = issue else {
            return;
        };
        match board::issue_drop(column) {
            None => {}
            Some(board::IssueDrop::Dismiss) => {
                crate::state::trackers::dismiss(&self.app, key, Some(window.window_handle()), cx);
            }
            Some(board::IssueDrop::Create) => {
                let facet = self.app.read(cx).trackers.backlog.board_project;
                let direct = crate::model::trackers::drop_repository(&issue.takers, facet);
                if let Some(project) = direct {
                    crate::state::trackers::create(
                        &self.app,
                        &issue,
                        project,
                        Some(window.window_handle()),
                        cx,
                    );
                } else {
                    crate::ui::integrations::trackers::choose(&self.app, Some(key), window, cx);
                }
            }
        }
    }

    /// Opens or closes a collapsed column.
    fn toggle_opened(&mut self, column: BoardColumn, cx: &mut Context<'_, Self>) {
        self.opened = (self.opened != Some(column)).then_some(column);
        cx.notify();
    }

    /// Opens `workspace`'s card menu at `at`.
    pub(crate) fn open_menu(
        &mut self,
        workspace: WorkspaceId,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(pinned) = self
            .app
            .read(cx)
            .store()
            .workspace(workspace)
            .map(|w| w.pinned)
        else {
            return;
        };
        self.app
            .update(cx, |app, cx| app.set_cursor(Some(workspace), cx));
        let ctx =
            Ctx::of(self.app.read(cx), &SavedLayout::default(), true, cx).for_workspace(workspace);
        let app = self.app.clone();
        self.menu = Some(OpenMenu::open(
            at,
            window,
            cx,
            move |menu, window, cx| {
                let run = runner(app.clone());
                crate::command::menus::workspace_items(
                    menu, &ctx, workspace, pinned, &run, window, cx,
                )
            },
            |this: &mut Self, cx| {
                this.menu = None;
                cx.notify();
            },
        ));
        cx.notify();
    }

    /// A drag is over `column` at `index`.
    fn drag_over(
        &mut self,
        workspace: WorkspaceId,
        column: BoardColumn,
        index: usize,
        cx: &mut Context<'_, Self>,
    ) {
        if self.state.drag_over(workspace, column, index) {
            cx.notify();
        }
    }

    /// The drag ended: dropped where the placeholder is, or let go
    /// elsewhere.
    fn dropped(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let Some((workspace, column, before)) = self.state.drop(&self.columns) else {
            cx.notify();
            return;
        };
        let handle = Some(window.window_handle());
        let moving = self.app.update(cx, |app, cx| {
            app.set_column(workspace, column, before, handle, cx)
        });
        cx.spawn(async move |this, cx| {
            moving.await;
            let _gone = this.update(cx, |this, cx| {
                this.state.settled();
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// Puts the drag away: Escape, or a release outside every column.
    fn cancel_drag(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if self.state.cancel() {
            cx.stop_active_drag(window);
            self.lifted = false;
            cx.notify();
        }
    }
}

impl Render for BoardView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        self.window = Some(window.window_handle());
        let filter = self.filter_field(window, cx);
        // A menu asked for from the keyboard opens under its card, once the
        // card has been laid out.
        if self.menu_asked
            && let (Some(card), Some((measured, bounds))) =
                (self.app.read(cx).cursor(), self.cursor_bounds.get())
            && card == measured
        {
            self.menu_asked = false;
            // Beside its card, so the card stays in sight.
            self.open_menu(
                card,
                bounds.top_right() + gpui::point(px(4.), px(0.)),
                window,
                cx,
            );
        }
        let width = self.width.clone();
        let origin = self.origin.clone();
        let entity = cx.entity().downgrade();
        let measure = canvas(
            move |bounds, _, cx| {
                origin.set(bounds.origin);
                let measured = f32::from(bounds.size.width);
                if (width.get() - measured).abs() > 0.5 {
                    width.set(measured);
                    let _gone = entity.update(cx, |_, cx| cx.notify());
                }
            },
            |_, (), _, _| {},
        )
        .absolute()
        .size_full();
        v_flex()
            .id("board")
            .key_context(BOARD_CONTEXT)
            .track_focus(&self.focus)
            .relative()
            .size_full()
            .min_w_0()
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| this.cancel_drag(window, cx)),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| this.cancel_drag(window, cx)),
            )
            // Escape puts a drag back before it closes anything else (the
            // design language, §4.3).
            .when(self.state.over.is_some(), |board| {
                board.capture_action(cx.listener(|this, _: &Dismiss, window, cx| {
                    this.cancel_drag(window, cx);
                    cx.stop_propagation();
                }))
            })
            .child(measure)
            .child(toolbar::toolbar(self, &filter, cx))
            .when_some(toolbar::failures(self, cx), |board, failures| {
                board.child(failures)
            })
            .child(column::columns(self, cx))
            .when(self.lifted, |board| board.child(card::lifted(self, cx)))
            .when_some(self.menu.as_ref(), |board, menu| board.child(menu.render()))
    }
}

#[cfg(test)]
mod tests;
