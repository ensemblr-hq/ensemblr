//! The Checks tab (plan §1.7, §3.3, ADR 0150): one virtualized list of
//! section rows. Its one question is "can this be merged, and if not,
//! what's in the way?"; the pull request's band answers it in the title
//! band (`ui::review::pr_band`, ADR 0155) with its number, its state and
//! its next action, and Refresh is the tab's one tool. The list runs the
//! pull request's title and description, the editor, Git status with Push
//! and Commit and push, the conflicts, the checks failing first, the
//! comments unresolved first as one-line rows that open one at a time,
//! then the todos. Over the list, a merge that couldn't be prepared and a
//! refresh that failed say so, the refresh with its time: the tab never
//! shows stale green ([`head`]).

mod rows;

pub(crate) use rows::{head, tools};

use std::cell::Cell;
use std::rc::Rc;

use ensemblr_core::WorkspaceId;
use ensemblr_ui::language::FollowsLanguage as _;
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
use crate::model::review::diff_rows;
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
    /// The Workspace and the pull request the title and description were
    /// seeded from: two Workspaces with no pull request differ too.
    seeded: Option<(Option<WorkspaceId>, Option<u64>)>,
}

/// The Checks tab.
pub(crate) struct ChecksTab {
    review: Entity<ReviewState>,
    rows: Vec<ChecksRow>,
    /// The Workspace and the revision the rows were laid out for.
    laid: Option<(Option<WorkspaceId>, u64)>,
    list: ListState,
    /// Rows run on past the panel's foot.
    below: Rc<Cell<bool>>,
    /// The room over the first row, as the list last measured it.
    top_room: Option<Pixels>,
    fields: Option<Fields>,
    /// The title and description editor is open over an existing pull
    /// request, whose title its details row already shows.
    editing: bool,
    /// The folds the user opened.
    opened: checks::Opened,
    /// The thread opened to its whole body and actions.
    expanded: checks::Expanded<ThreadRef>,
    menu: Option<OpenMenu>,
    subscriptions: Vec<Subscription>,
}

impl ChecksTab {
    /// The tab for `review`. Its list holds its own state while it calls the
    /// scroll handler, so the handler reads the offset once it lets go.
    pub(crate) fn new(review: Entity<ReviewState>, cx: &mut Context<'_, Self>) -> Self {
        let list = ListState::new(0, ListAlignment::Top, px(OVERDRAW));
        let below = Rc::new(Cell::new(false));
        let (tab, watched, seen_below) = (cx.entity().downgrade(), list.clone(), below.clone());
        list.set_scroll_handler(move |_, _, cx| {
            let (tab, watched, seen_below) = (tab.clone(), watched.clone(), seen_below.clone());
            cx.defer(move |cx| {
                let under = more_below(&watched);
                if seen_below.replace(under) != under {
                    let _gone = tab.update(cx, |_, cx| cx.notify());
                }
            });
        });
        parts::tab(review, Self::relayout, cx, |review, subscriptions| Self {
            review,
            rows: Vec::new(),
            laid: None,
            list,
            below,
            top_room: None,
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
        self.menu = Some(menus::open_thread(
            &self.review,
            thread,
            at,
            window,
            cx,
            |this: &mut Self, cx| {
                this.menu = None;
                cx.notify();
            },
        ));
        cx.notify();
    }

    /// Lays the rows out when the pull request or the review changed, as
    /// `cx` reads them. The list keeps its place: only the rows that differ
    /// are spliced in. Another Workspace's start at the top, with its editor,
    /// folds and threads closed. Over a pull request the editor waits for
    /// Edit, unless the user has written in it already.
    fn relayout(&mut self, cx: &gpui::App) {
        let state = self.review.read(cx);
        let laid = (state.shown().workspace, state.shown().revision);
        if self.laid == Some(laid) {
            return;
        }
        let other = self.laid.is_some_and(|(workspace, _)| workspace != laid.0);
        if other {
            self.editing = false;
            self.opened = checks::Opened::default();
            self.expanded = checks::Expanded::default();
        }
        let rows = state.shown().checks.as_ref().map_or_else(
            || vec![ChecksRow::Pull],
            |view| checks::rows(view, &state.shown().review, self.opened),
        );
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
        if other {
            self.list.reset(rows.len());
        } else {
            if let Some((replaced, count)) = diff_rows::splice(&self.rows, &rows) {
                self.list.splice(replaced, count);
            }
            self.list.remeasure();
        }
        self.rows = rows;
        self.laid = Some(laid);
    }

    /// Opens or closes `fold`.
    pub(crate) fn toggle_fold(&mut self, fold: checks::Fold, cx: &mut Context<'_, Self>) {
        match fold {
            checks::Fold::Passed(_) => self.opened.passed = !self.opened.passed,
            checks::Fold::Resolved(_) => self.opened.resolved = !self.opened.resolved,
        }
        self.laid = None;
        cx.notify();
    }

    /// Whether `fold` is open.
    pub(crate) const fn is_open(&self, fold: checks::Fold) -> bool {
        match fold {
            checks::Fold::Passed(_) => self.opened.passed,
            checks::Fold::Resolved(_) => self.opened.resolved,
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

    /// Keeps `room` over the first row, which the list measures again when
    /// the room changes.
    fn keep_top_room(&mut self, room: Option<Pixels>) {
        if self.top_room != room {
            self.top_room = room;
            self.list.remeasure_items(0..self.rows.len().min(1));
        }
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

    /// The title, body and todo fields, made in `window` the first time the
    /// tab draws, and seeded from the pull request when it is a new one;
    /// `set_value` sends no Change, so seeding touches nothing.
    pub(super) fn fields(
        &mut self,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> (
        Entity<InputState>,
        Entity<TextareaState>,
        Entity<InputState>,
    ) {
        let fields = match self.fields.take() {
            Some(fields) => fields,
            None => self.make_fields(window, cx),
        };
        let fields = self.fields.insert(fields);
        let state = self.review.read(cx);
        let (draft, workspace) = (state.draft(), state.shown().workspace);
        let seed = Some((workspace, draft.seeded));
        if seed != fields.seeded {
            fields.title.update(cx, |input, cx| {
                input.set_value(draft.title.clone(), window, cx);
            });
            fields.body.update(cx, |input, cx| {
                input.set_value(draft.body.clone(), window, cx);
            });
            fields.seeded = seed;
        }
        fields.inputs()
    }

    /// The fields, each keeping the draft as the user types.
    fn make_fields(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> Fields {
        let title = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder_following(window, cx, || words::TITLE_PLACEHOLDER)
        });
        let body = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder_following(window, cx, || words::BODY_PLACEHOLDER)
                .submit_on_enter(false)
        });
        let todo = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder_following(window, cx, || words::TODO_PLACEHOLDER)
        });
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
    /// The head over the rows' list. Rows run on under the panel's foot, so
    /// the last one fades there rather than being cut; the wrapper carries a
    /// probe for the scenes to scroll it by, and its rows span the tab, as a
    /// list lays a row out at its own width. While the tools float, the head
    /// starts below them, or without one the first row does, so the rows
    /// scroll under them; a list's own padding would hide a row there.
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        self.relayout(cx);
        let (title, body, todo) = self.fields(window, cx);
        let tab = cx.entity().downgrade();
        let rows = self.rows.clone();
        let below = more_below(&self.list);
        self.below.set(below);
        let head = head(&self.review, cx);
        let room = parts::padded_tools_room(self.review.read(cx));
        let top_room = room.filter(|_| head.is_none());
        self.keep_top_room(top_room);
        v_flex()
            .size_full()
            .when_some(room.filter(|_| head.is_some()), gpui::Styled::pt)
            .children(head)
            .child(
                gpui::div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .probe("checks-list")
                    .child(
                        list(self.list.clone(), move |index, _, cx| {
                            let (Some(row), Some(tab)) = (rows.get(index), tab.upgrade()) else {
                                return gpui::Empty.into_any_element();
                            };
                            let inputs = rows::Inputs {
                                title: &title,
                                body: &body,
                                todo: &todo,
                            };
                            gpui::div()
                                .w_full()
                                .when_some(top_room.filter(|_| index == 0), gpui::Styled::pt)
                                .child(rows::row(&tab, row, &inputs, cx))
                                .into_any_element()
                        })
                        .size_full()
                        .pb_3(),
                    )
                    .when(below, |area| {
                        area.child(ensemblr_ui::chrome::fade_into(cx.theme().background).bottom_0())
                    })
                    .children(parts::island_shade(
                        self.list.scroll_px_offset_for_scrollbar().y,
                        top_room,
                        cx,
                    ))
                    .child(parts::pane_bar(&self.list, top_room)),
            )
            .children(self.menu.as_ref().map(OpenMenu::render))
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_core::review::pr::PrPill;
    use gpui::{AppContext as _, ListOffset, TestAppContext, px};

    use super::{ChecksRow, ChecksTab};
    use crate::ui::review::fixtures;
    use crate::ui::review::tests::offline;

    #[gpui::test]
    fn opening_a_fold_keeps_the_lists_place(cx: &mut TestAppContext) {
        let (_, review) = offline(cx);
        cx.run_until_parked();
        let checks = Box::new(fixtures::checks(PrPill::Ready));
        review.update(cx, |review, cx| review.receive_checks(checks, cx));
        let tab = cx.new(|cx| ChecksTab::new(review, cx));

        tab.update(cx, |tab, cx| {
            tab.relayout(cx);
            let fold = tab.rows.iter().find_map(|row| match row {
                ChecksRow::Fold(fold) => Some(*fold),
                _ => None,
            });
            tab.list.scroll_to(ListOffset {
                item_ix: 1,
                offset_in_item: px(0.),
            });
            let before = tab.rows.len();
            tab.toggle_fold(fold.expect("the passed checks are folded"), cx);
            tab.relayout(cx);

            assert!(tab.rows.len() > before, "the fold opened");
            assert_eq!(tab.list.logical_scroll_top().item_ix, 1);
        });
    }
}
