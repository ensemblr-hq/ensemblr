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
pub(crate) mod closing;
pub(crate) mod dialogs;
pub(crate) mod panel;
pub(crate) mod said;
pub(crate) mod surface;

use ensemblr_client::{MergeRefusal, PushRejection, ReviewFailure};
use ensemblr_core::PathProblem;
use ensemblr_core::forge::Forge;
use ensemblr_lang::Msg;

use crate::command::review::{ReviewCommand, ReviewReason};
use crate::strings::forge::forge_arg;
use crate::strings::{msg, tr, tr_with};

/// Why a review command is disabled.
pub(crate) fn reason(reason: ReviewReason) -> &'static str {
    match reason {
        ReviewReason::NoPullRequest => tr("review-reason-no-pull-request"),
        ReviewReason::PullRequestOpen => tr("review-reason-pull-request-open"),
        ReviewReason::NotDraft => tr("review-reason-not-draft"),
        ReviewReason::Draft => tr("review-reason-draft"),
        ReviewReason::NotOpen => tr("review-reason-not-open"),
        ReviewReason::NoFailingChecks => tr("review-reason-no-failing-checks"),
        ReviewReason::NoChanges => tr("review-reason-no-changes"),
    }
}

/// Bytes in the units a file's size reads in: `812 B`, `14.2 KB`, `3.1 MB`.
pub(crate) fn size(bytes: u64) -> String {
    const KB: f64 = 1024.;
    #[expect(clippy::cast_precision_loss, reason = "a size shown to one decimal")]
    let value = bytes as f64;
    if value < KB {
        tr_with("review-size-bytes", &[("value", bytes.into())])
    } else if value < KB * KB {
        tr_with(
            "review-size-kilobytes",
            &[("value", ensemblr_lang::decimal(value / KB, 1).into())],
        )
    } else {
        tr_with(
            "review-size-megabytes",
            &[("value", ensemblr_lang::decimal(value / KB / KB, 1).into())],
        )
    }
}

/// How long ago `then` was, at `now` (both milliseconds since the Unix
/// epoch): "just now", "4 min ago", "2 h ago", "3 days ago".
pub(crate) fn ago(then: i64, now: i64) -> String {
    let minutes = (now - then).max(0) / 60_000;
    match minutes {
        0 => tr("review-ago-just-now").to_owned(),
        1..60 => tr_with("review-ago-minutes", &[("count", minutes.into())]),
        60..1440 => tr_with("review-ago-hours", &[("count", (minutes / 60).into())]),
        1440..2880 => tr("review-ago-yesterday").to_owned(),
        _ => tr_with("review-ago-days", &[("count", (minutes / 1440).into())]),
    }
}

/// File's submenu of pull request actions.
pub(crate) const MENU_PULL_REQUEST: Msg = msg("review-menu-pull-request");

/// File's submenu of Changes actions.
pub(crate) const MENU_CHANGES: Msg = msg("review-menu-changes");

/// What each command is called. A test holds that every command has its
/// words here.
const LABELS: [(ReviewCommand, Msg); 43] = [
    (ReviewCommand::SearchFiles, msg("review-label-search-files")),
    (
        ReviewCommand::KeepPreviewTabOpen,
        msg("review-label-keep-preview-tab-open"),
    ),
    (ReviewCommand::PushBranch, msg("review-label-push-branch")),
    (
        ReviewCommand::CommitAndPush,
        msg("review-label-commit-and-push"),
    ),
    (
        ReviewCommand::CreateOrUpdatePr,
        msg("review-label-create-or-update-pr"),
    ),
    (
        ReviewCommand::CreateDraftPr,
        msg("review-label-create-draft-pr"),
    ),
    (
        ReviewCommand::CreatePrManually,
        msg("review-label-create-pr-manually"),
    ),
    (
        ReviewCommand::MarkPrReady,
        msg("review-label-mark-pr-ready"),
    ),
    (ReviewCommand::MergePr, msg("review-label-merge-pr")),
    (
        ReviewCommand::ResolveConflicts,
        msg("review-label-resolve-conflicts"),
    ),
    (ReviewCommand::FixErrors, msg("review-label-fix-errors")),
    (
        ReviewCommand::ReviewChanges,
        msg("review-label-review-changes"),
    ),
    (
        ReviewCommand::RefreshChecks,
        msg("review-label-refresh-checks"),
    ),
    (
        ReviewCommand::DiscardAllUncommitted,
        msg("review-label-discard-all-uncommitted"),
    ),
    (
        ReviewCommand::AddAllCommentsToChat,
        msg("review-label-add-all-comments-to-chat"),
    ),
    (ReviewCommand::ShowAgents, msg("review-label-show-agents")),
    (
        ReviewCommand::ShowAllFiles,
        msg("review-label-show-all-files"),
    ),
    (ReviewCommand::ShowChanges, msg("review-label-show-changes")),
    (ReviewCommand::ShowChecks, msg("review-label-show-checks")),
    (
        ReviewCommand::ShowUncommitted,
        msg("review-label-show-uncommitted"),
    ),
    (ReviewCommand::ToggleSplit, msg("review-label-toggle-split")),
    (ReviewCommand::ToggleWrap, msg("review-label-toggle-wrap")),
    (
        ReviewCommand::ToggleHiddenChars,
        msg("review-label-toggle-hidden-chars"),
    ),
    (
        ReviewCommand::ToggleFileMode,
        msg("review-label-toggle-file-mode"),
    ),
    (
        ReviewCommand::ToggleMarkdownSource,
        msg("review-label-toggle-markdown-source"),
    ),
    (
        ReviewCommand::ToggleViewed,
        msg("review-label-toggle-viewed"),
    ),
    (ReviewCommand::NextChange, msg("review-label-next-change")),
    (
        ReviewCommand::PreviousChange,
        msg("review-label-previous-change"),
    ),
    (ReviewCommand::NextFile, msg("review-label-next-file")),
    (
        ReviewCommand::PreviousFile,
        msg("review-label-previous-file"),
    ),
    (ReviewCommand::AddComment, msg("review-label-add-comment")),
    (
        ReviewCommand::SubmitComment,
        msg("review-label-submit-comment"),
    ),
    (ReviewCommand::OpenDiff, msg("review-label-open-diff")),
    (ReviewCommand::OpenFile, msg("review-label-open-file")),
    (
        ReviewCommand::AttachToChat,
        msg("review-label-attach-to-chat"),
    ),
    (
        ReviewCommand::AttachDiffToChat,
        msg("review-label-attach-diff-to-chat"),
    ),
    (ReviewCommand::DiscardFile, msg("review-label-discard-file")),
    (ReviewCommand::CopyPath, msg("review-label-copy-path")),
    (
        ReviewCommand::AddCommentToChat,
        msg("review-label-add-comment-to-chat"),
    ),
    (
        ReviewCommand::ResolveComment,
        msg("review-label-resolve-comment"),
    ),
    (
        ReviewCommand::ReplyToComment,
        msg("review-label-reply-to-comment"),
    ),
    (
        ReviewCommand::DeleteComment,
        msg("review-label-delete-comment"),
    ),
    (
        ReviewCommand::OpenOnGithub,
        msg("review-label-open-on-forge"),
    ),
];

/// What Open on the forge is called in a thread's menu and the palette: the
/// words its button uses where `forge` is known, the neutral label where not.
pub(crate) fn open_on(forge: Option<Forge>) -> String {
    forge.map_or_else(
        || label(ReviewCommand::OpenOnGithub).to_owned(),
        |forge| surface::on_forge(Some(forge)),
    )
}

/// What `command` is called in every menu.
pub(crate) fn label(command: ReviewCommand) -> &'static str {
    LABELS
        .iter()
        .find(|(listed, _)| *listed == command)
        .map_or("", |(_, label)| label.get())
}

/// Mark Viewed's item on a file already viewed.
pub(crate) const MARK_NOT_VIEWED: Msg = msg("review-mark-not-viewed");

/// Keep Preview Tab Open's item in a row's menu, which opens that row.
pub(crate) const KEEP_OPEN: Msg = msg("review-keep-open");

/// What a review failure says, in a toast, where the forge isn't known:
/// a GitLab code still names GitLab, the rest say pull request.
pub(crate) fn failure(failure: &ReviewFailure) -> String {
    failure_on(failure, None)
}

/// What a review failure says, in a toast, in the words of `forge`, the
/// Project's forge when the caller knows it.
pub(crate) fn failure_on(failure: &ReviewFailure, forge: Option<Forge>) -> String {
    match failure {
        ReviewFailure::InvalidPath { problem } => tr_with(
            "review-failure-invalid-path",
            &[("why", path(*problem).into())],
        ),
        ReviewFailure::NotAFile { path } => tr_with(
            "review-failure-not-a-file",
            &[("path", path.as_str().into())],
        ),
        ReviewFailure::NotADirectory { path } => tr_with(
            "review-failure-not-a-directory",
            &[("path", path.as_str().into())],
        ),
        ReviewFailure::FileUnreadable { path } => tr_with(
            "review-failure-file-unreadable",
            &[("path", path.as_str().into())],
        ),
        ReviewFailure::TextGone { .. } => tr("review-failure-text-gone").to_owned(),
        ReviewFailure::UnknownCommit { .. } => tr("review-failure-unknown-commit").to_owned(),
        ReviewFailure::UnknownComment { .. } => tr("review-failure-unknown-comment").to_owned(),
        ReviewFailure::UnknownTodo { .. } => tr("review-failure-unknown-todo").to_owned(),
        ReviewFailure::EmptyBody => tr("review-failure-empty-body").to_owned(),
        ReviewFailure::BodyTooLong { max } => {
            tr_with("review-failure-body-too-long", &[("max", (*max).into())])
        }
        ReviewFailure::TooManyComments { max } => tr_with(
            "review-failure-too-many-comments",
            &[("max", (*max).into())],
        ),
        ReviewFailure::LineOutOfRange { .. } => tr("review-failure-line-out-of-range").to_owned(),
        ReviewFailure::DiscardStale => tr("review-failure-discard-stale").to_owned(),
        ReviewFailure::NotGithub
        | ReviewFailure::GhNotAuthenticated
        | ReviewFailure::GhRateLimited { .. }
        | ReviewFailure::GlabUnavailable
        | ReviewFailure::GlabNotAuthenticated { .. }
        | ReviewFailure::GlabRateLimited { .. }
        | ReviewFailure::GlabFailed { .. }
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
        | ReviewFailure::Gh { .. } => remote(failure, forge),
    }
}

/// The command that signs GitHub's CLI in, shown in the command chip
/// wherever gh isn't signed in.
pub(crate) const GH_SIGN_IN: Msg = msg("review-gh-sign-in");

/// The command that signs GitLab's CLI in to `host`, shown in the command
/// chip wherever glab isn't signed in; without a host, the plain one.
pub(crate) fn glab_sign_in(host: Option<&str>) -> String {
    match host {
        Some(host) => tr_with("review-glab-sign-in", &[("host", host.into())]),
        None => tr("review-glab-sign-in-any").to_owned(),
    }
}

/// The forge a failure's own code names, else `forge`.
const fn named_forge(failure: &ReviewFailure, forge: Option<Forge>) -> Option<Forge> {
    match failure {
        ReviewFailure::GhNotAuthenticated
        | ReviewFailure::GhRateLimited { .. }
        | ReviewFailure::Gh { .. } => Some(Forge::Github),
        ReviewFailure::GlabUnavailable
        | ReviewFailure::GlabNotAuthenticated { .. }
        | ReviewFailure::GlabRateLimited { .. }
        | ReviewFailure::GlabFailed { .. } => Some(Forge::Gitlab),
        _ => forge,
    }
}

/// [`failure_on`]'s words for the forge's, git's and the pull request's
/// codes, split off so neither match grows past rust-doctor's complexity
/// limit.
fn remote(failure: &ReviewFailure, forge: Option<Forge>) -> String {
    let forge = named_forge(failure, forge);
    sign_in(failure, forge)
        .or_else(|| pull_request(failure, forge))
        .or_else(|| push(failure))
        .unwrap_or_else(|| failure_on(failure, forge))
}

/// Words for a forge's sign-in, rate limit and CLI failures.
///
/// `failure` is the failure to word; `forge` is the forge it happened on.
/// Returns its sentence, or `None` when it is not one of these.
fn sign_in(failure: &ReviewFailure, forge: Option<Forge>) -> Option<String> {
    let on = &[forge_arg(forge)];
    Some(match failure {
        ReviewFailure::NotGithub => tr("review-failure-not-github").to_owned(),
        ReviewFailure::GhNotAuthenticated => tr_with(
            "review-failure-gh-not-authenticated",
            &[forge_arg(forge), ("host", "".into())],
        ),
        ReviewFailure::GlabNotAuthenticated { host } => tr_with(
            "review-failure-gh-not-authenticated",
            &[forge_arg(forge), ("host", host.as_str().into())],
        ),
        ReviewFailure::GhRateLimited { .. } | ReviewFailure::GlabRateLimited { .. } => {
            tr_with("review-failure-gh-rate-limited", on)
        }
        ReviewFailure::GlabUnavailable => tr("review-failure-glab-unavailable").to_owned(),
        ReviewFailure::GlabFailed { .. } => tr("review-failure-glab").to_owned(),
        ReviewFailure::Git { .. } => tr("review-failure-git").to_owned(),
        ReviewFailure::Gh { .. } => tr("review-failure-gh").to_owned(),
        _ => return None,
    })
}

/// Words for the pull request's state and its merge.
///
/// `failure` is the failure to word; `forge` is the forge it happened on.
/// Returns its sentence, or `None` when it is not one of these.
fn pull_request(failure: &ReviewFailure, forge: Option<Forge>) -> Option<String> {
    let on = &[forge_arg(forge)];
    Some(match failure {
        ReviewFailure::NoPullRequest => tr_with("review-failure-no-pull-request", on),
        ReviewFailure::PullRequestIsDraft => tr_with("review-failure-pull-request-is-draft", on),
        ReviewFailure::PullRequestNotOpen { .. } => {
            tr_with("review-failure-pull-request-not-open", on)
        }
        ReviewFailure::HeadMoved { .. } => tr("review-failure-head-moved").to_owned(),
        ReviewFailure::ChecksBlockMerge { .. } => tr_with("review-failure-checks-block-merge", on),
        ReviewFailure::MergeConflicts => tr_with("review-failure-merge-conflicts", on),
        ReviewFailure::MergeRefused { reason } => merge_refused(*reason, forge),
        _ => return None,
    })
}

/// Words for a push that has nowhere to go or was refused.
///
/// `failure` is the failure to word. Returns its sentence, or `None` when it
/// is not a push failure.
fn push(failure: &ReviewFailure) -> Option<String> {
    Some(match failure {
        ReviewFailure::NoUpstream => tr("review-failure-no-upstream").to_owned(),
        ReviewFailure::PushRejected { reason } => push_rejected(*reason).to_owned(),
        ReviewFailure::NothingToPush => tr("review-failure-nothing-to-push").to_owned(),
        _ => return None,
    })
}

/// Why a path was refused.
fn path(problem: PathProblem) -> &'static str {
    match problem {
        PathProblem::Empty => tr("review-path-empty"),
        PathProblem::Absolute => tr("review-path-absolute"),
        PathProblem::Relative => tr("review-path-relative"),
        PathProblem::GitDir => tr("review-path-git-dir"),
        PathProblem::Dash => tr("review-path-dash"),
        PathProblem::Character => tr("review-path-character"),
        PathProblem::TooLong => tr("review-path-too-long"),
    }
}

/// Why the forge refused a merge.
fn merge_refused(reason: MergeRefusal, forge: Option<Forge>) -> String {
    match reason {
        MergeRefusal::Policy => tr_with("review-merge-refused-policy", &[forge_arg(forge)]),
        MergeRefusal::Permissions => {
            tr_with("review-merge-refused-permissions", &[forge_arg(forge)])
        }
        MergeRefusal::Queue => tr_with("review-merge-refused-queue", &[forge_arg(forge)]),
        MergeRefusal::Other => tr_with("review-merge-refused-other", &[forge_arg(forge)]),
    }
}

/// Why the remote refused a push.
fn push_rejected(reason: PushRejection) -> &'static str {
    match reason {
        PushRejection::NonFastForward => tr("review-push-rejected-non-fast-forward"),
        PushRejection::Hook => tr("review-push-rejected-hook"),
        PushRejection::Auth => tr("review-push-rejected-auth"),
        PushRejection::Protected => tr("review-push-rejected-protected"),
        PushRejection::Other => tr("review-push-rejected-other"),
    }
}
