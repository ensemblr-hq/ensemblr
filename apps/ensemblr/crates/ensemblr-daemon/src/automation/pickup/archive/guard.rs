//! The guards that keep a Workspace its pickup is done with (ADR 0283), each
//! named as the daemon log says it (ADR 0330).

use std::fmt;

/// What keeps a Workspace none of whose issues is marked any more.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(in crate::automation) enum Guard {
    /// Another block made an earlier Workspace for one of its issues.
    EarlierWorkspace,
    /// Its block may not run here now.
    BlockOff,
    /// An archive of it failed once begun.
    ArchiveFailed,
    /// It isn't live and ready.
    NotReady,
    /// The user restored it.
    ArchivedBefore,
    /// It is pinned.
    Pinned,
    /// It has a live Child worktree.
    ChildWorktree,
    /// It holds a chat outside the pickup's own tree.
    OtherChat,
    /// A plan waits for the user.
    OpenPlan,
    /// A Move holds it.
    Moving,
    /// An app's window shows it, on this Machine or another.
    OpenInAnApp,
    /// A terminal runs a program or has a line just typed.
    Terminal,
    /// A pull or merge request was recorded for it.
    ReviewRequest,
    /// A Session of it can't be read.
    SessionUnknown,
    /// A turn or a review runs, or is about to.
    Turn,
    /// A Continue at reset is armed.
    ContinueAtReset,
    /// A message waits in a queue.
    Queued,
    /// Background work runs, or may.
    Background,
    /// A goal is unfinished.
    Goal,
    /// A script or a compute-queue job runs or waits.
    ScriptOrJob,
    /// The pickup's Session has no answer as its last step.
    Unanswered,
    /// A Session's last step is a Steer.
    SteerUnanswered,
    /// A message started another turn in one of its Sessions.
    PromptedAgain,
    /// The worktree is on another branch, or on none.
    OtherBranch,
    /// The branch has commits the Base branch lacks.
    Commits,
    /// Files are uncommitted or untracked.
    Changes,
    /// Its worktree or its records can't be read.
    Unreadable,
    /// The daemon is about to stop or update.
    Stopping,
}

impl Guard {
    /// This guard as an error when it `applies`, for a check to stop at.
    ///
    /// # Errors
    ///
    /// The guard itself, when it `applies`.
    pub(super) const fn keeps_if(self, applies: bool) -> Result<(), Self> {
        if applies { Err(self) } else { Ok(()) }
    }
}

impl fmt::Display for Guard {
    /// Writes to `formatter` why the Workspace stays, for the log.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::EarlierWorkspace => {
                "another pickup made an earlier Workspace for one of its issues"
            }
            Self::BlockOff => "its pickup is off, changed or may not run on this Machine now",
            Self::ArchiveFailed => "an archive of it failed since the daemon started",
            Self::NotReady => "it isn't live and ready",
            Self::ArchivedBefore => "it was restored from the archive",
            Self::Pinned => "it is pinned",
            Self::ChildWorktree => "it has a live Child worktree",
            Self::OtherChat => "it holds a chat the pickup didn't start",
            Self::OpenPlan => "a plan in it is open",
            Self::Moving => "a Move holds it",
            Self::OpenInAnApp => "a window shows it",
            Self::Terminal => "a terminal in it runs a program or has a line just typed",
            Self::ReviewRequest => "a pull or merge request was recorded for it",
            Self::SessionUnknown => "a Session in it can't be read",
            Self::Turn => "a turn or a review in it runs",
            Self::ContinueAtReset => "a Session in it continues once its limit resets",
            Self::Queued => "a message in it is queued",
            Self::Background => "background work in it runs, or may",
            Self::Goal => "a goal in it is unfinished",
            Self::ScriptOrJob => "a script or a queue job in it runs or waits",
            Self::Unanswered => "its Session didn't end with an answer",
            Self::SteerUnanswered => "a message sent into a turn of it got no answer",
            Self::PromptedAgain => "a message started another turn in it",
            Self::OtherBranch => "its worktree isn't on its own branch",
            Self::Commits => "its branch has commits the Base branch lacks",
            Self::Changes => "it has uncommitted or untracked files",
            Self::Unreadable => "its worktree or its records can't be read",
            Self::Stopping => "the daemon is about to update or stop",
        })
    }
}
