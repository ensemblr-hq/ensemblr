//! Where a Session branch asked from this timeline is, which its prompt
//! shows: Branch from here spinning while it is on its way, or why it
//! failed with Try again (`state::chat::branch`).

use ensemblr_core::timeline::TimelineSeq;
use ensemblr_ui::timeline::BranchState;
use gpui::Context;

use super::SessionTimeline;

impl SessionTimeline {
    /// The prompt a branch was last asked from, and where it is.
    pub(crate) fn branch(&self) -> Option<(TimelineSeq, &BranchState)> {
        self.branch.as_ref().map(|(at, state)| (*at, state))
    }

    /// Whether a branch from this timeline is on its way: one at a time,
    /// so a second press makes none.
    pub(crate) fn branching(&self) -> bool {
        matches!(self.branch, Some((_, BranchState::Pending)))
    }

    /// The branch from the prompt `seq` is now `state`; its prompt shows it.
    pub(crate) fn set_branch(
        &mut self,
        seq: TimelineSeq,
        state: BranchState,
        cx: &mut Context<'_, Self>,
    ) {
        self.branch = (state != BranchState::Idle).then_some((seq, state));
        self.revision += 1;
        if let Some(index) = self.row_index(seq) {
            self.list.remeasure_items(index..index + 1);
        }
        cx.notify();
    }
}
