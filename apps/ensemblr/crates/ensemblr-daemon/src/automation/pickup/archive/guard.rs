//! The guards that keep a Workspace its pickup is done with (ADR 0283), each
//! named as the daemon log says it (ADR 0331).

/// What keeps a Workspace none of whose issues is marked any more.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, thiserror::Error)]
pub(in crate::automation) enum Guard {
    #[error("another pickup made an earlier Workspace for one of its issues")]
    EarlierWorkspace,
    #[error("its pickup is off, changed or may not run on this Machine now")]
    BlockOff,
    #[error("an archive of it failed since the daemon started")]
    ArchiveFailed,
    #[error("it isn't live and ready")]
    NotReady,
    #[error("it was restored from the archive")]
    ArchivedBefore,
    #[error("it is pinned")]
    Pinned,
    #[error("it has a live Child worktree")]
    ChildWorktree,
    #[error("it holds a chat the pickup didn't start")]
    OtherChat,
    #[error("a plan in it is open")]
    OpenPlan,
    #[error("a Move holds it")]
    Moving,
    #[error("a window shows it")]
    OpenInAnApp,
    #[error("a terminal in it runs a program or has a line just typed")]
    Terminal,
    #[error("a pull or merge request was recorded for it")]
    ReviewRequest,
    #[error("a Session in it can't be read")]
    SessionUnknown,
    #[error("a turn or a review in it runs")]
    Turn,
    #[error("a Session in it continues once its limit resets")]
    ContinueAtReset,
    #[error("a message in it is queued")]
    Queued,
    #[error("background work in it runs, or may")]
    Background,
    #[error("a goal in it is unfinished")]
    Goal,
    #[error("a script or a queue job in it runs or waits")]
    ScriptOrJob,
    #[error("its Session didn't end with an answer")]
    Unanswered,
    #[error("a message sent into a turn of it got no answer")]
    SteerUnanswered,
    #[error("a message started another turn in it")]
    PromptedAgain,
    #[error("its worktree isn't on its own branch")]
    OtherBranch,
    #[error("its branch has commits the Base branch lacks")]
    Commits,
    #[error("it has uncommitted or untracked files")]
    Changes,
    #[error("its worktree or its records can't be read")]
    Unreadable,
    #[error("another operation on it is under way")]
    Busy,
    #[error("the daemon is about to update or stop")]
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
