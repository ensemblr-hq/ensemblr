//! The Checks tab (plan §1.7, §3.3): the pull request pinned at the top,
//! over one virtualized list of section rows. Its one question is "can
//! this be merged, and if not, what's in the way?", so it leads with the
//! pull request's title, its pill and its one next action (Merge… is the
//! needs-you move, DL §2.3), held in place while the rest scrolls, with a
//! hairline under it once something scrolls beneath; its tools sit on the
//! tab line. The list starts with what stays on this Machine, then the
//! title and description editor; then what shipping turns on: the checks failing first,
//! the branch with Push and Commit and push, the conflicts and the preview;
//! then the todos, and the comments last, unresolved first as compact rows
//! that open one at a time. A refresh that failed says so with its time; it never
//! shows stale green. The feed follows only while this tab shows.

mod rows;

pub(crate) use rows::tools;

use std::cell::Cell;
use std::rc::Rc;

use ensemblr_ui::probe::Probe as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AppContext as _, Context, Entity, IntoElement, ListAlignment, ListState, ParentElement as _,
    Pixels, Point, Render, Styled as _, Subscription, Window, list, px,
};
use gpui_component::input::{InputEvent, InputState, TextareaState};
use gpui_component::{ActiveTheme as _, v_flex};

use super::{menus, parts};
use crate::model::review::checks::{self, ChecksRow};
use crate::state::review::{ReviewState, ThreadRef};
use crate::strings::review::checks as words;
use crate::ui::sidebar::menu::OpenMenu;

/// How far past the viewport the list lays rows out.
const OVERDRAW: f32 = 300.;

/// The fields the tab writes in.
pub(crate) struct Fields {
    title: Entity<InputState>,
    body: Entity<TextareaState>,
    todo: Entity<InputState>,
    /// The pull request the title and description were seeded from.
    seeded: Option<u64>,
}

/// The Checks tab.
pub(crate) struct ChecksTab {
    review: Entity<ReviewState>,
    rows: Vec<ChecksRow>,
    laid: Option<u64>,
    list: ListState,
    /// Something has scrolled under the pinned pull request.
    scrolled: Rc<Cell<bool>>,
    /// Rows run on past the panel's foot.
    below: Rc<Cell<bool>>,
    fields: Option<Fields>,
    /// The title and description editor is open over an existing pull
    /// request, whose title the head already shows.
    editing: bool,
    /// The folds the user opened.
    opened: checks::Opened,
    /// The thread opened to its whole body and actions.
    expanded: checks::Expanded<ThreadRef>,
    menu: Option<OpenMenu>,
    subscriptions: Vec<Subscription>,
}

impl ChecksTab {
    /// The tab for `review`.
    pub(crate) fn new(review: Entity<ReviewState>, cx: &mut Context<'_, Self>) -> Self {
        let list = ListState::new(0, ListAlignment::Top, px(OVERDRAW));
        let scrolled = Rc::new(Cell::new(false));
        let below = Rc::new(Cell::new(false));
        let (tab, seen, watched) = (cx.entity().downgrade(), scrolled.clone(), list.clone());
        let seen_below = below.clone();
        list.set_scroll_handler(move |_, _, cx| {
            // The list holds its own state while it calls this, so its
            // offset is read once it lets go.
            let (tab, seen, watched) = (tab.clone(), seen.clone(), watched.clone());
            let seen_below = seen_below.clone();
            cx.defer(move |cx| {
                let top = watched.logical_scroll_top();
                let now = top.item_ix > 0 || top.offset_in_item > px(0.);
                let under = more_below(&watched);
                let moved = seen.replace(now) != now;
                if seen_below.replace(under) != under || moved {
                    let _gone = tab.update(cx, |_, cx| cx.notify());
                }
            });
        });
        parts::tab(review, Self::relayout, cx, |review, subscriptions| Self {
            review,
            rows: Vec::new(),
            laid: None,
            list,
            scrolled,
            below,
            fields: None,
            editing: false,
            opened: checks::Opened::default(),
            expanded: checks::Expanded::default(),
            menu: None,
            subscriptions,
        })
    }

    /// Opens `thread`'s menu at `at`.
    pub(crate) fn open_menu(
        &mut self,
        thread: ThreadRef,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let review = self.review.clone();
        review.update(cx, |review, _| review.set_thread(thread.clone()));
        self.menu = Some(OpenMenu::open(
            at,
            window,
            cx,
            move |menu, window, cx| menus::thread(menu, &review, thread, window, cx),
            |this: &mut Self, cx| {
                this.menu = None;
                cx.notify();
            },
        ));
        cx.notify();
    }

    /// Lays the rows out when the pull request or the review changed.
    fn relayout(&mut self, cx: &gpui::App) {
        let state = self.review.read(cx);
        let revision = state.shown().revision;
        if self.laid == Some(revision) {
            return;
        }
        let rows = state.shown().checks.as_ref().map_or_else(
            || vec![ChecksRow::Pull],
            |view| checks::rows(view, &state.shown().review, self.opened),
        );
        // Over a pull request, the editor waits for Edit, unless the user
        // has written in it already.
        let draft = state.draft();
        let touched = draft.title_touched || draft.body_touched;
        let has_pr = state
            .shown()
            .checks
            .as_ref()
            .is_some_and(|view| view.pr.is_some());
        let rows: Vec<ChecksRow> = rows
            .into_iter()
            .filter(|row| *row != ChecksRow::Editor || !has_pr || self.editing || touched)
            .collect();
        if rows == self.rows {
            self.list.remeasure();
        } else {
            self.list.reset(rows.len());
        }
        self.rows = rows;
        self.laid = Some(revision);
    }

    /// Opens or closes `fold`.
    pub(crate) fn toggle_fold(&mut self, fold: checks::Fold, cx: &mut Context<'_, Self>) {
        match fold {
            checks::Fold::Passed(_) => self.opened.passed = !self.opened.passed,
            checks::Fold::Resolved(_) => self.opened.resolved = !self.opened.resolved,
            checks::Fold::Details { .. } => self.opened.details = !self.opened.details,
        }
        self.laid = None;
        cx.notify();
    }

    /// Whether `fold` is open.
    pub(crate) const fn is_open(&self, fold: checks::Fold) -> bool {
        match fold {
            checks::Fold::Passed(_) => self.opened.passed,
            checks::Fold::Resolved(_) => self.opened.resolved,
            checks::Fold::Details { .. } => self.opened.details,
        }
    }

    /// Opens `thread` to its whole body and actions, closing the last; or
    /// closes it when it is the open one.
    pub(crate) fn toggle_thread(&mut self, thread: ThreadRef, cx: &mut Context<'_, Self>) {
        self.expanded.toggle(thread);
        self.remeasure(cx);
    }

    /// Same rows, new heights: the next layout remeasures them.
    fn remeasure(&mut self, cx: &mut Context<'_, Self>) {
        self.laid = None;
        cx.notify();
    }

    /// Whether `thread` is the open one.
    pub(crate) fn is_expanded(&self, thread: &ThreadRef) -> bool {
        self.expanded.is(thread)
    }

    /// Opens or closes the title and description editor over a pull request.
    pub(crate) fn toggle_editing(&mut self, cx: &mut Context<'_, Self>) {
        self.editing = !self.editing;
        self.laid = None;
        cx.notify();
    }

    /// The fields, made the first time the tab draws, and seeded from the
    /// pull request when it is a new one.
    fn fields(
        &mut self,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> (
        Entity<InputState>,
        Entity<TextareaState>,
        Entity<InputState>,
    ) {
        if self.fields.is_none() {
            let fields = self.make_fields(window, cx);
            self.fields = Some(fields);
        }
        let draft = self.review.read(cx).draft();
        let Some(fields) = self.fields.as_mut() else {
            return self.make_fields(window, cx).inputs();
        };
        if draft.seeded != fields.seeded {
            // `set_value` sends no Change, so seeding touches nothing.
            fields.title.update(cx, |input, cx| {
                input.set_value(draft.title.clone(), window, cx);
            });
            fields.body.update(cx, |input, cx| {
                input.set_value(draft.body.clone(), window, cx);
            });
            fields.seeded = draft.seeded;
        }
        fields.inputs()
    }

    /// The fields, each keeping the draft as the user types.
    fn make_fields(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> Fields {
        let title = cx.new(|cx| InputState::new(window, cx).placeholder(words::TITLE_PLACEHOLDER));
        let body = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder(words::BODY_PLACEHOLDER)
                .submit_on_enter(false)
        });
        let todo = cx.new(|cx| InputState::new(window, cx).placeholder(words::TODO_PLACEHOLDER));
        self.subscriptions
            .push(cx.subscribe(&title, |this, input, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    let text = input.read(cx).value().to_string();
                    this.review.update(cx, |review, _| {
                        review.set_draft(|draft| {
                            draft.title = text;
                            draft.title_touched = true;
                        });
                    });
                }
            }));
        self.subscriptions
            .push(cx.subscribe(&body, |this, input, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    let text = input.read(cx).value().to_string();
                    this.review.update(cx, |review, _| {
                        review.set_draft(|draft| {
                            draft.body = text;
                            draft.body_touched = true;
                        });
                    });
                }
            }));
        self.subscriptions.push(cx.subscribe_in(
            &todo,
            window,
            |this, input, event: &InputEvent, window, cx| {
                if !matches!(event, InputEvent::PressEnter { .. }) {
                    return;
                }
                let text = input.read(cx).value().trim().to_owned();
                if text.is_empty() {
                    return;
                }
                input.update(cx, |input, cx| input.set_value("", window, cx));
                let handle = Some(window.window_handle());
                this.review
                    .update(cx, |review, cx| review.add_todo(text, handle, cx));
            },
        ));
        Fields {
            title,
            body,
            todo,
            seeded: None,
        }
    }
}

impl Fields {
    /// The three fields.
    fn inputs(
        &self,
    ) -> (
        Entity<InputState>,
        Entity<TextareaState>,
        Entity<InputState>,
    ) {
        (self.title.clone(), self.body.clone(), self.todo.clone())
    }
}

/// Whether `list`'s rows run on past its foot.
fn more_below(list: &ListState) -> bool {
    list.max_offset_for_scrollbar().y + list.scroll_px_offset_for_scrollbar().y > px(1.)
}

impl Render for ChecksTab {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        // A no-op unless the review moved since the rows were laid out.
        self.relayout(cx);
        let (title, body, todo) = self.fields(window, cx);
        let tab = cx.entity().downgrade();
        let rows = self.rows.clone();
        let checks = self.review.read(cx).shown().checks.clone();
        let head = rows::pull(&cx.entity(), &self.review, checks.as_deref(), cx);
        let top = self.list.logical_scroll_top();
        let scrolled = top.item_ix > 0 || top.offset_in_item > px(0.);
        self.scrolled.set(scrolled);
        // Rows run on under the panel's foot: the last one fades there
        // rather than being cut.
        let below = more_below(&self.list);
        self.below.set(below);
        v_flex()
            .size_full()
            .child({
                // The hairline shows once a row slides under the head; its
                // room is kept either way, so nothing shifts.
                let pinned = parts::hairline_bottom(gpui::div().flex_none(), window, cx);
                if scrolled {
                    pinned.child(head)
                } else {
                    pinned.border_color(gpui::transparent_black()).child(head)
                }
            })
            .child(
                // A wrapper, which a probe can mark: the scenes scroll it.
                gpui::div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .probe("checks-list")
                    .child(
                        list(self.list.clone(), move |index, window, cx| {
                            let (Some(row), Some(tab)) = (rows.get(index), tab.upgrade()) else {
                                return gpui::Empty.into_any_element();
                            };
                            let inputs = rows::Inputs {
                                title: &title,
                                body: &body,
                                todo: &todo,
                            };
                            // A list lays a row out at its own width: rows span the tab.
                            gpui::div()
                                .w_full()
                                .child(rows::row(&tab, row, &inputs, window, cx))
                                .into_any_element()
                        })
                        .size_full()
                        .pb_3(),
                    )
                    .when(below, |area| {
                        area.child(ensemblr_ui::chrome::fade_into(cx.theme().background).bottom_0())
                    }),
            )
            .children(self.menu.as_ref().map(OpenMenu::render))
    }
}
