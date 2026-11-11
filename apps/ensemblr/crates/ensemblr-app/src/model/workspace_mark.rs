//! A Workspace's one mark in every list (the sidebar, the Board, the
//! palette): its agents' when they need the user, work or failed, and
//! otherwise where its branch and pull request stand (ADR 0138).
//!
//! Needs you comes before working, working before a failed turn, and a
//! failed turn before the git state. A finished, unread turn shows the git
//! state: unread is a weight, never a mark. The git state takes the PR
//! band's colours, so the row and the band agree (ADR 0159).

use ensemblr_core::activity::Mark;
use ensemblr_core::review::pr::PrPill;
use ensemblr_core::workspace::Lifecycle;

use super::status::{Shape, Tone, shape, tone};

/// Where a Workspace whose agents are at rest stands with git.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Git {
    /// No pull request yet: the branch.
    Branch,
    /// A draft pull request.
    Draft,
    /// An open pull request.
    Open,
    /// An open pull request whose checks run.
    Checking,
    /// An open pull request with a failed check.
    Failing,
    /// An open pull request GitHub says conflicts with its base.
    Conflicting,
    /// An open pull request GitHub can merge now: the user should act.
    Ready,
    /// Merged.
    Merged,
    /// Closed without merging.
    Closed,
    /// Archived, with nothing left to ship.
    Done,
}

/// What a Workspace's mark shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum WorkspaceMark {
    /// Its agents need the user, work, or their last turn failed.
    Agent(Mark),
    /// Its agents are at rest: its git state.
    Git(Git),
}

/// A Workspace's mark from its agents' `mark`, its pull request's `pr`
/// and its `lifecycle`.
pub(crate) const fn workspace_mark(
    mark: Mark,
    pr: Option<PrPill>,
    lifecycle: Lifecycle,
) -> WorkspaceMark {
    match mark {
        Mark::NeedsYou { .. } | Mark::Working | Mark::Failed { .. } => WorkspaceMark::Agent(mark),
        Mark::Idle | Mark::Finished => WorkspaceMark::Git(git(pr, lifecycle)),
    }
}

/// Where the branch and its pull request stand. A merged or closed pull
/// request says so even once archived.
const fn git(pr: Option<PrPill>, lifecycle: Lifecycle) -> Git {
    match (pr, lifecycle) {
        (Some(PrPill::Merged), _) => Git::Merged,
        (Some(PrPill::Closed), _) => Git::Closed,
        (_, Lifecycle::Archived) => Git::Done,
        (None, Lifecycle::Live) => Git::Branch,
        (Some(PrPill::Draft), _) => Git::Draft,
        (Some(PrPill::Open), _) => Git::Open,
        (Some(PrPill::Checking), _) => Git::Checking,
        (Some(PrPill::Failing), _) => Git::Failing,
        (Some(PrPill::Conflicting), _) => Git::Conflicting,
        (Some(PrPill::Ready), _) => Git::Ready,
    }
}

impl WorkspaceMark {
    /// Its icon and colour, the PR band's for the same state (ADR 0159,
    /// 0165): amber while checks run, green when ready to merge, red when a
    /// check fails or it conflicts, purple once merged, muted for the rest.
    pub(crate) const fn look(self) -> (Shape, Tone) {
        match self {
            Self::Agent(mark) => (shape(&mark), tone(&mark)),
            Self::Git(git) => match git {
                Git::Branch => (Shape::Branch, Tone::Idle),
                Git::Draft => (Shape::PullRequestDraft, Tone::Idle),
                Git::Open => (Shape::PullRequest, Tone::Idle),
                Git::Checking => (Shape::PullRequest, Tone::Needs),
                Git::Failing => (Shape::Failed, Tone::Failed),
                Git::Conflicting => (Shape::Conflict, Tone::Failed),
                Git::Ready => (Shape::PullRequestReady, Tone::Finished),
                Git::Merged => (Shape::Merged, Tone::Merged),
                Git::Closed => (Shape::PullRequestClosed, Tone::Idle),
                Git::Done => (Shape::Finished, Tone::Idle),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_core::activity::{Mark, NeedsYou};
    use ensemblr_core::review::pr::PrPill;
    use ensemblr_core::timeline::TurnFailure;
    use ensemblr_core::workspace::Lifecycle;

    use super::{Git, Shape, Tone, WorkspaceMark, workspace_mark};

    const LIVE: Lifecycle = Lifecycle::Live;

    #[test]
    fn needs_you_then_working_then_a_failed_turn_then_the_git_state() {
        let ready = Some(PrPill::Ready);
        let needs = Mark::NeedsYou {
            why: NeedsYou::Approval,
        };
        let failed = Mark::Failed {
            failure: TurnFailure::Other,
        };
        for agent in [needs, Mark::Working, failed] {
            assert_eq!(
                workspace_mark(agent, ready, LIVE),
                WorkspaceMark::Agent(agent)
            );
        }
        for rest in [Mark::Idle, Mark::Finished] {
            assert_eq!(
                workspace_mark(rest, ready, LIVE),
                WorkspaceMark::Git(Git::Ready)
            );
        }
    }

    #[test]
    fn each_git_state_takes_the_pr_bands_colour() {
        let cases = [
            (None, LIVE, Shape::Branch, Tone::Idle),
            (
                Some(PrPill::Draft),
                LIVE,
                Shape::PullRequestDraft,
                Tone::Idle,
            ),
            (Some(PrPill::Open), LIVE, Shape::PullRequest, Tone::Idle),
            (
                Some(PrPill::Checking),
                LIVE,
                Shape::PullRequest,
                Tone::Needs,
            ),
            (Some(PrPill::Failing), LIVE, Shape::Failed, Tone::Failed),
            (
                Some(PrPill::Conflicting),
                LIVE,
                Shape::Conflict,
                Tone::Failed,
            ),
            (
                Some(PrPill::Ready),
                LIVE,
                Shape::PullRequestReady,
                Tone::Finished,
            ),
            (Some(PrPill::Merged), LIVE, Shape::Merged, Tone::Merged),
            (
                Some(PrPill::Closed),
                LIVE,
                Shape::PullRequestClosed,
                Tone::Idle,
            ),
            (None, Lifecycle::Archived, Shape::Finished, Tone::Idle),
            (
                Some(PrPill::Merged),
                Lifecycle::Archived,
                Shape::Merged,
                Tone::Merged,
            ),
        ];
        for (pr, lifecycle, shape, tone) in cases {
            assert_eq!(
                workspace_mark(Mark::Idle, pr, lifecycle).look(),
                (shape, tone),
                "{pr:?} {lifecycle:?}"
            );
        }
    }
}
