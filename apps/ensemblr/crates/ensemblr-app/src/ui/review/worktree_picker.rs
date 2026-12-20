//! The worktree picker All files and Changes share (ADR 0248): one button in
//! the tab strip's tools, shown while the Workspace has a live Child
//! worktree, naming the worktree both tabs show and choosing another.

use ensemblr_core::{WorkspaceId, WorktreeId};
use ensemblr_ui::menu::{Menu, Row};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::tooltip::Tipped as _;
use gpui::{
    Anchor, AnyElement, App, Entity, IntoElement as _, ParentElement as _, SharedString,
    Styled as _, Window, div, px,
};
use gpui_component::Icon;
use gpui_component::button::Button;
use gpui_component::menu::DropdownMenu as _;

use super::agents::dialogs::live_children;
use crate::state::review::ReviewState;
use crate::strings::child_worktrees as words;

/// The widest the picker grows before its label is cut.
const MOST: f32 = 160.;

/// What the picker's button says for `workspace`: the picked child's name, or
/// Root. `None` while the Workspace has no live child, when no picker shows.
pub(crate) fn label(
    review: &ReviewState,
    workspace: WorkspaceId,
    cx: &App,
) -> Option<SharedString> {
    let children = live_children(review.app().read(cx), workspace);
    if children.is_empty() {
        return None;
    }
    let picked = review.view().worktree;
    Some(
        picked
            .and_then(|id| children.iter().find(|child| child.id == id))
            .map_or_else(
                || SharedString::from(words::PICKER_ROOT.get()),
                |child| SharedString::from(child.name.clone()),
            ),
    )
}

/// The picker: Root, the default, and each live Child worktree, the one shown
/// checked. `id` names its button and its probe, so each tab's is its own.
/// A child's files and changes are read-only; the label is cut when the
/// strip runs short. `None` while the Workspace has no live child.
pub(crate) fn picker(
    id: &'static str,
    review: &Entity<ReviewState>,
    workspace: WorkspaceId,
    cx: &App,
) -> Option<AnyElement> {
    let state = review.read(cx);
    let label = label(state, workspace, cx)?;
    let children = live_children(state.app().read(cx), workspace);
    let picked = state.view().worktree;
    let review = review.clone();
    let button = Button::new(id)
        .probe(id)
        .outline()
        .dense()
        .max_w_full()
        .icon(Icon::default().path("icons/git-fork.svg"))
        .label(label)
        .tip(words::PICKER_TIP)
        .dropdown_menu_with_anchor(Anchor::TopRight, move |popup, window, cx| {
            let pick = |worktree: Option<WorktreeId>| {
                let review = review.clone();
                move |_: &gpui::ClickEvent, _: &mut Window, cx: &mut App| {
                    review.update(cx, |review, cx| {
                        review.pick_worktree(workspace, worktree, cx);
                    });
                }
            };
            let mut menu = Menu::new().row(
                Row::new(words::PICKER_ROOT)
                    .checked(picked.is_none())
                    .on_click(pick(None)),
            );
            for child in &children {
                menu = menu.row(
                    Row::new(child.name.clone())
                        .checked(picked == Some(child.id))
                        .on_click(pick(Some(child.id))),
                );
            }
            menu.build(popup, window, cx)
        });
    Some(
        div()
            .min_w_0()
            .max_w(px(MOST))
            .child(button)
            .into_any_element(),
    )
}

#[cfg(test)]
mod tests;
