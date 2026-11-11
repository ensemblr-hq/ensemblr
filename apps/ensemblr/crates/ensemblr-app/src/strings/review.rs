//! Phase 10's words (Builder C): its commands' labels, its submenus, why a
//! command is disabled, and what each review failure code says (ADR
//! 0115). One arm per code, so a new code doesn't compile until it has its
//! words. The views' own words are in the submodules:
//!
//! - `panel`: the right panel's tabs, All files, Changes and ⌘P;
//! - `agents`: the Agents tab;
//! - `checks`: the Checks tab and the pull request;
//! - `surface`: the code surface, its threads and the conflict view;
//! - `dialogs`: the merge and discard dialogs and what a merge did;
//! - `said`: the toasts an action leaves.

pub(crate) mod agents;
pub(crate) mod checks;
pub(crate) mod dialogs;
pub(crate) mod panel;
pub(crate) mod said;
pub(crate) mod surface;

use ensemblr_client::{MergeRefusal, PushRejection, ReviewFailure};
use ensemblr_core::PathProblem;

use crate::command::review::{ReviewCommand, ReviewReason};

/// Why a review command is disabled.
pub(crate) const fn reason(reason: ReviewReason) -> &'static str {
    match reason {
        ReviewReason::NoPullRequest => "This branch has no pull request yet.",
        ReviewReason::PullRequestOpen => "The branch has an open pull request already.",
        ReviewReason::NotDraft => "The pull request isn't a draft.",
        ReviewReason::Draft => "The pull request is a draft. Mark it ready first.",
        ReviewReason::NotOpen => "The pull request is merged or closed.",
        ReviewReason::NoFailingChecks => "No check is failing.",
        ReviewReason::NoChanges => "This Workspace has no changes.",
    }
}

/// Bytes in the units a file's size reads in: `812 B`, `14.2 KB`, `3.1 MB`.
pub(crate) fn size(bytes: u64) -> String {
    const KB: f64 = 1024.;
    #[expect(clippy::cast_precision_loss, reason = "a size shown to one decimal")]
    let value = bytes as f64;
    if value < KB {
        format!("{bytes} B")
    } else if value < KB * KB {
        format!("{:.1} KB", value / KB)
    } else {
        format!("{:.1} MB", value / KB / KB)
    }
}

/// How long ago `then` was, at `now` (both milliseconds since the Unix
/// epoch): "just now", "4 min ago", "2 h ago", "3 days ago".
pub(crate) fn ago(then: i64, now: i64) -> String {
    let minutes = (now - then).max(0) / 60_000;
    match minutes {
        0 => "just now".to_owned(),
        1..60 => format!("{minutes} min ago"),
        60..1440 => format!("{} h ago", minutes / 60),
        1440..2880 => "yesterday".to_owned(),
        _ => format!("{} days ago", minutes / 1440),
    }
}

/// File's submenu of pull request actions.
pub(crate) const MENU_PULL_REQUEST: &str = "Pull Request";

/// File's submenu of Changes actions.
pub(crate) const MENU_CHANGES: &str = "Changes";

/// What each command is called. A test holds that every command has its
/// words here.
const LABELS: [(ReviewCommand, &str); 41] = [
    (ReviewCommand::SearchFiles, "Go to File…"),
    (ReviewCommand::KeepPreviewTabOpen, "Keep Preview Tab Open"),
    (ReviewCommand::PushBranch, "Push Branch"),
    (ReviewCommand::CommitAndPush, "Commit and Push"),
    (
        ReviewCommand::CreateOrUpdatePr,
        "Create or Update Pull Request…",
    ),
    (ReviewCommand::CreateDraftPr, "Create Draft Pull Request…"),
    (
        ReviewCommand::CreatePrManually,
        "Create Pull Request on GitHub",
    ),
    (ReviewCommand::MarkPrReady, "Mark Ready for Review"),
    (ReviewCommand::MergePr, "Merge…"),
    (ReviewCommand::ResolveConflicts, "Resolve Conflicts"),
    (ReviewCommand::FixErrors, "Fix Failing Checks"),
    (ReviewCommand::ReviewChanges, "Review Changes"),
    (ReviewCommand::RefreshChecks, "Refresh Checks"),
    (
        ReviewCommand::DiscardAllUncommitted,
        "Discard All Uncommitted Changes…",
    ),
    (
        ReviewCommand::AddAllCommentsToChat,
        "Add All Comments to Chat",
    ),
    (ReviewCommand::ShowAgents, "Agents"),
    (ReviewCommand::ShowAllFiles, "All Files"),
    (ReviewCommand::ShowChanges, "Changes"),
    (ReviewCommand::ShowChecks, "Checks"),
    (ReviewCommand::ShowUncommitted, "Uncommitted Changes"),
    (ReviewCommand::ToggleSplit, "Split Diff"),
    (ReviewCommand::ToggleWrap, "Wrap Lines"),
    (ReviewCommand::ToggleHiddenChars, "Show Hidden Characters"),
    (ReviewCommand::ToggleFileMode, "Show Whole File"),
    (ReviewCommand::ToggleMarkdownSource, "Show Markdown Source"),
    (ReviewCommand::ToggleViewed, "Mark Viewed"),
    (ReviewCommand::NextChange, "Next Change"),
    (ReviewCommand::PreviousChange, "Previous Change"),
    (ReviewCommand::AddComment, "Add Comment"),
    (ReviewCommand::SubmitComment, "Post Comment"),
    (ReviewCommand::OpenDiff, "Open Diff"),
    (ReviewCommand::OpenFile, "Open File"),
    (ReviewCommand::AttachToChat, "Attach to Chat"),
    (ReviewCommand::AttachDiffToChat, "Attach Diff to Chat"),
    (ReviewCommand::DiscardFile, "Discard Changes…"),
    (ReviewCommand::CopyPath, "Copy Path"),
    (ReviewCommand::AddCommentToChat, "Add to Chat"),
    (ReviewCommand::ResolveComment, "Resolve"),
    (ReviewCommand::ReplyToComment, "Reply"),
    (ReviewCommand::DeleteComment, "Delete Comment"),
    (ReviewCommand::OpenOnGithub, "Open on GitHub"),
];

/// What `command` is called in every menu.
pub(crate) fn label(command: ReviewCommand) -> &'static str {
    LABELS
        .iter()
        .find(|(listed, _)| *listed == command)
        .map_or("", |(_, label)| label)
}

/// Mark Viewed's item on a file already viewed.
pub(crate) const MARK_NOT_VIEWED: &str = "Mark Not Viewed";

/// Keep Preview Tab Open's item in a row's menu, which opens that row.
pub(crate) const KEEP_OPEN: &str = "Keep Open";

/// What a review failure says, in a toast.
pub(crate) fn failure(failure: &ReviewFailure) -> String {
    match failure {
        ReviewFailure::InvalidPath { problem } => {
            format!("That path won't do: {}.", path(*problem))
        }
        ReviewFailure::NotAFile { path } => format!("{path} isn't a file."),
        ReviewFailure::NotADirectory { path } => format!("{path} isn't a folder."),
        ReviewFailure::FileUnreadable { path } => format!("Ensemblr couldn't read {path}."),
        ReviewFailure::TextGone { .. } => "That file changed. Open it again.".to_owned(),
        ReviewFailure::UnknownCommit { .. } => "That commit isn't on this branch.".to_owned(),
        ReviewFailure::UnknownComment { .. } => "That comment is gone.".to_owned(),
        ReviewFailure::UnknownTodo { .. } => "That todo is gone.".to_owned(),
        ReviewFailure::EmptyBody => "Write something first.".to_owned(),
        ReviewFailure::BodyTooLong { max } => format!("Keep it under {max} characters."),
        ReviewFailure::TooManyComments { max } => format!("Add at most {max} comments at once."),
        ReviewFailure::LineOutOfRange { .. } => "That line isn't in the file any more.".to_owned(),
        ReviewFailure::DiscardStale => {
            "The files changed since you looked. Check what will be discarded again.".to_owned()
        }
        ReviewFailure::NotGithub
        | ReviewFailure::GhNotAuthenticated
        | ReviewFailure::GhRateLimited { .. }
        | ReviewFailure::NoPullRequest
        | ReviewFailure::PullRequestIsDraft
        | ReviewFailure::PullRequestNotOpen { .. }
        | ReviewFailure::HeadMoved { .. }
        | ReviewFailure::ChecksBlockMerge { .. }
        | ReviewFailure::MergeConflicts
        | ReviewFailure::MergeRefused { .. }
        | ReviewFailure::NoUpstream
        | ReviewFailure::PushRejected { .. }
        | ReviewFailure::NothingToPush
        | ReviewFailure::Git { .. }
        | ReviewFailure::Gh { .. } => remote(failure),
    }
}

/// The command that signs GitHub's CLI in, shown in the command chip
/// wherever gh isn't signed in.
pub(crate) const GH_SIGN_IN: &str = "gh auth login";

/// [`failure`]'s words for GitHub's, git's and the pull request's codes,
/// split off so neither match grows past rust-doctor's complexity limit.
fn remote(failure: &ReviewFailure) -> String {
    match failure {
        ReviewFailure::NotGithub => "This repository isn't on GitHub.".to_owned(),
        ReviewFailure::GhNotAuthenticated => {
            "GitHub's CLI isn't signed in. Run this in a terminal, then try again.".to_owned()
        }
        ReviewFailure::GhRateLimited { .. } => {
            "GitHub is limiting requests. Ensemblr will try again shortly.".to_owned()
        }
        ReviewFailure::NoPullRequest => "This branch has no pull request yet.".to_owned(),
        ReviewFailure::PullRequestIsDraft => {
            "The pull request is a draft. Mark it ready first.".to_owned()
        }
        ReviewFailure::PullRequestNotOpen { .. } => "The pull request isn't open.".to_owned(),
        ReviewFailure::HeadMoved { .. } => {
            "New commits arrived since the summary, so nothing was merged. Look again.".to_owned()
        }
        ReviewFailure::ChecksBlockMerge { .. } => {
            "Checks are failing or still running. Merge anyway only if you mean to.".to_owned()
        }
        ReviewFailure::MergeConflicts => {
            "The pull request conflicts with its base. Resolve the conflicts first.".to_owned()
        }
        ReviewFailure::MergeRefused { reason } => merge_refused(*reason).to_owned(),
        ReviewFailure::NoUpstream => {
            "The branch has no upstream. Turn on setting it when pushing, or set one.".to_owned()
        }
        ReviewFailure::PushRejected { reason } => push_rejected(*reason).to_owned(),
        ReviewFailure::NothingToPush => "There's nothing new to push.".to_owned(),
        ReviewFailure::Git { .. } => "Git failed. Ensemblr's log says why.".to_owned(),
        ReviewFailure::Gh { .. } => "GitHub's CLI failed. Ensemblr's log says why.".to_owned(),
        ReviewFailure::InvalidPath { .. }
        | ReviewFailure::NotAFile { .. }
        | ReviewFailure::NotADirectory { .. }
        | ReviewFailure::FileUnreadable { .. }
        | ReviewFailure::TextGone { .. }
        | ReviewFailure::UnknownCommit { .. }
        | ReviewFailure::UnknownComment { .. }
        | ReviewFailure::UnknownTodo { .. }
        | ReviewFailure::EmptyBody
        | ReviewFailure::BodyTooLong { .. }
        | ReviewFailure::TooManyComments { .. }
        | ReviewFailure::LineOutOfRange { .. }
        | ReviewFailure::DiscardStale => self::failure(failure),
    }
}

/// Why a path was refused.
const fn path(problem: PathProblem) -> &'static str {
    match problem {
        PathProblem::Empty => "it's empty",
        PathProblem::Absolute => "it starts at the root",
        PathProblem::Relative => "it has . or .. in it",
        PathProblem::GitDir => "it reaches into .git",
        PathProblem::Dash => "a part of it starts with -",
        PathProblem::Character => "it has a backslash or a NUL in it",
        PathProblem::TooLong => "it's too long",
    }
}

/// Why GitHub refused a merge.
const fn merge_refused(reason: MergeRefusal) -> &'static str {
    match reason {
        MergeRefusal::Policy => "GitHub's branch rules refused the merge.",
        MergeRefusal::Permissions => "Your GitHub account can't merge this pull request.",
        MergeRefusal::Queue => "The merge queue refused the pull request.",
        MergeRefusal::Other => "GitHub refused the merge. Ensemblr's log says why.",
    }
}

/// Why the remote refused a push.
const fn push_rejected(reason: PushRejection) -> &'static str {
    match reason {
        PushRejection::NonFastForward => {
            "The remote has commits this branch hasn't. Pull or rebase first."
        }
        PushRejection::Hook => "A hook on the remote refused the push.",
        PushRejection::Auth => "The remote didn't accept your credentials.",
        PushRejection::Protected => "The branch is protected on the remote.",
        PushRejection::Other => "The remote refused the push. Ensemblr's log says why.",
    }
}
