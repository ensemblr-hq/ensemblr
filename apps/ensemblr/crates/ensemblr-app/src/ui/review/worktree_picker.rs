//! The worktree picker All files and Changes share (ADR 0248): one button
//! among their tools, shown while the Workspace has a live Child worktree,
//! naming the worktree both tabs show and choosing another.

use ensemblr_core::{WorkspaceId, WorktreeId};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::settings_parts::choices::{PickRow, pick_button};
use ensemblr_ui::tooltip::Tipped as _;
use gpui::{
    Anchor, AnyElement, App, Entity, IntoElement as _, ParentElement as _, SharedString,
    Styled as _, div, px,
};
use gpui_component::Icon;
use gpui_component::button::{Button, ButtonVariants as _};

use super::agents::dialogs::live_children;
use crate::state::review::ReviewState;
use crate::strings::child_worktrees as words;

/// The widest the picker grows before its label is cut: what the narrowest
/// panel has left beside a source picker that reads All changes.
const MOST: f32 = 128.;

/// What the picker's button says for `workspace`: the picked child's name, or
/// Root. `None` while the Workspace has no live child, when no picker shows.
fn label(review: &ReviewState, workspace: WorkspaceId, cx: &App) -> Option<SharedString> {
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
/// A child's files and changes are read-only. It comes first on the island,
/// whose surface has the one edge, so its menu opens from its left, and it
/// never gives way. `None` while the Workspace has no live child.
pub(crate) fn picker(
    id: &'static str,
    review: &Entity<ReviewState>,
    workspace: WorkspaceId,
    cx: &App,
) -> Option<AnyElement> {
    let state = review.read(cx);
    let label = label(state, workspace, cx)?;
    let choices: Vec<(Option<WorktreeId>, SharedString)> =
        std::iter::once((None, words::PICKER_ROOT.get().into()))
            .chain(
                live_children(state.app().read(cx), workspace)
                    .into_iter()
                    .map(|child| (Some(child.id), child.name.clone().into())),
            )
            .collect();
    let picked = state.view().worktree;
    let review = review.clone();
    let button = Button::new(id)
        .probe(id)
        .ghost()
        .dense()
        .max_w_full()
        .icon(Icon::default().path("icons/git-fork.svg"))
        .tip(words::PICKER_TIP);
    let button = pick_button(
        button,
        label,
        Anchor::TopLeft,
        false,
        choices,
        move |_, (worktree, name), _| PickRow::plain(name.clone(), *worktree == picked),
        move |&(worktree, _), _, cx| {
            review.update(cx, |review, cx| {
                review.pick_worktree(workspace, worktree, cx);
            });
        },
    );
    Some(
        div()
            .flex_none()
            .max_w(px(MOST))
            .child(button)
            .into_any_element(),
    )
}

#[cfg(test)]
mod tests;
