//! The panels' own menus (plan §3.4): a Changes row's, an All files row's
//! and a thread's, laid out from the command table's `MenuPlace::Review`
//! places, so they name each command as every other menu does. Each item
//! acts on its own row or thread, as a Workspace menu's items do; one that
//! can't run now is disabled. The code surface's row menu adds Copy Line
//! and Copy Hunk, read while the menu is built (`docs/gpui.md` §Text
//! selection).

use std::rc::Rc;

use ensemblr_core::RepoPath;
use gpui::{App, Context, Entity, Window};
use gpui_component::menu::{PopupMenu, PopupMenuItem};

use super::commands::{on_file, on_thread};
use crate::command::menus::{Entry, entries};
use crate::command::review::{ReviewCommand, ReviewPlace};
use crate::command::{CommandId, Ctx, MenuPlace, availability};
use crate::state::layout::SavedLayout;
use crate::state::review::{ReviewState, ThreadRef};
use crate::strings::commands::label;

/// What an item does when picked.
type Pick = Rc<dyn Fn(ReviewCommand, &mut Window, &mut App)>;

/// `menu` with `place`'s items, each running `pick`; disabled where `ctx`
/// says so.
fn items(
    menu: PopupMenu,
    place: ReviewPlace,
    ctx: &Ctx,
    pick: &Pick,
    skip: impl Fn(ReviewCommand) -> bool,
) -> PopupMenu {
    let mut menu = menu;
    for entry in entries(MenuPlace::Review(place)) {
        menu = match entry {
            Entry::Command(CommandId::Review(command)) if !skip(command) => {
                let pick = Rc::clone(pick);
                menu.item(
                    PopupMenuItem::new(label(CommandId::Review(command)))
                        .disabled(!availability(CommandId::Review(command), ctx).is_live())
                        .on_click(move |_, window, cx| pick(command, window, cx)),
                )
            }
            Entry::Separator => menu.separator(),
            // The bar's own entries never sit in a panel's menu.
            _ => menu,
        };
    }
    menu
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
    _: &mut Window,
    cx: &mut Context<'_, PopupMenu>,
) -> PopupMenu {
    let ctx = ctx(review, cx);
    let review = review.clone();
    let pick: Pick = Rc::new(move |command, window, cx| {
        on_file(command, &review, path.clone(), window, cx);
    });
    items(menu, ReviewPlace::ChangeRow, &ctx, &pick, |_| false)
}

/// An All files row's menu, for `path`; a folder has no Open.
pub(crate) fn file_row(
    menu: PopupMenu,
    review: &Entity<ReviewState>,
    path: RepoPath,
    folder: bool,
    cx: &mut Context<'_, PopupMenu>,
) -> PopupMenu {
    let ctx = ctx(review, cx);
    let review = review.clone();
    let pick: Pick = Rc::new(move |command, window, cx| {
        on_file(command, &review, path.clone(), window, cx);
    });
    items(menu, ReviewPlace::FileRow, &ctx, &pick, move |command| {
        folder && command == ReviewCommand::OpenFile
    })
}

/// A thread's menu: GitHub's has Open on GitHub and Add to chat only;
/// Ensemblr's has no Open on GitHub.
pub(crate) fn thread(
    menu: PopupMenu,
    review: &Entity<ReviewState>,
    thread: ThreadRef,
    cx: &mut Context<'_, PopupMenu>,
) -> PopupMenu {
    let ctx = ctx(review, cx);
    let github = matches!(thread, ThreadRef::Github(_));
    let review = review.clone();
    let pick: Pick =
        Rc::new(move |command, window, cx| on_thread(command, &review, &thread, window, cx));
    items(menu, ReviewPlace::Thread, &ctx, &pick, move |command| {
        if github {
            !matches!(
                command,
                ReviewCommand::OpenOnGithub | ReviewCommand::AddCommentToChat
            )
        } else {
            command == ReviewCommand::OpenOnGithub
        }
    })
}
