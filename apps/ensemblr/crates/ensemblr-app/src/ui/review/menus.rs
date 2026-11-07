//! The panels' own menus (plan §3.4): a Changes row's, an All files row's
//! and a thread's, laid out from the command table's `MenuPlace::Review`
//! places, so they name each command as every other menu does. Each item
//! acts on its own row or thread, as a Workspace menu's items do; one that
//! can't run now is disabled. The code surface's row menu adds Copy Line
//! and Copy Hunk, read while the menu is built (`docs/gpui.md` §Text
//! selection).

use std::rc::Rc;

use ensemblr_core::RepoPath;
use ensemblr_ui::menu::{Menu, Row};
use gpui::{App, Context, Entity, Window};
use gpui_component::menu::PopupMenu;

use super::commands::{on_file, on_thread};
use crate::command::menus::{Entry, entries};
use crate::command::review::{ReviewCommand, ReviewPlace};
use crate::command::{CommandId, Ctx, MenuPlace, action, availability};
use crate::state::layout::SavedLayout;
use crate::state::review::{ReviewState, ThreadRef};
use crate::strings::commands::label;

/// What an item does when picked.
type Pick = Rc<dyn Fn(ReviewCommand, &mut Window, &mut App)>;

/// A toggle's item reads what picking it does next: Mark Viewed or Mark
/// Not Viewed, Resolve or Reopen.
pub(crate) fn item_label(command: ReviewCommand, on: bool) -> &'static str {
    match (command, on) {
        (ReviewCommand::ToggleViewed, true) => crate::strings::review::MARK_NOT_VIEWED,
        (ReviewCommand::ResolveComment, true) => crate::strings::review::surface::REOPEN,
        _ => label(CommandId::Review(command)),
    }
}

/// `menu` with `place`'s items, each running `pick` and showing its
/// command's chord; disabled where `ctx` says so.
#[expect(
    clippy::too_many_arguments,
    reason = "the menu, its place and the window it fits in"
)]
fn items(
    menu: PopupMenu,
    place: ReviewPlace,
    ctx: &Ctx,
    pick: &Pick,
    skip: impl Fn(ReviewCommand) -> bool,
    on: bool,
    window: &Window,
    cx: &App,
) -> PopupMenu {
    let mut rows = Menu::new();
    for entry in shown(place, &skip) {
        rows = match entry {
            Entry::Command(CommandId::Review(command)) => {
                let pick = Rc::clone(pick);
                let id = CommandId::Review(command);
                let row = Row::new(item_label(command, on))
                    .shortcut(action(id))
                    .disabled(!availability(id, ctx).is_live())
                    .on_click(move |_, window, cx| pick(command, window, cx));
                rows.row(if destroys(command) {
                    crate::ui::destructive::menu_row(row)
                } else {
                    row
                })
            }
            Entry::Separator => rows.separator(),
            // The bar's own entries never sit in a panel's menu.
            _ => rows,
        };
    }
    rows.build(menu, window, cx)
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

/// A Changes row's menu, for `path`.
pub(crate) fn change_row(
    menu: PopupMenu,
    review: &Entity<ReviewState>,
    path: RepoPath,
    window: &mut Window,
    cx: &mut Context<'_, PopupMenu>,
) -> PopupMenu {
    let ctx = ctx(review, cx);
    let viewed = viewed(review, &path, cx);
    let review = review.clone();
    let pick: Pick = Rc::new(move |command, window, cx| {
        on_file(command, &review, path.clone(), window, cx);
    });
    items(
        menu,
        ReviewPlace::ChangeRow,
        &ctx,
        &pick,
        |_| false,
        viewed,
        window,
        cx,
    )
}

/// An All files row's menu, for `path`; a folder has no Open.
pub(crate) fn file_row(
    menu: PopupMenu,
    review: &Entity<ReviewState>,
    path: RepoPath,
    folder: bool,
    window: &Window,
    cx: &mut Context<'_, PopupMenu>,
) -> PopupMenu {
    let ctx = ctx(review, cx);
    let viewed = viewed(review, &path, cx);
    let review = review.clone();
    let pick: Pick = Rc::new(move |command, window, cx| {
        on_file(command, &review, path.clone(), window, cx);
    });
    let skip = move |command| folder && command == ReviewCommand::OpenFile;
    items(
        menu,
        ReviewPlace::FileRow,
        &ctx,
        &pick,
        skip,
        viewed,
        window,
        cx,
    )
}

/// A thread's menu: GitHub's has Open on GitHub and Add to chat only;
/// Ensemblr's has no Open on GitHub.
pub(crate) fn thread(
    menu: PopupMenu,
    review: &Entity<ReviewState>,
    thread: ThreadRef,
    window: &Window,
    cx: &mut Context<'_, PopupMenu>,
) -> PopupMenu {
    let ctx = ctx(review, cx);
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
    use crate::command::review::ReviewCommand;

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
