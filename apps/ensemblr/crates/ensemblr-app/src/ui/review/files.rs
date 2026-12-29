//! All files (plan §1.2, §3.3): the worktree's tree in a virtualized list
//! of 28 px rows, listed a page at a time as folders open; ignored
//! entries dimmed; a large folder (`node_modules`) doesn't open by itself;
//! a folder's unlisted rest is one "N more" row that lists the next page.
//! A click opens a file in the preview tab, a double click keeps it open,
//! a click opens a folder; a right click its menu (`menus`). The file of
//! the preview tab in front stands out. A click on a file gives its row
//! the keyboard, and ↑ ↓ step it through the rows, opening each file they
//! land on (`list_keys`). ← and → open, close and climb the folders (`branch`),
//! Shift+F10 opens the menu of the row the keyboard is on, and a page's "N
//! more" row is a stop the keyboard reaches by Tab or the arrows and lists
//! the next page on Enter or Space, the keyboard going on to the first entry
//! the page brought.

mod branch;

use std::ops::Range;

use ensemblr_ui::type_ramp::TypeRamp as _;

use ensemblr_client::{DirEntry, DirEntryKind};
use ensemblr_core::RepoPath;
use ensemblr_lang::Msg;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::scrollbars;
use ensemblr_ui::tooltip::Tipped as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, ClickEvent, Context, ElementId, Entity, FocusHandle, InteractiveElement as _,
    IntoElement, KeyDownEvent, MouseButton, MouseDownEvent, ParentElement as _, Pixels, Point,
    Render, SharedString, StatefulInteractiveElement as _, Styled as _, Subscription,
    UniformListScrollHandle, Window, div, px, uniform_list,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::{ActiveTheme as _, Icon, IconName, h_flex, v_flex};

use ensemblr_ui::focus::Reach as _;

use super::list_keys::{Landed, ListKeys, Stop};
use super::{commands, menus, parts, worktree_picker};
use crate::command::CommandId;
use crate::command::review::ReviewCommand;
use crate::model::review::PanelTab;
use crate::model::review::files::FileRow;
use crate::state::review::ReviewState;
use crate::strings::review::panel as words;
use crate::ui::sidebar::menu::OpenMenu;
use crate::ui::sidebar::nav::{chord_of, tip_with_keys};

/// How far a level indents.
const INDENT: f32 = 14.;

/// How strongly an ignored entry's icon shows: dimmed with its name.
const IGNORED: f32 = 0.5;

/// A "N more" row the keyboard listed, waiting for its page.
struct Paging {
    /// The folder, `None` for the root.
    dir: Option<RepoPath>,
    /// Where the row was among the rows: the first new entry takes its place.
    at: usize,
    /// How many of the folder's entries were listed before.
    listed: u32,
}

/// The All files tab.
pub(crate) struct FilesTab {
    review: Entity<ReviewState>,
    rows: Vec<FileRow>,
    laid: Option<u64>,
    scroll: UniformListScrollHandle,
    /// Where the keyboard is in the list, for ↑ and ↓.
    keys: ListKeys,
    /// The page the keyboard asked for, until the keyboard has landed on it.
    paging: Option<Paging>,
    menu: Option<OpenMenu>,
    _subscriptions: Vec<Subscription>,
}

impl FilesTab {
    /// The tab for `review`.
    pub(crate) fn new(review: Entity<ReviewState>, cx: &mut Context<'_, Self>) -> Self {
        let keys = ListKeys::new(cx);
        parts::tab(review, Self::relayout, cx, |review, subscriptions| Self {
            review,
            rows: Vec::new(),
            laid: None,
            scroll: UniformListScrollHandle::new(),
            keys,
            paging: None,
            menu: None,
            _subscriptions: subscriptions,
        })
    }

    /// Lays the rows out again when the tree moved, forgetting the handles
    /// of entries no longer listed.
    fn relayout(&mut self, cx: &App) {
        let state = self.review.read(cx);
        let revision = state.shown().revision;
        if self.laid == Some(revision) {
            return;
        }
        self.rows = state.view().tree.rows();
        self.laid = Some(revision);
        self.keys.keep(&self.rows, Self::stop);
    }

    /// `row`'s stop, when the keyboard stops on it: every entry and every
    /// page's "N more" row, never a listing on its way or an empty folder's
    /// note.
    fn stop(row: &FileRow) -> Option<Stop<'_>> {
        match row {
            FileRow::Entry { entry, .. } => Some(Stop::Path {
                path: &entry.path,
                file: entry.kind != DirEntryKind::Directory,
            }),
            FileRow::More { dir, .. } => Some(Stop::More(dir.as_ref())),
            FileRow::Loading { .. } | FileRow::Empty { .. } => None,
        }
    }

    /// The keys the list answers while the keyboard is in it: Shift+F10
    /// opens the menu of the row it is on, ← and → work the tree (`branch`),
    /// and ↑ and ↓ step to the stop before or after, a file it lands on
    /// opening in the preview tab.
    fn arrow(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<'_, Self>) {
        let menu = self
            .keys
            .menu_at(event, &self.rows, Self::stop, &self.scroll, window, cx);
        if let Some((stop, at)) = menu {
            if let Stop::Path { path, file } = stop {
                let path = path.clone();
                self.open_menu(path, !file, at, window, cx);
            }
            return;
        }
        if self.branch(event, window, cx) {
            return;
        }
        let landed = self
            .keys
            .arrow(event, &self.rows, Self::stop, &self.scroll, window, cx);
        if let Some(landed) = landed {
            if let Landed::File(path) = landed {
                commands::on_file(ReviewCommand::OpenFile, &self.review, path, window, cx);
            }
            cx.notify();
        }
    }

    /// A click on an entry's row, a double click when `keep`: a file's row
    /// takes the keyboard, so ↑ and ↓ go on from it, and a folder's only
    /// while the keyboard is in the list already: the folder opens beside
    /// whatever is in front, so a click while the composer has the keyboard
    /// leaves it there. Then the entry opens (`activate`).
    fn click(
        &mut self,
        entry: &DirEntry,
        keep: bool,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if entry.kind != DirEntryKind::Directory || self.keys.within(window, cx) {
            self.keys.focus(&entry.path, window, cx);
        }
        self.activate(entry, keep, cx, window);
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

    /// Lists `dir`'s next page. When the keyboard is on the row that asked,
    /// the keyboard goes to the page's first entry once it lands
    /// (`land_after_page`), the row being replaced.
    fn more(&mut self, dir: Option<RepoPath>, window: &Window, cx: &mut Context<'_, Self>) {
        let listed = self.review.read(cx).view().tree.listed(dir.as_ref());
        self.paging = if self.keys.on_more(dir.as_ref(), window, cx) {
            self.rows
                .iter()
                .position(|row| matches!(row, FileRow::More { dir: shown, .. } if *shown == dir))
                .map(|at| Paging {
                    dir: dir.clone(),
                    at,
                    listed,
                })
        } else {
            None
        };
        self.review.update(cx, |review, cx| {
            if let Some(workspace) = review.shown().workspace {
                review.list_directory(workspace, dir, listed, cx);
            }
        });
    }

    /// Once the page the keyboard asked for has landed, puts the keyboard on
    /// the first entry it brought, which takes the place of the row that
    /// asked, and scrolls it into view.
    fn land_after_page(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let Some(Paging { dir, at, listed }) = &self.paging else {
            return;
        };
        let at = *at;
        if self.review.read(cx).view().tree.listed(dir.as_ref()) <= *listed {
            return;
        }
        self.paging = None;
        self.go_to(at, window, cx);
    }

    /// Opens the menu of the row at `path`, a folder's or a file's, at `at`.
    fn open_menu(
        &mut self,
        path: RepoPath,
        folder: bool,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let review = self.review.clone();
        self.menu = Some(OpenMenu::open(
            at,
            window,
            cx,
            move |menu, window, cx| menus::file_row(menu, &review, &path, folder, window, cx),
            |this: &mut Self, cx| {
                this.menu = None;
                cx.notify();
            },
        ));
        cx.notify();
    }

    /// The rows in `range`, each entry on its handle in `keys`.
    fn rows_in(
        &mut self,
        range: Range<usize>,
        window: &Window,
        cx: &mut Context<'_, Self>,
    ) -> Vec<AnyElement> {
        let front = self.review.read(cx).front_path().cloned();
        range
            .filter_map(|index| self.rows.get(index).cloned())
            .map(|row| match row {
                FileRow::Entry { entry, depth, open } => {
                    let selected = front.as_ref() == Some(&entry.path);
                    let focus = self.keys.row(&entry.path, window, cx);
                    Self::entry(&entry, (depth, open, selected), &focus, cx)
                }
                FileRow::More { dir, count, depth } => {
                    let name = dir.as_ref().map_or("", RepoPath::as_str);
                    let id = ElementId::from(SharedString::from(format!("files-more-{name}")));
                    let focus = self.keys.more_row(dir.as_ref(), window, cx);
                    h_flex()
                        .id(id)
                        .probe(format!("files-more-{name}"))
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
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.more(dir.clone(), window, cx);
                        }))
                        .reachable_by(&focus)
                        .into_any_element()
                }
                FileRow::Loading { depth } => Self::note(depth, words::LISTING, cx),
                FileRow::Empty { depth } => Self::note(depth, words::EMPTY_FOLDER, cx),
            })
            .collect()
    }

    /// A muted row that only says `text`, `depth` deep: a folder's listing
    /// on its way, or that it holds nothing.
    fn note(depth: u16, text: Msg, cx: &App) -> AnyElement {
        div()
            .h(px(parts::ROW))
            .pl(px(38. + f32::from(depth) * INDENT))
            .flex()
            .items_center()
            .text_small()
            .text_color(cx.theme().muted_foreground)
            .child(text)
            .into_any_element()
    }

    /// An entry's row, `depth` deep, a folder `open` or not, `selected`
    /// while its file is the preview tab in front, reached by the keyboard
    /// through `focus`, which a click hands it as `click` says. Hover never
    /// hides the selection. A large folder's hint takes the room the name
    /// leaves and cuts itself short, whole in its tip, so the name is never
    /// what goes.
    fn entry(
        entry: &DirEntry,
        (depth, open, selected): (u16, bool, bool),
        focus: &FocusHandle,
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
        let (clicked, pressed) = (entry.clone(), entry.path.clone());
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
                row.tip(words::LARGE).child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_right()
                        .text_small()
                        .text_color(muted)
                        .child(words::LARGE),
                )
            })
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                this.click(&clicked, event.click_count() == 2, window, cx);
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    this.open_menu(pressed.clone(), folder, event.position, window, cx);
                }),
            )
            .reachable_by(focus)
            .into_any_element()
    }
}

impl Render for FilesTab {
    /// The tab: its rows, laid out again only when the tree moved, keeping
    /// the bar's strip clear so a long name or "large" never runs under
    /// it, and taking ↑ and ↓ while the keyboard is in the list. While the
    /// tools float, the rows start below them and scroll under them.
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        self.relayout(cx);
        self.keys.watch(window, cx);
        self.land_after_page(window, cx);
        let requested = self.review.read(cx).wants_list_focus(PanelTab::AllFiles);
        if requested || self.keys.waiting_for_rows(window) {
            let preferred = self.review.read(cx).front_path().cloned();
            self.keys.enter(
                &self.rows,
                preferred.as_ref(),
                Self::stop,
                &self.scroll,
                window,
                cx,
            );
            if requested {
                self.review
                    .update(cx, |review, _| review.clear_list_focus());
            }
        }
        let empty = self.rows.is_empty();
        let room = parts::tools_room(self.review.read(cx));
        v_flex()
            .size_full()
            .track_focus(self.keys.list())
            .on_key_down(cx.listener(Self::arrow))
            .when(empty, |tab| {
                tab.when_some(
                    parts::padded_tools_room(self.review.read(cx)),
                    gpui::Styled::pt,
                )
                .child(parts::quiet(words::EMPTY_WORKTREE, cx).pt_3())
            })
            .when(!empty, |tab| {
                tab.child(
                    div()
                        .relative()
                        .flex_1()
                        .min_h_0()
                        .child(
                            uniform_list(
                                "files-rows",
                                self.rows.len(),
                                cx.processor(|this: &mut Self, range: Range<usize>, window, cx| {
                                    this.rows_in(range, window, cx)
                                }),
                            )
                            .track_scroll(&self.scroll)
                            .size_full()
                            .p_1()
                            .when_some(room, gpui::Styled::pt)
                            .pr(px(scrollbars::GUTTER)),
                        )
                        .children(parts::island_shade(
                            self.scroll.0.borrow().base_handle.offset().y,
                            room,
                            cx,
                        ))
                        .child(parts::pane_bar(&self.scroll, room)),
                )
            })
            .children(self.menu.as_ref().map(OpenMenu::render))
    }
}

/// The tools while All files shows, `floating` or in the tab strip: the
/// worktree picker while the Workspace has a live Child worktree, then Go to
/// file, the magnifier that opens Go to File as its command (⌘P) does.
pub(crate) fn tools(tab: &Entity<FilesTab>, floating: bool, cx: &App) -> AnyElement {
    let review = tab.read(cx).review.clone();
    let command = ReviewCommand::SearchFiles;
    let picker = review.read(cx).shown().workspace.and_then(|workspace| {
        worktree_picker::picker("files-worktree", &review, workspace, floating, cx)
    });
    let search = Button::new("files-go-to-file")
        .probe("files-go-to-file")
        .ghost()
        .dense()
        .icon(IconName::Search)
        .on_click(move |_, window, cx| commands::run(command, &review, window, cx));
    if !floating {
        return h_flex()
            .min_w_0()
            .gap_1()
            .children(picker)
            .child(search.tip(tip_with_keys(words::GO_TO_FILE, CommandId::Review(command))))
            .into_any_element();
    }
    let muted = cx.theme().muted_foreground;
    let field = search
        .flex_1()
        .min_w_0()
        .accessibility_label(words::GO_TO_FILE)
        .child(
            h_flex()
                .flex_grow(1.)
                .min_w_0()
                .gap_2()
                .text_color(muted)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_left()
                        .child(words::GO_TO_FILE),
                )
                .children(
                    chord_of(CommandId::Review(command))
                        .map(|keys| ensemblr_ui::parts::keycap(keys, cx)),
                ),
        );
    let divider = picker.is_some().then(|| parts::island_divider(cx));
    h_flex()
        .w_full()
        .min_w_0()
        .gap_1()
        .children(picker)
        .children(divider)
        .child(field)
        .into_any_element()
}
