//! The right click menu of a file chip: one an answer cites, and one a
//! prompt carries, in its words or under its bubble. It has an All files
//! row's rows (`ui::review::menus::file_items`), for the worktree the chip's
//! own Session reads rather than the one the right panel shows, and its
//! Attach to Chat goes to the chat the chip is in. A chip that names no file,
//! an issue's or a Session's say, takes no menu here and keeps the one of the
//! text around it.

use std::cell::Cell;
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;

use ensemblr_core::attachment::AttachmentKind;
use ensemblr_core::{RepoPath, WorkspaceId, WorktreeId};
use ensemblr_ui::timeline::actions::TabShown;
use ensemblr_ui::timeline::chips::WrapChip;
use gpui::{
    AnyElement, App, Bounds, Context, Div, Entity, InteractiveElement as _, IntoElement as _,
    MouseButton, ParentElement as _, Pixels, SharedString, Size, Stateful, Styled as _, WeakEntity,
    Window, canvas, div,
};
use gpui_component::menu::PopupMenu;

use super::{TimelineView, open_tab, row};
use crate::command::Ctx;
use crate::command::review::ReviewCommand;
use crate::model::chat::previews::label;
use crate::state::chat::composer::ComposerState;
use crate::state::chat::timeline::SessionTimeline;
use crate::state::layout::SavedLayout;
use crate::state::review::Preview;
use crate::ui::chat::attachment::worktree_of;
use crate::ui::chat::view::ChatTabsView;
use crate::ui::review::menus::{self, Pick};
use crate::ui::sidebar::menu::OpenMenu;

/// What puts the menu on the chips drawn inside a text of `timeline`, shown in
/// `view`.
pub(super) fn wrapper(
    timeline: &Entity<SessionTimeline>,
    view: &WeakEntity<TimelineView>,
) -> WrapChip {
    let (timeline, view) = (timeline.downgrade(), view.clone());
    Arc::new(
        move |key: &str, path: &Path, line: Option<u32>, chip: AnyElement, cx: &mut App| {
            let Some(timeline) = timeline.upgrade() else {
                return chip;
            };
            let id = SharedString::from(format!("chip-menu-{key}"));
            let holder = div().id(id).child(chip);
            on(holder, (&timeline, &view), (path, line), cx).into_any_element()
        },
    )
}

/// `chip`, whose right click opens the menu of the file at `path`, on `line`
/// when the chip names one. The menu hangs from the chip, so it never covers
/// the one it acts on.
///
/// `timeline` is the Session's, shown in `view`, and `cx` reads it. Returns
/// `chip` as it was when it names no file or its Workspace isn't known. A
/// press opens nothing once `view` is gone, as its chips are too.
pub(super) fn on(
    chip: Stateful<Div>,
    (timeline, view): (&Entity<SessionTimeline>, &WeakEntity<TimelineView>),
    (path, line): (&Path, Option<u32>),
    cx: &App,
) -> Stateful<Div> {
    let read = timeline.read(cx);
    let kind = read.attachment_kind(path).unwrap_or(AttachmentKind::File);
    if kind.is_reference() || row::workspace(read, cx).is_none() {
        return chip;
    }
    let folder = kind == AttachmentKind::Folder;
    let (view, path) = (view.clone(), path.to_path_buf());
    let drawn: Rc<Cell<Option<Bounds<Pixels>>>> = Rc::default();
    let place = Rc::clone(&drawn);
    let measure = canvas(
        move |bounds, _, _| place.set(Some(bounds)),
        |_, (), _, _| {},
    );
    chip.relative()
        .child(measure.absolute().inset_0().size_full())
        .on_mouse_down(MouseButton::Right, move |event, window, cx| {
            cx.stop_propagation();
            let pressed = Bounds::new(event.position, Size::default());
            let target = drawn.get().unwrap_or(pressed);
            let _gone = view.update(cx, |view, cx| {
                view.open_chip_menu((&path, line, folder), target, window, cx);
            });
        })
}

impl TimelineView {
    /// Opens the menu of the chip for the file or `folder` at `path`, on
    /// `line` when it names one, hung from `target`, the chip's bounds in
    /// `window`. `cx` is the view's.
    fn open_chip_menu(
        &mut self,
        (path, line, folder): (&Path, Option<u32>, bool),
        target: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let (timeline, chat) = (self.timeline.clone(), self.chat.clone());
        let menu = OpenMenu::open(
            target.bottom_left(),
            window,
            cx,
            |menu, window, cx| {
                let shown = (&timeline, chat.as_ref());
                build(menu, shown, (path, line, folder), window, cx)
            },
            |view, cx| {
                view.chip_menu = None;
                cx.notify();
            },
        );
        self.chip_menu = Some(menu.hung_from(target));
        cx.notify();
    }

    /// Closes the open chip menu, if any, before something in `cx` takes its
    /// chip away.
    pub(crate) fn close_chip_menu(&self, cx: &mut App) {
        if let Some(menu) = &self.chip_menu {
            menu.dismiss(cx);
        }
    }

    /// The open chip menu over the transcript, which the wheel doesn't scroll
    /// away under it, as it doesn't under the text's own menu. `None` with no
    /// menu open.
    pub(super) fn chip_menu_layer(&self) -> Option<Div> {
        let menu = self.chip_menu.as_ref()?.render();
        let layer = div().absolute().inset_0();
        Some(
            layer
                .on_scroll(|_, _, cx| cx.stop_propagation())
                .child(menu),
        )
    }
}

/// `menu` with the rows of the file or `folder` at `path`, its first line
/// named `line`, in `chat`, which shows `timeline`.
///
/// `window` and `cx` fit the menu. Returns the built menu, empty while the
/// Session's Workspace isn't known.
fn build(
    menu: PopupMenu,
    (timeline, chat): (&Entity<SessionTimeline>, Option<&WeakEntity<ChatTabsView>>),
    (path, line, folder): (&Path, Option<u32>, bool),
    window: &mut Window,
    cx: &mut App,
) -> PopupMenu {
    let read = timeline.read(cx);
    let (Some(app), Some(workspace)) = (row::app(cx), row::workspace(read, cx)) else {
        return menu;
    };
    let root = row::root(read, cx).unwrap_or_default();
    let child = worktree_of(app.read(cx), read.session()).zip(row::child_root(read, cx));
    let child = child.as_ref().map(|(id, folder)| (*id, folder.as_path()));
    let file = file_of(workspace, path, &root, child);
    let (attaches, open_in) = reach(&file);
    let composer = chat
        .filter(|_| attaches)
        .and_then(WeakEntity::upgrade)
        .and_then(|chat| chat.read(cx).composer_state(cx));
    let ctx = Ctx::of(app.read(cx), &SavedLayout::default(), true, cx);
    let shows = (folder, composer.is_some());
    let pick = pick(file.clone(), line, composer);
    let open_in = open_in.map(|path| (workspace, path));
    menus::file_items(menu, &ctx, &pick, shows, open_in, window, cx)
}

/// Whether a chat can take `file`, and its path for Open in ▸, if it has one.
///
/// A file in a Child worktree has neither, as in All files: a chat and an app
/// both read the root's. One outside the Workspace has no Open in.
fn reach(file: &Preview) -> (bool, Option<&RepoPath>) {
    let own = file.worktree().is_none();
    (own, file.path().filter(|_| own))
}

/// The file a chip names as `path`, as its menu opens it.
///
/// `workspace` is the Session's, `root` its worktree's folder and `child` the
/// live Child worktree the Session runs in, which a relative path is in. No
/// chip names a home path, so a `~` here is a folder of that name. Returns its
/// file in the child, in the root, or outside both.
fn file_of(
    workspace: WorkspaceId,
    path: &Path,
    root: &Path,
    child: Option<(WorktreeId, &Path)>,
) -> Preview {
    let own = child.map_or(root, |(_, folder)| folder);
    let shown = TabShown::File { line: None };
    open_tab::tool_tab_preview(workspace, &own.join(path), shown, root, child, None).0
}

/// What each row does with `file`: it opens on `line`, and is attached to
/// `composer`, when there is one. A composer and Copy Path take its path
/// relative to its worktree, or whole outside it.
fn pick(file: Preview, line: Option<u32>, composer: Option<Entity<ComposerState>>) -> Pick {
    let (_, path) = label(&file);
    Rc::new(move |command, window, cx| match command {
        ReviewCommand::OpenFile | ReviewCommand::KeepPreviewTabOpen => {
            let keep = command == ReviewCommand::KeepPreviewTabOpen;
            open_tab::show(file.clone(), line, keep, window.window_handle(), cx);
        }
        ReviewCommand::AttachToChat => {
            if let Some(composer) = &composer {
                composer.update(cx, |composer, cx| composer.attach_held((&path).into(), cx));
            }
        }
        ReviewCommand::CopyPath => {
            crate::state::toast::copy(window.window_handle(), path.clone(), cx);
        }
        _ => tracing::debug!(?command, "not a file chip's command"),
    })
}

#[cfg(test)]
mod tests;
