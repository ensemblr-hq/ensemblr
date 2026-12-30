//! The right click menu of a file chip: one an answer cites, and one a
//! prompt carries, in its words or under its bubble. It has an All files
//! row's rows (`ui::review::menus::file_items`), for the worktree the chip's
//! own Session reads rather than the one the right panel shows, and its
//! Attach to Chat goes to the chat the chip is in. A chip that names no file,
//! an issue's or a Session's say, takes no menu here and keeps the one of the
//! text around it.

use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;

use ensemblr_core::attachment::AttachmentKind;
use ensemblr_core::{RepoPath, WorkspaceId, WorktreeId};
use ensemblr_ui::timeline::actions::TabShown;
use ensemblr_ui::timeline::chips::WrapChip;
use gpui::{
    AnyElement, App, Context, Entity, InteractiveElement as _, IntoElement as _,
    ParentElement as _, SharedString, WeakEntity, Window, div,
};
use gpui_component::menu::{ContextMenuExt as _, PopupMenu};

use super::{TimelineView, open_tab, row};
use crate::command::Ctx;
use crate::command::review::ReviewCommand;
use crate::model::chat::previews::label;
use crate::state::chat::composer::ComposerState;
use crate::state::chat::timeline::SessionTimeline;
use crate::state::layout::SavedLayout;
use crate::state::review::Preview;
use crate::ui::chat::attachment::worktree_of;
use crate::ui::review::menus::{self, Pick};

/// What puts the menu on the chips drawn inside a text of `timeline`, shown in
/// `view`.
pub(super) fn wrapper(
    timeline: &Entity<SessionTimeline>,
    view: &WeakEntity<TimelineView>,
) -> WrapChip {
    let (timeline, view) = (timeline.downgrade(), view.clone());
    Arc::new(
        move |key: &str, path: &Path, line: Option<u32>, chip: AnyElement, cx: &mut App| {
            let menu = timeline
                .upgrade()
                .and_then(|timeline| of(&timeline, &view, (path, line), cx));
            match menu {
                Some(menu) => div()
                    .id(SharedString::from(format!("chip-menu-{key}")))
                    .child(chip)
                    .context_menu(menu)
                    .into_any_element(),
                None => chip,
            }
        },
    )
}

/// What builds the menu of the chip for `path`, on `line` when it names one,
/// each time it opens.
///
/// `timeline` is the Session's, shown in `view`, and `cx` reads it. Returns
/// `None` for a chip that names no file.
pub(super) fn of(
    timeline: &Entity<SessionTimeline>,
    view: &WeakEntity<TimelineView>,
    (path, line): (&Path, Option<u32>),
    cx: &App,
) -> Option<impl Fn(PopupMenu, &mut Window, &mut Context<'_, PopupMenu>) -> PopupMenu + use<>> {
    let kind = timeline.read(cx).attachment_kind(path);
    let kind = kind.unwrap_or(AttachmentKind::File);
    if kind.is_reference() {
        return None;
    }
    let folder = kind == AttachmentKind::Folder;
    let (timeline, view, path) = (timeline.downgrade(), view.clone(), path.to_path_buf());
    Some(
        move |menu: PopupMenu, window: &mut Window, cx: &mut Context<'_, PopupMenu>| {
            let Some(timeline) = timeline.upgrade() else {
                return menu;
            };
            build(menu, (&timeline, &view), (&path, line, folder), window, cx)
        },
    )
}

/// `menu` with the rows of the file or `folder` at `path`, its first line
/// named `line`, in a chat of `timeline`, shown in `view`.
///
/// `window` and `cx` fit the menu. Returns the built menu, empty while the
/// Session's Workspace isn't known.
fn build(
    menu: PopupMenu,
    (timeline, view): (&Entity<SessionTimeline>, &WeakEntity<TimelineView>),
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
    let composer = composer_of(view, cx).filter(|_| attaches);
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

/// The composer of the chat `view` is in, read through `cx`; `None` for a
/// sub-agent's chat, which has none.
fn composer_of(view: &WeakEntity<TimelineView>, cx: &App) -> Option<Entity<ComposerState>> {
    let chat = view.upgrade()?.read(cx).chat.clone()?.upgrade()?;
    chat.read(cx).composer_state(cx)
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
