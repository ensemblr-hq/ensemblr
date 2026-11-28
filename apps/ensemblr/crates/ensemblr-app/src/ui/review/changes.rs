//! The Changes tab (plan §1.3, §3.3): the banner of a stopped operation
//! and the files in a virtualized list of 28 px rows, conflicts first,
//! flat or by folder: each its type's icon, its path in mono, its numbers
//! and its status's mark (shape, not colour alone); a viewed file fades.
//! A click opens its diff, a right click its menu. Its tools, the
//! grouping and the source, sit at the tab strip's end (`tools`). Its one
//! question: what did this Workspace change, and what is left to look at?

mod row;
mod tools;

pub(crate) use tools::tools;

use ensemblr_ui::type_ramp::TypeRamp as _;
use std::ops::Range;

use ensemblr_client::{ChangeList, ChangesProblem};
use ensemblr_core::RepoPath;
use ensemblr_core::review::DiffSource;
use ensemblr_lang::Msg;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::scrollbars;
use gpui::{
    AnyElement, App, Context, Entity, FontWeight, IntoElement, MouseDownEvent, ParentElement as _,
    Render, Styled as _, Subscription, UniformListScrollHandle, Window, div, px, uniform_list,
};
use gpui_component::button::Button;
use gpui_component::{ActiveTheme as _, Icon, h_flex, v_flex};

use ensemblr_ui::focus::ArrowKeys as _;

use super::{commands, menus, parts};
use crate::command::review::ReviewCommand;
use crate::model::review::changes::{self, ChangeRow, Grouping};
use crate::state::review::ReviewState;
use crate::strings::review::panel as words;
use crate::ui::sidebar::menu::OpenMenu;

/// The Changes tab.
pub(crate) struct ChangesTab {
    review: Entity<ReviewState>,
    rows: Vec<ChangeRow>,
    /// What the rows were laid out for.
    laid: Option<(u64, Grouping, usize)>,
    scroll: UniformListScrollHandle,
    menu: Option<OpenMenu>,
    _subscriptions: Vec<Subscription>,
}

impl ChangesTab {
    /// The tab for `review`.
    pub(crate) fn new(review: Entity<ReviewState>, cx: &mut Context<'_, Self>) -> Self {
        parts::tab(review, Self::relayout, cx, |review, subscriptions| Self {
            review,
            rows: Vec::new(),
            laid: None,
            scroll: UniformListScrollHandle::new(),
            menu: None,
            _subscriptions: subscriptions,
        })
    }

    /// How many rows it lays out.
    #[cfg(test)]
    pub(crate) fn row_count(&self) -> usize {
        self.rows.len()
    }

    /// Lays the rows out again when the list, the layout or the closed
    /// folders changed: never in `render`.
    fn relayout(&mut self, cx: &App) {
        let state = self.review.read(cx);
        let view = state.view();
        let laid = (state.shown().revision, view.grouping, view.collapsed.len());
        if self.laid == Some(laid) {
            return;
        }
        self.rows = state
            .shown()
            .changes
            .as_ref()
            .map(|list| changes::rows(list, view.grouping, &view.collapsed))
            .unwrap_or_default();
        self.laid = Some(laid);
    }

    /// Opens a row's menu at `at`: a file's, or a folder's as All files
    /// gives it.
    fn open_menu(
        &mut self,
        path: RepoPath,
        folder: bool,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let review = self.review.clone();
        self.menu = Some(OpenMenu::open(
            event.position,
            window,
            cx,
            move |menu, window, cx| {
                if folder {
                    menus::file_row(menu, &review, &path, true, window, cx)
                } else {
                    menus::change_row(menu, &review, &path, window, cx)
                }
            },
            |this: &mut Self, cx| {
                this.menu = None;
                cx.notify();
            },
        ));
        cx.notify();
    }

    /// The rows in `range`.
    fn rows_in(&self, range: Range<usize>, cx: &mut Context<'_, Self>) -> Vec<AnyElement> {
        let state = self.review.read(cx);
        let Some(list) = state.shown().changes.clone() else {
            return Vec::new();
        };
        let front = state.front_path().cloned();
        let read_only = state.read_only();
        range
            .filter_map(|index| self.rows.get(index).cloned())
            .map(|row| match row {
                ChangeRow::Heading { group, count } => row::heading(group, count, cx),
                ChangeRow::Folder {
                    path,
                    label,
                    depth,
                    collapsed,
                } => self.folder(path, &label, depth, collapsed, cx),
                ChangeRow::File {
                    index,
                    depth,
                    viewed,
                } => match list.files.get(index) {
                    // A child worktree's changes carry no Viewed marks.
                    Some(file) if read_only => {
                        self.file(file, depth, false, front.as_ref() == Some(&file.path), cx)
                    }
                    Some(file) => {
                        self.file(file, depth, viewed, front.as_ref() == Some(&file.path), cx)
                    }
                    None => div().h(px(parts::ROW)).into_any_element(),
                },
            })
            .collect()
    }

    /// What shows above the list: a stopped operation, a degraded list.
    fn notes(&self, list: &ChangeList, cx: &Context<'_, Self>) -> Option<AnyElement> {
        if let Some(operation) = list.operation {
            return Some(self.stopped(operation, cx));
        }
        list.degraded.map(|problem: ChangesProblem| {
            parts::quiet(words::degraded(problem), cx)
                .pt_2()
                .into_any_element()
        })
    }

    /// The banner of a stopped operation: tinted in the failed hue, its
    /// words and Resolve conflicts.
    fn stopped(&self, operation: ensemblr_client::GitOperation, cx: &App) -> AnyElement {
        let review = self.review.clone();
        // The banner's one action: the agent resolves them.
        let resolve = Button::new("changes-resolve")
            .outline()
            .dense()
            .label(crate::strings::review::checks::RESOLVE)
            .on_click(move |_, window, cx| {
                commands::run(ReviewCommand::ResolveConflicts, &review, window, cx);
            });
        let text = v_flex()
            .flex_1()
            .min_w(px(BANNER_TEXT_MIN))
            .text_small()
            .child(
                div()
                    .font_weight(FontWeight::MEDIUM)
                    .child(words::operation(operation)),
            )
            .child(
                div()
                    .text_color(cx.theme().muted_foreground)
                    .child(words::OPERATION_NEXT),
            );
        // The words and the button share a row while the words keep room
        // to read; narrower, the button takes its own row.
        parts::failed_banner(
            h_flex()
                .flex_wrap()
                .items_start()
                .gap_2()
                .child(text)
                .child(resolve),
            cx,
        )
        .m_2()
        .into_any_element()
    }
}

/// The least width the stopped operation's words keep beside its button;
/// under it the button wraps to its own row.
const BANNER_TEXT_MIN: f32 = 200.;
/// The empty state's circle.
const EMPTY_CIRCLE: f32 = 40.;
/// The empty state's line, at its widest.
const EMPTY_MOST: f32 = 280.;

/// The list with nothing in it: a pull request in a quiet circle, a title
/// and its line.
fn empty((title, line): (Msg, Msg), cx: &App) -> AnyElement {
    let muted = cx.theme().muted_foreground;
    v_flex()
        .w_full()
        .items_center()
        .gap_3()
        .pt_10()
        .px_4()
        .child(
            div()
                .flex()
                .items_center()
                .justify_center()
                .size(px(EMPTY_CIRCLE))
                .rounded_full()
                .bg(cx.theme().muted)
                .child(
                    Icon::default()
                        .path("icons/git-pull-request.svg")
                        .size_5()
                        .text_color(muted),
                ),
        )
        .child(
            v_flex()
                .items_center()
                .gap_1()
                .max_w(px(EMPTY_MOST))
                .child(
                    div()
                        .text_body()
                        .font_weight(FontWeight::MEDIUM)
                        .child(title),
                )
                .child(
                    div()
                        .text_small()
                        .text_center()
                        .text_color(muted)
                        .child(line),
                ),
        )
        .into_any_element()
}

impl Render for ChangesTab {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        // A no-op unless the feed moved since the rows were laid out: a
        // view drawn before its observer ran still shows the latest.
        self.relayout(cx);
        let (list, source) = {
            let state = self.review.read(cx);
            (state.shown().changes.clone(), state.view().source)
        };
        let body: AnyElement = match &list {
            None => parts::quiet(words::LOADING, cx).pt_3().into_any_element(),
            Some(list) if list.files.is_empty() => empty(
                if source == DiffSource::Uncommitted {
                    words::NOTHING_UNCOMMITTED
                } else {
                    words::NO_CHANGES
                },
                cx,
            ),
            // The rows keep the bar's strip clear, so a file's counts never
            // run under it.
            Some(_) => div()
                .relative()
                .flex_1()
                .min_h_0()
                .child(
                    uniform_list(
                        "changes-rows",
                        self.rows.len(),
                        cx.processor(|this: &mut Self, range: Range<usize>, _, cx| {
                            this.rows_in(range, cx)
                        }),
                    )
                    .track_scroll(&self.scroll)
                    .size_full()
                    .p_1()
                    .pr(px(scrollbars::GUTTER))
                    .arrow_keys(),
                )
                .child(scrollbars::pane_edge(&self.scroll))
                .into_any_element(),
        };
        let notes = list.as_ref().and_then(|list| self.notes(list, cx));
        v_flex()
            .size_full()
            .children(notes)
            .child(body)
            .children(self.menu.as_ref().map(OpenMenu::render))
    }
}
