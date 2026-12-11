//! The merge dialog's second look (plan §1.9): what stands in the way,
//! whether the warned override can pass it, and what Merge would do. A
//! draft, a closed pull request or a conflict can't be overridden; failing
//! or running checks can, with `--admin`, where the repository lets it.

use ensemblr_core::review::merge::{Blocker, MergeMethod, MergePreview};

/// Whether Merge can be pressed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Confirm {
    /// Nothing stands in the way: Merge is the primary button.
    Clear,
    /// Checks fail or run: Merge needs the override ticked, and then is a
    /// danger button.
    Override {
        /// It is ticked.
        ticked: bool,
    },
    /// It can't merge: Merge stays disabled, saying why.
    Refused(Blocker),
}

impl Confirm {
    /// Merge can be pressed now.
    pub(crate) const fn allowed(&self) -> bool {
        matches!(self, Self::Clear | Self::Override { ticked: true })
    }

    /// Merge is the danger button.
    pub(crate) const fn danger(&self) -> bool {
        matches!(self, Self::Override { ticked: true })
    }
}

/// Whether `preview` can merge, with the override `ticked`.
pub(crate) fn confirm(preview: &MergePreview, ticked: bool) -> Confirm {
    let refusal = preview
        .blockers
        .iter()
        .find(|blocker| !overridable(blocker));
    if let Some(blocker) = refusal {
        return Confirm::Refused(blocker.clone());
    }
    if preview.blockers.is_empty() {
        Confirm::Clear
    } else {
        Confirm::Override { ticked }
    }
}

/// Whether the warned override passes `blocker`.
const fn overridable(blocker: &Blocker) -> bool {
    matches!(
        blocker,
        Blocker::ChecksFailing { .. } | Blocker::ChecksPending { .. }
    )
}

/// The methods the dialog offers, the repository's default first; squash
/// when the repository said nothing.
pub(crate) fn methods(preview: &MergePreview) -> Vec<MergeMethod> {
    if preview.methods.is_empty() {
        vec![MergeMethod::default()]
    } else {
        preview.methods.clone()
    }
}

#[cfg(any(test, feature = "ui-snapshots"))]
#[cfg_attr(
    any(test, feature = "ui-snapshots"),
    expect(clippy::unwrap_used, reason = "literal snapshot fixtures are valid")
)]
pub(crate) mod testing {
    use ensemblr_core::review::CommitId;
    use ensemblr_core::review::merge::{
        AfterMerge, BaseSyncPlan, Blocker, MergeMethod, MergePreview,
    };
    use ensemblr_core::review::pr::{CheckState, PrState};
    use ensemblr_core::{BaseBranch, RepoPath};

    use crate::model::review::checks::testing::{check, view};

    /// The preview of PR #482 with `blockers`.
    pub(crate) fn preview(blockers: Vec<Blocker>) -> MergePreview {
        let snapshot = view(
            PrState::Open,
            ensemblr_core::review::pr::PrPill::Ready,
            vec![
                check("lint", CheckState::Pass),
                check("test (linux)", CheckState::Pass),
            ],
        )
        .pr
        .unwrap();
        let mut checks = snapshot.checks;
        for blocker in &blockers {
            if let Blocker::ChecksFailing { names } = blocker {
                for check in checks
                    .iter_mut()
                    .filter(|check| names.contains(&check.name))
                {
                    check.state = CheckState::Fail;
                }
            }
        }
        MergePreview {
            pr: snapshot.pr,
            title: snapshot.title,
            state: snapshot.state,
            head: CommitId::from_bytes([7; 20]),
            checks,
            pending: 0,
            // As many as the Checks fixture beside it shows.
            unresolved_comments: 4,
            open_todos: 2,
            conflicts: blockers
                .contains(&Blocker::Conflicts)
                .then(|| RepoPath::parse("src/merge.rs").unwrap())
                .into_iter()
                .collect(),
            blockers,
            after: AfterMerge {
                card_done: true,
                issue: None,
                base: BaseBranch::new("main").ok(),
                base_sync: BaseSyncPlan::FastForward,
                archive: false,
            },
            methods: vec![MergeMethod::Squash, MergeMethod::Merge, MergeMethod::Rebase],
            unmerged_worktrees: 0,
            merge_policy: None,
            override_available: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_core::review::merge::{Blocker, MergeMethod};

    use super::testing::preview;
    use super::{Confirm, confirm, methods};

    #[test]
    fn a_clear_pull_request_merges_at_once() {
        let clear = confirm(&preview(Vec::new()), false);
        assert_eq!(clear, Confirm::Clear);
        assert!(clear.allowed() && !clear.danger());
    }

    #[test]
    fn failing_checks_need_the_override_which_turns_merge_red() {
        let failing = preview(vec![Blocker::ChecksFailing {
            names: vec!["test (linux)".to_owned()],
        }]);
        assert!(!confirm(&failing, false).allowed());
        let ticked = confirm(&failing, true);
        assert!(ticked.allowed() && ticked.danger());
    }

    #[test]
    fn a_draft_or_a_conflict_cant_be_overridden() {
        for blocker in [Blocker::Draft, Blocker::Conflicts, Blocker::NotOpen] {
            let refused = confirm(
                &preview(vec![Blocker::ChecksPending { count: 2 }, blocker.clone()]),
                true,
            );
            assert_eq!(refused, Confirm::Refused(blocker));
            assert!(!refused.allowed());
        }
    }

    #[test]
    fn squash_is_offered_when_the_repository_says_nothing() {
        let mut quiet = preview(Vec::new());
        quiet.methods.clear();
        assert_eq!(methods(&quiet), [MergeMethod::Squash]);
    }
}
