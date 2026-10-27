//! What the close-out does to the local Base branch: only ever a
//! fast-forward (Builder B; Ensemblr 0.2 ADR 0086). This decides; the
//! daemon's git CLI acts.
use super::CommitId;

/// Where the local Base branch is checked out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckedOut {
    /// Nowhere.
    Nowhere,
    /// In the Project's own clone.
    RootClone,
    /// In another worktree.
    OtherWorktree,
    /// `git worktree list` failed.
    Unknown,
}

/// What is known once the remote's branch was fetched.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BaseFacts {
    /// `update_base_after_merge` is on.
    pub enabled: bool,
    /// The branch has an upstream (or `origin/<branch>` exists).
    pub upstream: bool,
    /// The local branch's tip.
    pub local: Option<CommitId>,
    /// The remote's tip after the fetch; `None` when the fetch failed.
    pub fetched: Option<CommitId>,
    /// The local branch has commits the remote's hasn't.
    pub local_has_own: bool,
    /// Where it is checked out.
    pub checked_out: CheckedOut,
}

/// What to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BaseStep {
    /// Nothing: it is the remote's.
    UpToDate,
    /// Nothing: it has commits of its own.
    Diverged,
    /// `git update-ref refs/heads/<branch> <new> <old>`: checked out
    /// nowhere.
    UpdateRef {
        /// Its tip now.
        old: CommitId,
        /// The remote's.
        new: CommitId,
    },
    /// `git -C <root> merge --ff-only <new>`: checked out in the root clone.
    MergeFfOnlyInRoot {
        /// The remote's tip.
        new: CommitId,
    },
    /// Nothing: another worktree has it.
    CheckedOutElsewhere,
    /// Nothing: the facts couldn't be read.
    Unavailable,
    /// Nothing: the setting is off.
    Disabled,
    /// Nothing: there is no upstream.
    NoUpstream,
}

/// The step `facts` call for: the setting, then the upstream, then what
/// the fetch found, then whether the branch is the remote's or has commits
/// of its own, and only then where it is checked out.
#[must_use]
pub fn plan(facts: &BaseFacts) -> BaseStep {
    if !facts.enabled {
        return BaseStep::Disabled;
    }
    if !facts.upstream {
        return BaseStep::NoUpstream;
    }
    let (Some(local), Some(new)) = (facts.local, facts.fetched) else {
        return BaseStep::Unavailable;
    };
    if local == new {
        return BaseStep::UpToDate;
    }
    if facts.local_has_own {
        return BaseStep::Diverged;
    }
    match facts.checked_out {
        CheckedOut::Nowhere => BaseStep::UpdateRef { old: local, new },
        CheckedOut::RootClone => BaseStep::MergeFfOnlyInRoot { new },
        CheckedOut::OtherWorktree => BaseStep::CheckedOutElsewhere,
        CheckedOut::Unknown => BaseStep::Unavailable,
    }
}

#[cfg(test)]
mod tests {
    use super::{BaseFacts, BaseStep, CheckedOut, plan};
    use crate::review::CommitId;

    const OLD: CommitId = CommitId::from_bytes([1; 20]);
    const NEW: CommitId = CommitId::from_bytes([2; 20]);

    fn facts(checked_out: CheckedOut) -> BaseFacts {
        BaseFacts {
            enabled: true,
            upstream: true,
            local: Some(OLD),
            fetched: Some(NEW),
            local_has_own: false,
            checked_out,
        }
    }

    #[test]
    fn a_branch_behind_its_remote_moves_by_where_it_is_checked_out() {
        assert_eq!(
            plan(&facts(CheckedOut::Nowhere)),
            BaseStep::UpdateRef { old: OLD, new: NEW }
        );
        assert_eq!(
            plan(&facts(CheckedOut::RootClone)),
            BaseStep::MergeFfOnlyInRoot { new: NEW }
        );
        assert_eq!(
            plan(&facts(CheckedOut::OtherWorktree)),
            BaseStep::CheckedOutElsewhere
        );
        assert_eq!(plan(&facts(CheckedOut::Unknown)), BaseStep::Unavailable);
    }

    #[test]
    fn nothing_moves_off_up_to_date_diverged_unfetched_or_without_an_upstream() {
        let cases = [
            (
                BaseFacts {
                    enabled: false,
                    ..facts(CheckedOut::Nowhere)
                },
                BaseStep::Disabled,
            ),
            (
                BaseFacts {
                    upstream: false,
                    ..facts(CheckedOut::Nowhere)
                },
                BaseStep::NoUpstream,
            ),
            (
                BaseFacts {
                    fetched: None,
                    ..facts(CheckedOut::Nowhere)
                },
                BaseStep::Unavailable,
            ),
            (
                BaseFacts {
                    local: None,
                    ..facts(CheckedOut::Nowhere)
                },
                BaseStep::Unavailable,
            ),
            (
                BaseFacts {
                    fetched: Some(OLD),
                    ..facts(CheckedOut::Unknown)
                },
                BaseStep::UpToDate,
            ),
            (
                BaseFacts {
                    local_has_own: true,
                    ..facts(CheckedOut::Nowhere)
                },
                BaseStep::Diverged,
            ),
        ];
        for (facts, step) in cases {
            assert_eq!(plan(&facts), step, "{facts:?}");
        }
    }
}
