//! All files (plan §1.2, §3.3): the worktree's tree in a virtualized list
//! of 28 px rows, listed a page at a time as folders open; ignored
//! entries dimmed; a large folder (`node_modules`) doesn't open by itself;
//! a folder's unlisted rest is one "N more" row that lists the next page.
//! A click opens a file, or a folder; a right click its menu (`menus`).

use ensemblr_ui::type_ramp::TypeRamp as _;
use std::ops::Range;

use ensemblr_client::{DirEntry, DirEntryKind};
use ensemblr_core::RepoPath;
use ensemblr_ui::probe::Probe as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Context, ElementId, Entity, InteractiveElement as _, IntoElement, MouseButton,
    MouseDownEvent, ParentElement as _, Render, SharedString, StatefulInteractiveElement as _,
    Styled as _, Subscription, UniformListScrollHandle, Window, div, px, uniform_list,
};
use gpui_component::{ActiveTheme as _, Icon, IconName, h_flex, v_flex};

use ensemblr_ui::focus::{ArrowKeys as _, Reach as _};

use super::{commands, menus, parts};
use crate::command::review::ReviewCommand;
use crate::model::review::files::FileRow;
use crate::state::review::ReviewState;
use crate::strings::review::panel as words;
use crate::ui::sidebar::menu::OpenMenu;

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
    /// in a tab.
    fn activate(&self, entry: &DirEntry, cx: &mut Context<'_, Self>, window: &mut Window) {
        let review = self.review.clone();
        if entry.kind != DirEntryKind::Directory {
            commands::on_file(
                ReviewCommand::OpenFile,
                &review,
                entry.path.clone(),
                window,
                cx,
            );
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
        range
            .filter_map(|index| self.rows.get(index).cloned())
            .map(|row| match row {
                FileRow::Entry { entry, depth, open } => Self::entry(&entry, depth, open, cx),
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

    fn entry(entry: &DirEntry, depth: u16, open: bool, cx: &mut Context<'_, Self>) -> AnyElement {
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
            .hover(|style| style.bg(parts::hover_fill(cx)))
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
                row.child(div().flex_1()).child(
                    div()
                        .flex_none()
                        .text_small()
                        .text_color(muted)
                        .child(words::LARGE),
                )
            })
            .on_click(cx.listener(move |this, _, window, cx| this.activate(&clicked, cx, window)))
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
                tab.child(
                    uniform_list(
                        "files-rows",
                        self.rows.len(),
                        cx.processor(|this: &mut Self, range: Range<usize>, _, cx| {
                            this.rows_in(range, cx)
                        }),
                    )
                    .track_scroll(&self.scroll)
                    .flex_1()
                    .p_1()
                    .arrow_keys(),
                )
            })
            .children(self.menu.as_ref().map(OpenMenu::render))
    }
}
