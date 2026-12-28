//! The merge dialog's second look (plan §1.9): what stands in the way,
//! whether the warned override can pass it, and what Merge would do. A
//! draft, a closed pull request or a conflict can't be overridden; failing
//! or running checks can, with `--admin`, where the repository lets it.

use ensemblr_core::review::merge::{
    Blocker, GitlabMergePolicy, MergeMethod, MergePreview, SquashOption,
};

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
        .find(|blocker| !overridable(blocker) || !preview.override_available);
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
/// when the repository said nothing. A GitLab project's method is its
/// settings', never picked per merge, and GitLab has no rebase merge: the
/// list there holds squash or a merge commit, which the squash toggle picks
/// between.
pub(crate) fn methods(preview: &MergePreview) -> Vec<MergeMethod> {
    let listed: Vec<MergeMethod> = preview
        .methods
        .iter()
        .copied()
        .filter(|method| preview.merge_policy.is_none() || *method != MergeMethod::Rebase)
        .collect();
    if listed.is_empty() {
        vec![MergeMethod::default()]
    } else {
        listed
    }
}

/// The squash toggle a GitLab project's setting leaves the dialog.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Squash {
    /// The toggle's initial position: on squashes the commits into one.
    pub(crate) on: bool,
    /// The project's setting fixes it: the toggle shows but can't move.
    pub(crate) locked: bool,
}

/// The squash toggle `policy` allows: always squashes is on and locked,
/// never squashes is off and locked, and the two defaults are free to move.
pub(crate) const fn squash(policy: GitlabMergePolicy) -> Squash {
    match policy.squash {
        SquashOption::Always => Squash {
            on: true,
            locked: true,
        },
        SquashOption::Never => Squash {
            on: false,
            locked: true,
        },
        SquashOption::DefaultOn => Squash {
            on: true,
            locked: false,
        },
        SquashOption::DefaultOff => Squash {
            on: false,
            locked: false,
        },
    }
}

/// The method `squash` sends: squash when the toggle is on, a merge commit
/// when it is off, the project's own method applying either way.
pub(crate) const fn method_for(squash: bool) -> MergeMethod {
    if squash {
        MergeMethod::Squash
    } else {
        MergeMethod::Merge
    }
}

/// The method the dialog starts on for `preview`: GitLab's follows the
/// squash toggle's initial position, GitHub's is the repository's default.
pub(crate) fn initial_method(preview: &MergePreview) -> MergeMethod {
    preview.merge_policy.map_or_else(
        || methods(preview).first().copied().unwrap_or_default(),
        |policy| {
            let toggle = squash(policy);
            if preview.preserve_commits
                && !toggle.locked
                && preview.methods.first() == Some(&MergeMethod::Merge)
            {
                MergeMethod::Merge
            } else {
                method_for(toggle.on)
            }
        },
    )
}

#[cfg(any(test, feature = "ui-snapshots"))]
#[expect(clippy::unwrap_used, reason = "literal snapshot fixtures are valid")]
pub(crate) mod testing {
    use ensemblr_core::review::CommitId;
    use ensemblr_core::review::merge::{
        AfterMerge, BaseSyncPlan, Blocker, MergeMethod, MergePreview,
    };
    use ensemblr_core::review::pr::{CheckState, PrState};
    use ensemblr_core::{BaseBranch, RepoPath};

    use crate::model::review::checks::testing::{check, view};

    /// Returns the preview of PR #482 with `blockers`, its unresolved
    /// comments as many as the Checks fixture beside it shows.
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
            preserve_commits: false,
            pr: snapshot.pr,
            title: snapshot.title,
            state: snapshot.state,
            head: CommitId::from_bytes([7; 20]),
            checks,
            pending: 0,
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
                further: ensemblr_core::review::closing::ClosingIssues::default(),
                base: BaseBranch::new("main").ok(),
                base_sync: BaseSyncPlan::FastForward,
                archive: false,
            },
            methods: vec![MergeMethod::Squash, MergeMethod::Merge, MergeMethod::Rebase],
            unmerged_worktrees: 0,
            merge_policy: None,
            override_available: true,
        }
    }

    /// The preview of merge request !482 on GitLab with `blockers`, under
    /// `policy`: no override of blocking checks.
    pub(crate) fn gitlab_preview(
        blockers: Vec<Blocker>,
        policy: ensemblr_core::review::merge::GitlabMergePolicy,
    ) -> MergePreview {
        let mut preview = preview(blockers);
        preview.methods = vec![MergeMethod::Squash, MergeMethod::Merge];
        preview.merge_policy = Some(policy);
        preview.override_available = false;
        preview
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

    use ensemblr_core::review::merge::{GitlabMergePolicy, ProjectMergeMethod, SquashOption};

    use super::testing::gitlab_preview;
    use super::{initial_method, squash};

    fn policy(squash: SquashOption) -> GitlabMergePolicy {
        GitlabMergePolicy {
            method: ProjectMergeMethod::FastForward,
            squash,
        }
    }

    #[test]
    fn a_project_that_always_squashes_shows_the_toggle_on_and_locked() {
        let toggle = squash(policy(SquashOption::Always));
        assert!(toggle.on && toggle.locked);
        assert_eq!(
            initial_method(&gitlab_preview(Vec::new(), policy(SquashOption::Always))),
            MergeMethod::Squash
        );
    }

    #[test]
    fn a_project_that_never_squashes_shows_the_toggle_off_and_locked() {
        let toggle = squash(policy(SquashOption::Never));
        assert!(!toggle.on && toggle.locked);
        assert_eq!(
            initial_method(&gitlab_preview(Vec::new(), policy(SquashOption::Never))),
            MergeMethod::Merge
        );
    }

    #[test]
    fn the_default_squash_settings_start_where_they_say_and_move() {
        let on = squash(policy(SquashOption::DefaultOn));
        let off = squash(policy(SquashOption::DefaultOff));
        assert!(on.on && !on.locked);
        assert!(!off.on && !off.locked);
    }

    #[test]
    fn gitlab_never_offers_a_rebase_merge() {
        let mut preview = gitlab_preview(Vec::new(), policy(SquashOption::DefaultOn));
        preview.methods = vec![MergeMethod::Squash, MergeMethod::Merge, MergeMethod::Rebase];
        assert_eq!(methods(&preview), [MergeMethod::Squash, MergeMethod::Merge]);
    }

    #[test]
    fn without_an_override_failing_checks_refuse_the_merge() {
        let failing = vec![Blocker::ChecksFailing {
            names: vec!["unit".to_owned()],
        }];
        let preview = gitlab_preview(failing.clone(), policy(SquashOption::DefaultOn));
        let ticked = confirm(&preview, true);
        assert_eq!(ticked, Confirm::Refused(failing[0].clone()));
        assert!(!ticked.allowed());
        let pending = gitlab_preview(
            vec![Blocker::ChecksPending { count: 1 }],
            policy(SquashOption::DefaultOn),
        );
        assert!(!confirm(&pending, true).allowed());
    }
    #[test]
    fn carried_gitlab_history_overrides_only_a_movable_squash_default() {
        let mut carried = gitlab_preview(Vec::new(), policy(SquashOption::DefaultOn));
        carried.methods = vec![MergeMethod::Merge, MergeMethod::Squash];
        carried.preserve_commits = true;
        assert_eq!(initial_method(&carried), MergeMethod::Merge);
        assert!(!squash(carried.merge_policy.unwrap()).locked);
        carried.preserve_commits = false;
        assert_eq!(initial_method(&carried), MergeMethod::Squash);
    }
}
