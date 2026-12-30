//! The panels' own menus (plan §3.4): a Changes row's, an All files row's
//! and a thread's, laid out from the command table's `MenuPlace::Review`
//! places, so they name each command as every other menu does. Each item
//! acts on its own row or thread, as a Workspace menu's items do; one that
//! can't run now is disabled. A row's menu has 0.2's: its icons, Keep Open,
//! which opens the row in a tab of its own, and Open in ▸ above Copy Path,
//! every Open in target opening the row's file or folder. The code
//! surface's row menu adds Copy Line and Copy Hunk, read while the menu is
//! built (`docs/gpui.md` §Text selection).

use std::rc::Rc;

use ensemblr_core::{RepoPath, WorkspaceId};
use ensemblr_ui::menu::{Menu, Row};
use gpui::{App, Context, Entity, Pixels, Point, SharedString, Window};
use gpui_component::menu::PopupMenu;
use gpui_component::{Icon, IconName};

use super::commands::{keep_open, on_file, on_thread};
use crate::command::menus::{Entry, entries};
use crate::command::review::{ReviewCommand, ReviewPlace};
use crate::command::{CommandId, Ctx, MenuPlace, action, availability};
use crate::model::review::checks::forge_of;
use crate::state::layout::SavedLayout;
use crate::state::review::{ReviewState, ThreadRef};
use crate::strings::commands::label;
use crate::ui::sidebar::menu::OpenMenu;

/// What an item does when picked.
pub(crate) type Pick = Rc<dyn Fn(ReviewCommand, &mut Window, &mut App)>;

/// A toggle's item reads what picking it does next: Mark Viewed or Mark
/// Not Viewed, Resolve or Reopen. Keep Preview Tab Open, in a row's menu,
/// reads Keep Open.
pub(crate) fn item_label(command: ReviewCommand, on: bool) -> &'static str {
    match (command, on) {
        (ReviewCommand::ToggleViewed, true) => crate::strings::review::MARK_NOT_VIEWED.get(),
        (ReviewCommand::ResolveComment, true) => crate::strings::review::surface::REOPEN.get(),
        (ReviewCommand::KeepPreviewTabOpen, _) => crate::strings::review::KEEP_OPEN.get(),
        _ => label(CommandId::Review(command)),
    }
}

/// `menu` with `place`'s items, each running `pick` and showing its icon
/// and its command's chord; disabled where `ctx` says so. With `open_in`,
/// Open in ▸ for that Workspace's path sits just above Copy Path, as 0.2's
/// does.
#[expect(
    clippy::too_many_arguments,
    reason = "the menu, its place, the path Open in opens and the window it fits in"
)]
fn items(
    menu: PopupMenu,
    place: ReviewPlace,
    ctx: &Ctx,
    pick: &Pick,
    skip: impl Fn(ReviewCommand) -> bool,
    on: bool,
    open_in: Option<(WorkspaceId, &RepoPath)>,
    window: &mut Window,
    cx: &mut App,
) -> PopupMenu {
    let mut rows = Menu::new();
    for entry in shown(place, &skip) {
        match entry {
            Entry::Command(CommandId::Review(command)) => {
                if command == ReviewCommand::CopyPath
                    && let Some((workspace, path)) = open_in
                {
                    rows = crate::ui::open_in::path_submenu(rows, workspace, path, window, cx);
                }
                rows = rows.row(row(command, place, ctx, pick, on));
            }
            Entry::Separator => rows = rows.separator(),
            // The bar's own entries never sit in a panel's menu.
            _ => {}
        }
    }
    rows.build(menu, window, cx)
}

/// `command`'s item in `place`'s menu. Keep preview tab open shows no chord:
/// its chord keeps the preview in front, not this row.
fn row(command: ReviewCommand, place: ReviewPlace, ctx: &Ctx, pick: &Pick, on: bool) -> Row {
    let pick = Rc::clone(pick);
    let id = CommandId::Review(command);
    let label = if command == ReviewCommand::OpenOnGithub {
        crate::strings::review::open_on(ctx.review.forge).into()
    } else {
        SharedString::from(item_label(command, on))
    };
    let row = Row::new(label)
        .icon_opt(icon(command, place))
        .disabled(!availability(id, ctx).is_live())
        .on_click(move |_, window, cx| pick(command, window, cx));
    let row = if command == ReviewCommand::KeepPreviewTabOpen {
        row
    } else {
        row.shortcut(action(id))
    };
    if destroys(command) {
        crate::ui::destructive::menu_row(row)
    } else {
        row
    }
}

/// The icon `command`'s item shows in `place`'s menu, as 0.2's row menus
/// have them: the row's own view an eye, so a Changes row's Open File is
/// a file.
fn icon(command: ReviewCommand, place: ReviewPlace) -> Option<Icon> {
    let path = |path: &'static str| Some(Icon::default().path(path));
    match command {
        ReviewCommand::OpenFile if place == ReviewPlace::ChangeRow => {
            Some(IconName::FileText.into())
        }
        ReviewCommand::OpenDiff | ReviewCommand::OpenFile => Some(IconName::Eye.into()),
        ReviewCommand::KeepPreviewTabOpen => path("icons/pin.svg"),
        ReviewCommand::AttachToChat | ReviewCommand::AttachDiffToChat => {
            path("icons/paperclip.svg")
        }
        ReviewCommand::CopyPath => Some(IconName::Copy.into()),
        _ => None,
    }
}

/// Whether `command` attaches the row's file or diff to the chat, which
/// reads the root's folder and so has no meaning on a child's row.
const fn is_attach(command: ReviewCommand) -> bool {
    matches!(
        command,
        ReviewCommand::AttachToChat | ReviewCommand::AttachDiffToChat
    )
}

/// Whether `command` destroys work: its item wears the danger ink.
const fn destroys(command: ReviewCommand) -> bool {
    matches!(
        command,
        ReviewCommand::DeleteComment | ReviewCommand::DiscardFile
    )
}

/// `place`'s entries less the skipped commands. gpui-component drops a
/// leading or doubled separator but not a trailing one, so a separator
/// with no command after it is left out here.
fn shown(place: ReviewPlace, skip: &impl Fn(ReviewCommand) -> bool) -> Vec<Entry> {
    let kept: Vec<Entry> = entries(MenuPlace::Review(place))
        .into_iter()
        .filter(|entry| match entry {
            Entry::Command(CommandId::Review(command)) => !skip(*command),
            Entry::Separator => true,
            _ => false,
        })
        .collect();
    let end = kept
        .iter()
        .rposition(|entry| !matches!(entry, Entry::Separator))
        .map_or(0, |last| last + 1);
    kept.into_iter().take(end).collect()
}

/// The context the panel's menus are disabled by.
pub(crate) fn ctx(review: &Entity<ReviewState>, cx: &App) -> Ctx {
    let state = review.read(cx);
    let fallback = SavedLayout::default();
    let saved = state
        .layout()
        .map_or(&fallback, |layout| layout.read(cx).saved());
    Ctx::of(state.app().read(cx), saved, true, cx)
}

/// What a row's item does: Keep Open opens the row with `open` and keeps
/// its tab; every other command acts on the row's path.
fn row_pick(review: &Entity<ReviewState>, path: &RepoPath, open: ReviewCommand) -> Pick {
    let (review, path) = (review.clone(), path.clone());
    Rc::new(move |command, window, cx| match command {
        ReviewCommand::KeepPreviewTabOpen => keep_open(open, &review, path.clone(), window, cx),
        command => on_file(command, &review, path.clone(), window, cx),
    })
}

/// A Changes row's menu, for `path`: its View is its diff.
pub(crate) fn change_row(
    menu: PopupMenu,
    review: &Entity<ReviewState>,
    path: &RepoPath,
    window: &mut Window,
    cx: &mut Context<'_, PopupMenu>,
) -> PopupMenu {
    let ctx = ctx(review, cx);
    let viewed = viewed(review, path, cx);
    let workspace = review.read(cx).shown().workspace;
    let pick = row_pick(review, path, ReviewCommand::OpenDiff);
    let read_only = review.read(cx).read_only();
    items(
        menu,
        ReviewPlace::ChangeRow,
        &ctx,
        &pick,
        |command| read_only && is_attach(command),
        viewed,
        workspace
            .filter(|_| !read_only)
            .map(|workspace| (workspace, path)),
        window,
        cx,
    )
}

/// Whether a file's menu leaves `command` out: a `folder` has no Open and no
/// Keep Open, and a file no chat can take (`attaches` is off) no Attach to
/// Chat.
const fn leaves_out(command: ReviewCommand, folder: bool, attaches: bool) -> bool {
    match command {
        ReviewCommand::OpenFile | ReviewCommand::KeepPreviewTabOpen => folder,
        command => is_attach(command) && !attaches,
    }
}

/// The commands [`file_items`] lays out, in order, for the tests of what
/// shows it: a `folder` or a file, which a chat can take when it `attaches`.
#[cfg(test)]
pub(crate) fn file_commands(folder: bool, attaches: bool) -> Vec<ReviewCommand> {
    shown(ReviewPlace::FileRow, &|command| {
        leaves_out(command, folder, attaches)
    })
    .into_iter()
    .filter_map(|entry| match entry {
        Entry::Command(CommandId::Review(command)) => Some(command),
        _ => None,
    })
    .collect()
}

/// `menu` with an All files row's items, for a file wherever it shows: that
/// row, or a chip in a chat.
///
/// Each runs `pick`, disabled where `ctx` says so. `folder` says the path is
/// one, and `attaches` that a chat can take it ([`leaves_out`]). `open_in` is
/// the Workspace and path Open in ▸ opens; without it there is none. `window`
/// and `cx` fit the menu. Returns the built menu.
pub(crate) fn file_items(
    menu: PopupMenu,
    ctx: &Ctx,
    pick: &Pick,
    (folder, attaches): (bool, bool),
    open_in: Option<(WorkspaceId, &RepoPath)>,
    window: &mut Window,
    cx: &mut App,
) -> PopupMenu {
    items(
        menu,
        ReviewPlace::FileRow,
        ctx,
        pick,
        |command| leaves_out(command, folder, attaches),
        false,
        open_in,
        window,
        cx,
    )
}

/// `menu` with an All files row's rows, for `path`, a `folder` or a file, in
/// the worktree `review` shows. `window` and `cx` fit the menu. Returns the
/// built menu.
pub(crate) fn file_row(
    menu: PopupMenu,
    review: &Entity<ReviewState>,
    path: &RepoPath,
    folder: bool,
    window: &mut Window,
    cx: &mut Context<'_, PopupMenu>,
) -> PopupMenu {
    let ctx = ctx(review, cx);
    let pick = row_pick(review, path, ReviewCommand::OpenFile);
    let own = !review.read(cx).read_only();
    let open_in = review
        .read(cx)
        .shown()
        .workspace
        .filter(|_| own)
        .map(|workspace| (workspace, path));
    file_items(menu, &ctx, &pick, (folder, own), open_in, window, cx)
}

/// Makes `thread` the one the thread commands act on and opens its menu at
/// `at` in `window`, for the view `cx` belongs to, which `closed` is run on
/// once the menu is dismissed.
pub(crate) fn open_thread<V: 'static>(
    review: &Entity<ReviewState>,
    thread_ref: ThreadRef,
    at: Point<Pixels>,
    window: &mut Window,
    cx: &mut Context<'_, V>,
    closed: fn(&mut V, &mut Context<'_, V>),
) -> OpenMenu {
    let review = review.clone();
    review.update(cx, |review, _| review.set_thread(thread_ref.clone()));
    OpenMenu::open(
        at,
        window,
        cx,
        move |menu, window, cx| thread(menu, &review, thread_ref, window, cx),
        closed,
    )
}

/// A thread's menu: GitHub's has Open on GitHub and Add to chat only;
/// Ensemblr's has no Open on GitHub.
pub(crate) fn thread(
    menu: PopupMenu,
    review: &Entity<ReviewState>,
    thread: ThreadRef,
    window: &mut Window,
    cx: &mut Context<'_, PopupMenu>,
) -> PopupMenu {
    let mut ctx = ctx(review, cx);
    ctx.review.forge = forge_of(review.read(cx).shown().checks.as_deref());
    let github = matches!(thread, ThreadRef::Github(_));
    let resolved = match &thread {
        ThreadRef::Local(id) => review
            .read(cx)
            .shown()
            .review
            .comments
            .iter()
            .any(|view| view.comment.id == *id && view.comment.resolved.is_some()),
        ThreadRef::Github(_) => false,
    };
    let review = review.clone();
    let pick: Pick =
        Rc::new(move |command, window, cx| on_thread(command, &review, &thread, window, cx));
    let skip = move |command| {
        if github {
            !matches!(
                command,
                ReviewCommand::OpenOnGithub | ReviewCommand::AddCommentToChat
            )
        } else {
            command == ReviewCommand::OpenOnGithub
        }
    };
    items(
        menu,
        ReviewPlace::Thread,
        &ctx,
        &pick,
        skip,
        resolved,
        None,
        window,
        cx,
    )
}

/// Whether `path` is marked viewed.
fn viewed(review: &Entity<ReviewState>, path: &RepoPath, cx: &App) -> bool {
    review
        .read(cx)
        .shown()
        .changes
        .as_ref()
        .is_some_and(|list| list.viewed.contains(path))
}

#[cfg(test)]
mod tests {
    use super::{Entry, ReviewPlace, destroys, item_label, shown};
    use crate::command::CommandId;
    use crate::command::review::ReviewCommand;

    /// `place`'s commands as laid out, `None` for a separator.
    fn laid(place: ReviewPlace) -> Vec<Option<ReviewCommand>> {
        shown(place, &|_| false)
            .into_iter()
            .map(|entry| match entry {
                Entry::Command(CommandId::Review(command)) => Some(command),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_rows_menu_views_keeps_and_attaches_then_opens_elsewhere_as_0_2s_does() {
        use ReviewCommand::{
            AttachDiffToChat, AttachToChat, CopyPath, DiscardFile, KeepPreviewTabOpen, OpenDiff,
            OpenFile, ToggleViewed,
        };
        assert_eq!(
            laid(ReviewPlace::ChangeRow),
            [
                Some(OpenDiff),
                Some(KeepPreviewTabOpen),
                None,
                Some(AttachDiffToChat),
                Some(AttachToChat),
                None,
                Some(OpenFile),
                Some(CopyPath),
                None,
                Some(ToggleViewed),
                None,
                Some(DiscardFile),
            ]
        );
        assert_eq!(
            laid(ReviewPlace::FileRow),
            [
                Some(OpenFile),
                Some(KeepPreviewTabOpen),
                None,
                Some(AttachToChat),
                None,
                Some(CopyPath),
            ]
        );
        assert_eq!(item_label(KeepPreviewTabOpen, false), "Keep Open");
    }

    #[test]
    fn a_toggles_item_reads_what_picking_it_does_next() {
        assert_eq!(
            item_label(ReviewCommand::ToggleViewed, false),
            "Mark Viewed"
        );
        assert_eq!(
            item_label(ReviewCommand::ToggleViewed, true),
            "Mark Not Viewed"
        );
        assert_eq!(item_label(ReviewCommand::ResolveComment, false), "Resolve");
        assert_eq!(item_label(ReviewCommand::ResolveComment, true), "Reopen");
    }

    #[test]
    fn a_github_threads_menu_ends_on_an_item_not_a_separator() {
        // As `thread` skips for a GitHub thread.
        let github = |command| {
            !matches!(
                command,
                ReviewCommand::OpenOnGithub | ReviewCommand::AddCommentToChat
            )
        };
        let entries = shown(ReviewPlace::Thread, &github);
        assert!(matches!(entries.last(), Some(Entry::Command(_))));
        assert!(!matches!(entries.first(), Some(Entry::Separator)));
    }

    #[test]
    fn deleting_a_comment_and_discarding_a_file_wear_the_danger_ink() {
        assert!(destroys(ReviewCommand::DeleteComment));
        assert!(destroys(ReviewCommand::DiscardFile));
        assert!(!destroys(ReviewCommand::ResolveComment));
    }
}
