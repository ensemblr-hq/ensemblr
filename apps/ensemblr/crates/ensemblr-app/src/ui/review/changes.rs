//! The Changes tab (plan §1.3, §3.3): its source menu (All changes,
//! Uncommitted, the branch's commits, Discard all uncommitted…), flat or by
//! folder, how many files are viewed, the banner of a stopped operation,
//! and the files in a virtualized list of 28 px rows, conflicts first:
//! each a status letter (shape, not colour alone), its name with its
//! folder in secondary, `+a −r` and a Viewed box. A click opens its diff,
//! a right click its menu. Its one question: what did this Workspace
//! change, and what is left to look at?

use ensemblr_ui::type_ramp::TypeRamp as _;
use std::ops::Range;

use ensemblr_client::{ChangeList, ChangesProblem, DiscardScope};
use ensemblr_core::RepoPath;
use ensemblr_core::review::{ChangeStatus, DiffSource};
use ensemblr_ui::menu::{Menu, Row};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::probe::Probe as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Context, ElementId, Entity, FontWeight, InteractiveElement as _, IntoElement,
    MouseButton, MouseDownEvent, ParentElement as _, Render, SharedString,
    StatefulInteractiveElement as _, Styled as _, Subscription, UniformListScrollHandle, Window,
    div, px, uniform_list,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::checkbox::Checkbox;
use gpui_component::menu::DropdownMenu as _;
use gpui_component::{ActiveTheme as _, Icon, IconName, Selectable as _, h_flex, v_flex};

use ensemblr_ui::focus::{ArrowKeys as _, Reach as _};

use super::{commands, menus, parts};
use crate::command::review::ReviewCommand;
use crate::model::review::changes::{self, ChangeRow, Grouping};
use crate::state::review::ReviewState;
use crate::strings::review::panel as words;
use crate::ui::sidebar::menu::OpenMenu;

/// How far a folder level indents.
const INDENT: f32 = 12.;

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
                    menus::file_row(menu, &review, path, true, window, cx)
                } else {
                    menus::change_row(menu, &review, path, window, cx)
                }
            },
            |this: &mut Self, cx| {
                this.menu = None;
                cx.notify();
            },
        ));
        cx.notify();
    }

    /// The toolbar: the source menu, flat or by folder, the viewed count.
    fn toolbar(
        &self,
        list: Option<&ChangeList>,
        window: &Window,
        cx: &mut Context<'_, Self>,
    ) -> AnyElement {
        let state = self.review.read(cx);
        let view = state.view();
        let commits = state.shown().commits.clone();
        let source = view.source;
        let label: SharedString = match source {
            DiffSource::AllChanges => words::ALL_CHANGES.into(),
            DiffSource::Uncommitted => words::UNCOMMITTED.into(),
            DiffSource::Commit { commit } => commits
                .iter()
                .find(|info| info.id == commit)
                .map_or_else(
                    || commit.to_string().chars().take(7).collect(),
                    words::commit,
                )
                .into(),
        };
        let review = self.review.clone();
        let workspace = state.shown().workspace;
        let set = move |source: DiffSource| {
            let review = review.clone();
            move |_: &gpui::ClickEvent, _: &mut Window, cx: &mut App| {
                if let Some(workspace) = workspace {
                    review.update(cx, |review, cx| {
                        review.update_view(workspace, |view| view.source = source, cx);
                    });
                }
            }
        };
        let discard = self.review.clone();
        let menu = Button::new("changes-source")
            .probe("changes-source")
            .ghost()
            .dense()
            .label(label)
            .icon(Icon::new(IconName::ChevronDown).size_3p5())
            .dropdown_menu(move |menu, window, cx| {
                let mut rows = Menu::new()
                    .row(
                        Row::new(words::ALL_CHANGES)
                            .checked(source == DiffSource::AllChanges)
                            .on_click(set(DiffSource::AllChanges)),
                    )
                    .row(
                        Row::new(words::UNCOMMITTED)
                            .checked(source == DiffSource::Uncommitted)
                            .on_click(set(DiffSource::Uncommitted)),
                    );
                if !commits.is_empty() {
                    rows = rows.heading(words::COMMITS);
                    for info in &commits {
                        let commit = DiffSource::Commit { commit: info.id };
                        rows = rows.row(
                            Row::new(words::commit(info))
                                .checked(source == commit)
                                .on_click(set(commit)),
                        );
                    }
                }
                let discard = discard.clone();
                let id = crate::command::CommandId::Review(ReviewCommand::DiscardAllUncommitted);
                let live = crate::command::availability(id, &menus::ctx(&discard, cx)).is_live();
                rows.row(crate::ui::destructive::menu_row(
                    Row::new(crate::strings::commands::label(id))
                        .shortcut(crate::command::action(id))
                        .disabled(!live)
                        .on_click(move |_, window, cx| {
                            super::dialogs::discard(
                                discard.clone(),
                                DiscardScope::AllUncommitted,
                                None,
                                window,
                                cx,
                            );
                        }),
                ))
                .build(menu, window, cx)
            });
        let viewed = list.map(changes::viewed).filter(|(_, of)| *of > 0);
        parts::hairline_bottom(h_flex(), window, cx)
            .h(px(36.))
            .flex_none()
            .px_2()
            .gap_1()
            .child(menu)
            .child(div().flex_1())
            .children(viewed.map(|(seen, of)| {
                div()
                    .px_1()
                    .text_small()
                    .font_features(parts::tnum())
                    .text_color(cx.theme().muted_foreground)
                    .child(words::viewed(seen, of))
            }))
            .child(self.grouping(view.grouping, cx))
            .into_any_element()
    }

    /// Flat or by folder: two small ghost buttons, the chosen one marked.
    fn grouping(&self, grouping: Grouping, cx: &Context<'_, Self>) -> AnyElement {
        let workspace = self.review.read(cx).shown().workspace;
        let button = |id: &'static str, label: &'static str, this: Grouping| {
            let review = self.review.clone();
            Button::new(id)
                .ghost()
                .dense()
                .label(label)
                .selected(grouping == this)
                .on_click(move |_, _, cx| {
                    if let Some(workspace) = workspace {
                        review.update(cx, |review, cx| {
                            review.update_view(workspace, |view| view.grouping = this, cx);
                        });
                    }
                })
        };
        h_flex()
            .gap_1()
            .child(button("changes-flat", words::FLAT, Grouping::Flat))
            .child(button("changes-folders", words::FOLDERS, Grouping::Folders))
            .into_any_element()
    }

    /// The rows in `range`.
    fn rows_in(&self, range: Range<usize>, cx: &mut Context<'_, Self>) -> Vec<AnyElement> {
        let state = self.review.read(cx);
        let Some(list) = state.shown().changes.clone() else {
            return Vec::new();
        };
        let cursor = state.view().cursor;
        range
            .filter_map(|index| self.rows.get(index).cloned())
            .map(|row| match row {
                ChangeRow::Heading { group, count } => heading(group, count, cx),
                ChangeRow::Folder {
                    path,
                    label,
                    depth,
                    collapsed,
                } => self.folder(path, label, depth, collapsed, cx),
                ChangeRow::File {
                    index,
                    depth,
                    viewed,
                } => match list.files.get(index) {
                    Some(file) => {
                        self.file(file, depth, viewed, cursor.as_ref() == Some(&file.path), cx)
                    }
                    None => div().h(px(parts::ROW)).into_any_element(),
                },
            })
            .collect()
    }

    /// A folder's row: a click opens or closes it.
    fn folder(
        &self,
        path: RepoPath,
        label: String,
        depth: u16,
        collapsed: bool,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let review = self.review.clone();
        let workspace = self.review.read(cx).shown().workspace;
        let chevron = if collapsed {
            IconName::ChevronRight
        } else {
            IconName::ChevronDown
        };
        h_flex()
            .id(ElementId::from(SharedString::from(format!(
                "change-folder-{path}"
            ))))
            .probe(format!("change-folder-{path}"))
            .h(px(parts::ROW))
            .w_full()
            .px_2()
            .pl(px(8. + f32::from(depth) * INDENT))
            .gap_2()
            .rounded_md()
            .text_body()
            .text_color(cx.theme().muted_foreground)
            .hover(|style| style.bg(parts::hover_fill(cx)))
            .cursor_pointer()
            .child(Icon::new(chevron).size_3p5())
            .child(div().min_w_0().truncate().child(label))
            .on_mouse_down(MouseButton::Right, {
                let path = path.clone();
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    this.open_menu(path.clone(), true, event, window, cx);
                })
            })
            .on_click(move |_, _, cx| {
                if let Some(workspace) = workspace {
                    let path = path.clone();
                    review.update(cx, |review, cx| {
                        review.update_view(
                            workspace,
                            |view| {
                                if !view.collapsed.remove(&path) {
                                    view.collapsed.insert(path);
                                }
                            },
                            cx,
                        );
                    });
                }
            })
            .into_any_element()
    }

    /// A file's row.
    fn file(
        &self,
        file: &ensemblr_core::review::ChangedFile,
        depth: u16,
        viewed: bool,
        selected: bool,
        cx: &mut Context<'_, Self>,
    ) -> AnyElement {
        let path = file.path.clone();
        let (name, folder) = match path.as_str().rsplit_once('/') {
            Some((folder, name)) if depth == 0 => (name.to_owned(), Some(folder.to_owned())),
            Some((_, name)) => (name.to_owned(), None),
            None => (path.to_string(), None),
        };
        let (open, check, menu) = (self.review.clone(), self.review.clone(), path.clone());
        let id = ElementId::from(SharedString::from(format!("change-{path}")));
        let viewed_path = path.clone();
        let renamed = match &file.status {
            ChangeStatus::Renamed { from } => Some(format!("\u{2190} {}", from.file_name())),
            _ => None,
        };
        let label = words::file_label(&name, &file.status);
        h_flex()
            .id(id)
            .probe(format!("change-{name}"))
            .aria_label(label)
            .h(px(parts::ROW))
            .w_full()
            .pl(px(8. + f32::from(depth) * INDENT))
            .pr_1()
            .gap_2()
            .rounded_md()
            .when(selected, |row| row.bg(parts::selected_fill(cx)))
            // Hover never hides the selection.
            .when(!selected, |row| row.hover(|style| style.bg(parts::hover_fill(cx))))
            .cursor_pointer()
            .child(parts::status_letter(&file.status, cx))
            .child(
                h_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_2()
                    .child(
                        div()
                            .flex_none()
                            .max_w_full()
                            .truncate()
                            .text_body()
                            .text_color(cx.theme().foreground)
                            .when(
                                file.status == ChangeStatus::Deleted,
                                gpui::Styled::line_through,
                            )
                            .child(name),
                    )
                    .children(folder.into_iter().chain(renamed).map(|folder| {
                        div()
                            .min_w_0()
                            .truncate()
                            .text_small()
                            .text_color(ensemblr_ui::ink::meta(cx))
                            .child(folder)
                    })),
            )
            .child(parts::stats(changes::stats(file), cx).unwrap_or_else(|| {
                // Binary, or too big to count: a dash, not a zero.
                div()
                    .flex_none()
                    .text_small()
                    .text_color(cx.theme().muted_foreground)
                    .child("\u{2014}")
            }))
            .child(
                div()
                    .flex_none()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
                        Checkbox::new(SharedString::from(format!("viewed-{path}")))
                            .checked(viewed)
                            .on_click(move |viewed: &bool, window, cx| {
                                let handle = Some(window.window_handle());
                                let path = viewed_path.clone();
                                check.update(cx, |review, cx| {
                                    review.set_viewed(path, *viewed, handle, cx);
                                });
                            }),
                    ),
            )
            .on_click(move |_, window, cx| {
                commands::on_file(ReviewCommand::OpenDiff, &open, path.clone(), window, cx);
            })
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    this.open_menu(menu.clone(), false, event, window, cx);
                }),
            )
            // Tab reaches it, ↑ ↓ step the list, ↵ opens its diff.
            .reachable()
            .into_any_element()
    }

    /// What shows above the list: a stopped operation, a degraded list.
    fn notes(&self, list: &ChangeList, cx: &Context<'_, Self>) -> Option<AnyElement> {
        if let Some(operation) = list.operation {
            return Some(
                h_flex()
                    .m_2()
                    .px_3()
                    .py_2()
                    .gap_2()
                    .items_start()
                    .rounded_lg()
                    .bg(cx.theme().muted)
                    .text_body()
                    .child(div().mt(px(3.)).child(crate::ui::status_mark::status_mark(
                        ensemblr_core::activity::Mark::Failed {
                            failure: ensemblr_core::timeline::TurnFailure::Refusal,
                        },
                        cx,
                    )))
                    // The words and the button share a row while the words
                    // keep room to read; narrower, the button takes its own
                    // row under them.
                    .child(
                        h_flex()
                            .flex_1()
                            .min_w_0()
                            .flex_wrap()
                            .items_start()
                            .gap_2()
                            .child(
                                v_flex()
                                    .flex_1()
                                    .min_w(px(BANNER_TEXT_MIN))
                                    .child(
                                        div()
                                            .font_weight(FontWeight::MEDIUM)
                                            .child(words::operation(operation)),
                                    )
                                    .child(
                                        div()
                                            .text_color(cx.theme().muted_foreground)
                                            .child(words::OPERATION_NEXT),
                                    ),
                            )
                            .child({
                                // The banner's one action: the agent resolves them.
                                let review = self.review.clone();
                                Button::new("changes-resolve")
                                    .outline()
                                    .dense()
                                    .label(crate::strings::review::checks::RESOLVE)
                                    .on_click(move |_, window, cx| {
                                        commands::run(
                                            ReviewCommand::ResolveConflicts,
                                            &review,
                                            window,
                                            cx,
                                        );
                                    })
                            }),
                    )
                    .into_any_element(),
            );
        }
        list.degraded.map(|problem: ChangesProblem| {
            parts::quiet(words::degraded(problem), cx)
                .pt_2()
                .into_any_element()
        })
    }
}

/// The least width the stopped operation's words keep beside its button;
/// under it the button wraps to its own row.
const BANNER_TEXT_MIN: f32 = 240.;

/// A group's heading row.
fn heading(group: changes::Group, count: u32, cx: &App) -> AnyElement {
    h_flex()
        .h(px(parts::ROW))
        .px_3()
        .gap_2()
        .text_small()
        .font_weight(FontWeight::MEDIUM)
        .text_color(cx.theme().muted_foreground)
        .child(words::group(group))
        .child(div().font_features(parts::tnum()).child(count.to_string()))
        .into_any_element()
}

impl Render for ChangesTab {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        // A no-op unless the feed moved since the rows were laid out: a
        // view drawn before its observer ran still shows the latest.
        self.relayout(cx);
        let (list, source) = {
            let state = self.review.read(cx);
            (state.shown().changes.clone(), state.view().source)
        };
        let toolbar = self.toolbar(list.as_ref(), window, cx);
        let body: AnyElement = match &list {
            None => parts::quiet(words::LOADING, cx).pt_3().into_any_element(),
            Some(list) if list.files.is_empty() => parts::quiet(
                if source == DiffSource::Uncommitted {
                    words::NOTHING_UNCOMMITTED
                } else {
                    words::NO_CHANGES
                },
                cx,
            )
            .pt_3()
            .into_any_element(),
            Some(_) => uniform_list(
                "changes-rows",
                self.rows.len(),
                cx.processor(|this: &mut Self, range: Range<usize>, _, cx| this.rows_in(range, cx)),
            )
            .track_scroll(&self.scroll)
            .flex_1()
            .p_1()
            .arrow_keys()
            .into_any_element(),
        };
        let notes = list.as_ref().and_then(|list| self.notes(list, cx));
        v_flex()
            .size_full()
            .child(toolbar)
            .children(notes)
            .child(body)
            .children(self.menu.as_ref().map(OpenMenu::render))
    }
}
