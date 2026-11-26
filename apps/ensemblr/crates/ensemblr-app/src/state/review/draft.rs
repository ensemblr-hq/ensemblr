//! Each Workspace's pull request title and description as the user writes
//! them, seeded from its pull request, and emptied once the Workspace has
//! left that pull request, as Continue leaves a merged one (ADR 0156).

use ensemblr_client::ChecksView;
use ensemblr_core::{BranchName, WorkspaceId};
use gpui::App;

use super::ReviewState;

/// The pull request's title and description, as the user writes them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct PrDraft {
    /// The title.
    pub(crate) title: String,
    /// The description.
    pub(crate) body: String,
    /// The user changed the title since it was seeded.
    pub(crate) title_touched: bool,
    /// The user changed the description since it was seeded.
    pub(crate) body_touched: bool,
    /// The pull request it was seeded from, if any.
    pub(crate) seeded: Option<u64>,
    /// The Workspace's branch when it was seeded: once the Workspace is on
    /// another, as after Continue, the draft is the old pull request's.
    pub(crate) branch: Option<BranchName>,
}

impl ReviewState {
    /// The shown Workspace's pull request draft, seeded from its pull
    /// request when that changed.
    pub(crate) fn draft(&self) -> PrDraft {
        self.shown
            .workspace
            .and_then(|workspace| self.drafts.get(&workspace))
            .cloned()
            .unwrap_or_default()
    }

    /// Changes the shown Workspace's pull request draft with `change`.
    pub(crate) fn set_draft(&mut self, change: impl FnOnce(&mut PrDraft)) {
        if let Some(workspace) = self.shown.workspace {
            change(self.drafts.entry(workspace).or_default());
        }
    }

    /// Seeds `workspace`'s draft from the pull request `checks` shows, when
    /// it is one the draft hasn't seen and its head is the Workspace's
    /// branch in the store in `cx`. The daemon finds a pull request by that
    /// branch, so a frame sent before Continue that lands after its reply
    /// names the merged branch and seeds nothing.
    ///
    /// A draft seeded from a pull request the Workspace no longer has goes
    /// empty: after Continue the merged one's title and description would
    /// otherwise reach the next Create PR. A draft the user wrote before any
    /// pull request stays.
    pub(super) fn seed_draft(&mut self, workspace: WorkspaceId, checks: &ChecksView, cx: &App) {
        let branch = self.branch_of(workspace, cx).cloned();
        let draft = self.drafts.entry(workspace).or_default();
        match &checks.pr {
            Some(pr) if branch.as_ref() != Some(&pr.pr.head) => {}
            Some(pr) if draft.seeded != Some(pr.pr.number) => {
                *draft = PrDraft {
                    title: pr.title.clone(),
                    body: pr.body.clone(),
                    seeded: Some(pr.pr.number),
                    branch,
                    ..PrDraft::default()
                };
            }
            None if draft.seeded.is_some() => *draft = PrDraft::default(),
            _ => {}
        }
    }

    /// Drops `workspace`'s draft when it was left on another branch, as
    /// [`Self::draft_left_behind`] says from the store in `cx`.
    ///
    /// Returns whether it dropped one.
    pub(super) fn drop_left_draft(&mut self, workspace: WorkspaceId, cx: &App) -> bool {
        self.draft_left_behind(workspace, cx) && self.drafts.remove(&workspace).is_some()
    }

    /// Whether `workspace`'s draft was seeded from a pull request while the
    /// Workspace was on another branch than the one the store in `cx` has
    /// now. Continue's reply carries the new branch, so this holds before
    /// the cleared Checks tab arrives, and when a Workspace continued
    /// elsewhere shows.
    pub(super) fn draft_left_behind(&self, workspace: WorkspaceId, cx: &App) -> bool {
        self.drafts.get(&workspace).is_some_and(|draft| {
            draft.seeded.is_some() && draft.branch.as_ref() != self.branch_of(workspace, cx)
        })
    }

    /// `workspace`'s branch as the store in `cx` has it, if it knows the
    /// Workspace.
    fn branch_of<'a>(&self, workspace: WorkspaceId, cx: &'a App) -> Option<&'a BranchName> {
        self.app
            .read(cx)
            .store()
            .workspace(workspace)
            .map(|summary| &summary.branch)
    }
}
