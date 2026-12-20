//! The review side of Child worktrees (phase 21, ADR 0205, 0206, 0248): which
//! worktree Changes and All files show, merging one back and discarding one from the
//! Agents panel or a command, and the last refusal of each merge back,
//! which its rows' worktree mark says in its tooltip until the merge back
//! is asked again (ADR 0208).

use std::collections::BTreeMap;

use ensemblr_core::worktree::MergeRefusal;
use ensemblr_core::{WorkspaceId, WorktreeId, WorktreeState};
use gpui::{AnyWindowHandle, App, Context};

use super::ReviewState;
use crate::state::app::worktrees::MergeOutcome;

impl ReviewState {
    /// The last refused merge back of each child.
    pub(crate) const fn merge_refusals(&self) -> &BTreeMap<WorktreeId, MergeRefusal> {
        &self.merge_refusals
    }

    /// Records a refused merge back, as the snapshot scenes show one.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn set_merge_refusal(
        &mut self,
        worktree: WorktreeId,
        refusal: MergeRefusal,
        cx: &mut Context<'_, Self>,
    ) {
        self.merge_refusals.insert(worktree, refusal);
        cx.notify();
    }

    /// Whether the panel shows a Child worktree, whose diff and files are
    /// read-only: no Viewed marks, no comments.
    pub(crate) fn read_only(&self) -> bool {
        self.view().worktree.is_some()
    }

    /// Makes Changes and All files show `worktree` of `workspace`; `None` for
    /// the root.
    pub(crate) fn pick_worktree(
        &mut self,
        workspace: WorkspaceId,
        worktree: Option<WorktreeId>,
        cx: &mut Context<'_, Self>,
    ) {
        self.update_view(workspace, |view| view.show_worktree(worktree), cx);
    }

    /// Whether `workspace`'s picked worktree is no longer live: merged,
    /// discarded or never known.
    pub(super) fn picked_worktree_gone(&self, workspace: WorkspaceId, cx: &App) -> bool {
        let Some(picked) = self.views.get(&workspace).and_then(|view| view.worktree) else {
            return false;
        };
        !self
            .app
            .read(cx)
            .store()
            .workspace(workspace)
            .is_some_and(|summary| {
                summary
                    .children
                    .iter()
                    .any(|child| child.id == picked && child.state == WorktreeState::Live)
            })
    }

    /// Merges `worktree` back into `workspace`'s root. A refusal shows as an
    /// error toast and is kept for the worktree mark's tooltip; a merge that
    /// went through takes the child off Changes if it showed it.
    pub(crate) fn merge_worktree(
        &mut self,
        workspace: WorkspaceId,
        worktree: WorktreeId,
        window: Option<AnyWindowHandle>,
        cx: &mut Context<'_, Self>,
    ) {
        self.merge_refusals.remove(&worktree);
        cx.notify();
        let asked = self.app.update(cx, |app, cx| {
            app.merge_worktree(workspace, worktree, window, cx)
        });
        cx.spawn(async move |this, cx| {
            let outcome = asked.await;
            let _gone = this.update(cx, |this, cx| match outcome {
                MergeOutcome::Refused(refusal) => {
                    // A merge asked from the palette may have no row to show it.
                    if let Some(window) = window {
                        let text = crate::strings::child_worktrees::refusal(&refusal);
                        crate::state::toast::error(window, text.headline, cx);
                    }
                    this.merge_refusals.insert(worktree, refusal);
                    cx.notify();
                }
                MergeOutcome::Merged => this.leave(workspace, worktree, cx),
                MergeOutcome::Failed => {}
            });
        })
        .detach();
    }

    /// Discards `worktree`, once the user confirmed.
    pub(crate) fn discard_worktree(
        &mut self,
        workspace: WorkspaceId,
        worktree: WorktreeId,
        window: Option<AnyWindowHandle>,
        cx: &mut Context<'_, Self>,
    ) {
        let asked = self.app.update(cx, |app, cx| {
            app.discard_worktree(workspace, worktree, window, cx)
        });
        cx.spawn(async move |this, cx| {
            if asked.await.is_some() {
                let _gone = this.update(cx, |this, cx| this.leave(workspace, worktree, cx));
            }
        })
        .detach();
    }

    /// `worktree` ended: its refusal goes, and Changes goes back to the root
    /// if it showed it.
    fn leave(&mut self, workspace: WorkspaceId, worktree: WorktreeId, cx: &mut Context<'_, Self>) {
        self.merge_refusals.remove(&worktree);
        if self.views.get(&workspace).and_then(|view| view.worktree) == Some(worktree) {
            self.pick_worktree(workspace, None, cx);
        } else {
            cx.notify();
        }
    }
}
