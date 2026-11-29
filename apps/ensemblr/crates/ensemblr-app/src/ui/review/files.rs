//! All files (plan §1.2, §3.3): the worktree's tree in a virtualized list
//! of 28 px rows, listed a page at a time as folders open; ignored
//! entries dimmed; a large folder (`node_modules`) doesn't open by itself;
//! a folder's unlisted rest is one "N more" row that lists the next page.
//! A click opens a file in the preview tab, a double click keeps it open,
//! a click opens a folder; a right click its menu (`menus`). The file of
//! the preview tab in front stands out.

use ensemblr_ui::type_ramp::TypeRamp as _;
use std::ops::Range;

use ensemblr_client::{DirEntry, DirEntryKind};
use ensemblr_core::RepoPath;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::scrollbars;
use ensemblr_ui::tooltip::Tipped as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, ClickEvent, Context, ElementId, Entity, InteractiveElement as _, IntoElement,
    MouseButton, MouseDownEvent, ParentElement as _, Render, SharedString,
    StatefulInteractiveElement as _, Styled as _, Subscription, UniformListScrollHandle, Window,
    div, px, uniform_list,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::{ActiveTheme as _, Icon, IconName, h_flex, v_flex};

use ensemblr_ui::focus::{ArrowKeys as _, Reach as _};

use super::{commands, menus, parts};
use crate::command::CommandId;
use crate::command::review::ReviewCommand;
use crate::model::review::files::FileRow;
use crate::state::review::ReviewState;
use crate::strings::review::panel as words;
use crate::ui::sidebar::menu::OpenMenu;
use crate::ui::sidebar::nav::tip_with_keys;

/// How far a level indents.
const INDENT: f32 = 14.;

/// How strongly an ignored entry's icon shows: dimmed with its name.
const IGNORED: f32 = 0.5;

/// The All files tab.
pub(crate) struct FilesTab {
    review: Entity<ReviewState>,
    rows: Vec<FileRow>,
    laid: Option<u64>,
    scroll: UniformListScrollHandle,
    menu: Option<OpenMenu>,
    _subscriptions: Vec<Subscription>,
}

impl FilesTab {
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

    fn relayout(&mut self, cx: &App) {
        let state = self.review.read(cx);
        let revision = state.shown().revision;
        if self.laid == Some(revision) {
            return;
        }
        self.rows = state.view().tree.rows();
        self.laid = Some(revision);
    }

    /// Opens a folder, listing it again: a closed one isn't kept current, so
    /// it shows what it last held until the new page comes. A file opens
    /// in the preview tab, kept open as a tab of its own when `keep` (a
    /// double click).
    fn activate(
        &self,
        entry: &DirEntry,
        keep: bool,
        cx: &mut Context<'_, Self>,
        window: &mut Window,
    ) {
        let review = self.review.clone();
        if entry.kind != DirEntryKind::Directory {
            let path = entry.path.clone();
            if keep {
                commands::keep_open(ReviewCommand::OpenFile, &review, path, window, cx);
            } else {
                commands::on_file(ReviewCommand::OpenFile, &review, path, window, cx);
            }
            return;
        }
        let Some(workspace) = review.read(cx).shown().workspace else {
            return;
        };
        let dir = entry.path.clone();
        review.update(cx, |review, cx| {
            let mut opened = false;
            review.update_view(workspace, |view| opened = view.tree.toggle(&dir), cx);
            if opened {
                review.list_directory(workspace, Some(dir), 0, cx);
            }
        });
    }

    /// Lists `dir`'s next page.
    fn more(&self, dir: Option<RepoPath>, cx: &mut Context<'_, Self>) {
        self.review.update(cx, |review, cx| {
            if let Some(workspace) = review.shown().workspace {
                let offset = review.view().tree.listed(dir.as_ref());
                review.list_directory(workspace, dir, offset, cx);
            }
        });
    }

    fn open_menu(
        &mut self,
        entry: DirEntry,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let review = self.review.clone();
        let folder = entry.kind == DirEntryKind::Directory;
        self.menu = Some(OpenMenu::open(
            event.position,
            window,
            cx,
            move |menu, window, cx| menus::file_row(menu, &review, &entry.path, folder, window, cx),
            |this: &mut Self, cx| {
                this.menu = None;
                cx.notify();
            },
        ));
        cx.notify();
    }

    fn rows_in(&self, range: Range<usize>, cx: &mut Context<'_, Self>) -> Vec<AnyElement> {
        let front = self.review.read(cx).front_path().cloned();
        range
            .filter_map(|index| self.rows.get(index).cloned())
            .map(|row| match row {
                FileRow::Entry { entry, depth, open } => {
                    let selected = front.as_ref() == Some(&entry.path);
                    Self::entry(&entry, depth, open, selected, cx)
                }
                FileRow::More { dir, count, depth } => {
                    let id = ElementId::from(SharedString::from(format!(
                        "files-more-{}",
                        dir.as_ref().map_or("", RepoPath::as_str)
                    )));
                    h_flex()
                        .id(id)
                        .h(px(parts::ROW))
                        .w_full()
                        .pl(px(30. + f32::from(depth) * INDENT))
                        .rounded_md()
                        .text_small()
                        .text_color(cx.theme().muted_foreground)
                        .hover(|style| {
                            style
                                .bg(parts::hover_fill(cx))
                                .text_color(cx.theme().foreground)
                        })
                        .cursor_pointer()
                        .child(words::more(count))
                        .on_click(cx.listener(move |this, _, _, cx| this.more(dir.clone(), cx)))
                        .into_any_element()
                }
                FileRow::Loading { depth } => div()
                    .h(px(parts::ROW))
                    .pl(px(38. + f32::from(depth) * INDENT))
                    .flex()
                    .items_center()
                    .text_small()
                    .text_color(cx.theme().muted_foreground)
                    .child(words::LISTING)
                    .into_any_element(),
            })
            .collect()
    }

    /// An entry's row; `selected` while its file is the preview tab in
    /// front. A large folder's hint takes the room the name leaves and cuts
    /// itself short, whole in its tip, so the name is never what goes.
    fn entry(
        entry: &DirEntry,
        depth: u16,
        open: bool,
        selected: bool,
        cx: &mut Context<'_, Self>,
    ) -> AnyElement {
        let folder = entry.kind == DirEntryKind::Directory;
        let name = entry.path.file_name();
        let icon = if folder {
            ensemblr_ui::file_icon::folder(name, open)
        } else {
            ensemblr_ui::file_icon::file(name)
        };
        let chevron = folder.then_some(if open {
            IconName::ChevronDown
        } else {
            IconName::ChevronRight
        });
        let muted = cx.theme().muted_foreground;
        let text = if entry.ignored || name.starts_with('.') {
            muted
        } else {
            cx.theme().foreground
        };
        let id = ElementId::from(SharedString::from(format!("file-{}", entry.path)));
        let (clicked, pressed) = (entry.clone(), entry.clone());
        let hover = parts::hover_fill(cx);
        h_flex()
            .id(id)
            .probe(format!("file-{}", entry.path.file_name()))
            .h(px(parts::ROW))
            .w_full()
            .pl(px(8. + f32::from(depth) * INDENT))
            .pr_2()
            .gap_2()
            .rounded_md()
            .text_body()
            .text_color(text)
            .when(selected, |row| row.bg(parts::selected_fill(cx)))
            // Hover never hides the selection.
            .hover(move |style| if selected { style } else { style.bg(hover) })
            .cursor_pointer()
            .child(
                div()
                    .w(px(14.))
                    .flex_none()
                    .text_color(muted)
                    .children(chevron.map(|chevron| Icon::new(chevron).size_3p5())),
            )
            .child(
                icon.render(px(14.))
                    .when(entry.ignored, |icon| icon.opacity(IGNORED)),
            )
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .child(entry.path.file_name().to_owned()),
            )
            .when(entry.large && !open, |row| {
                row.child(
                    div()
                        .id(SharedString::from(format!("file-large-{}", entry.path)))
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_right()
                        .text_small()
                        .text_color(muted)
                        .tip(words::LARGE)
                        .child(words::LARGE),
                )
            })
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                this.activate(&clicked, event.click_count() == 2, cx, window);
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    this.open_menu(pressed.clone(), event, window, cx);
                }),
            )
            .reachable()
            .into_any_element()
    }
}

impl Render for FilesTab {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        // A no-op unless the tree moved since the rows were laid out.
        self.relayout(cx);
        let empty = self.rows.is_empty();
        v_flex()
            .size_full()
            .when(empty, |tab| {
                tab.child(parts::quiet(words::EMPTY_WORKTREE, cx).pt_3())
            })
            .when(!empty, |tab| {
                // The rows keep the bar's strip clear, so a long name or
                // "large" never runs under it.
                tab.child(
                    div()
                        .relative()
                        .flex_1()
                        .min_h_0()
                        .child(
                            uniform_list(
                                "files-rows",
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
                        .child(scrollbars::pane_edge(&self.scroll)),
                )
            })
            .children(self.menu.as_ref().map(OpenMenu::render))
    }
}

/// The tab strip's tool while All files shows: Go to file, the magnifier
/// that opens Go to File as its command (⌘P) does.
pub(crate) fn tools(tab: &Entity<FilesTab>, cx: &App) -> AnyElement {
    let review = tab.read(cx).review.clone();
    let command = ReviewCommand::SearchFiles;
    Button::new("files-go-to-file")
        .probe("files-go-to-file")
        .ghost()
        .dense()
        .icon(IconName::Search)
        .tip(tip_with_keys(words::GO_TO_FILE, CommandId::Review(command)))
        .on_click(move |_, window, cx| commands::run(command, &review, window, cx))
        .into_any_element()
}
