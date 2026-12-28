//! Every `ReviewRequest`, `ReviewResponse`, `ReviewUpdate` and
//! `ReviewFailure` variant reads back as it was written, inside its shared
//! enum, under the `review` tag its name gives it (phase 10).
//!
//! The `tag` functions match without a wildcard, so a new variant doesn't
//! compile until it has an arm here; give it a sample in the list beside it.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken sample"
)]
#![expect(
    clippy::too_many_lines,
    reason = "a sample of every variant, in one list"
)]

use std::collections::BTreeSet;
use std::fmt::Debug;
use std::path::PathBuf;

use ensemblr_core::followup::Disposition;
use ensemblr_core::forge::Forge;
use ensemblr_core::review::anchor::{Anchor, Placement, Side};
use ensemblr_core::review::closing::{ClosingFate, ClosingIssue, ClosingIssues};
use ensemblr_core::review::comment::{Comment, CommentAuthor, Document};
use ensemblr_core::review::hunks::HunkSpan;
use ensemblr_core::review::merge::{
    AfterMerge, BaseSyncPlan, Blocker, GitlabMergePolicy, IssueCloseOut, LocalBaseSync,
    MergeMethod, MergeOutcome, MergePreview, ProjectMergeMethod, SquashOption,
};
use ensemblr_core::review::pr::{
    Approvals, Check, CheckState, MergeDetail, MergeStateStatus, Mergeable, PrPill, PrRef,
    PrSnapshot, PrState,
};
use ensemblr_core::review::prompts::PromptAction;
use ensemblr_core::review::todo::Todo;
use ensemblr_core::review::{
    ChangeStatus, ChangedFile, CommentId, CommitId, ContentHash, DiffSource, LineHash, Lines,
    ReplyId, TodoId,
};
use ensemblr_core::{BranchName, PathProblem, RepoPath, SessionId, WorkspaceId, WorktreeId};
use ensemblr_protocol::{
    ChangeList, ChangeTotals, ChecksView, ChecksWant, CommentView, CommitInfo, ConflictDiff,
    ConflictKind, ConflictList, DiffKey, DirEntry, DirEntryKind, DirListing, DiscardPreview,
    DiscardScope, DiscardToken, DocumentSelection, Failure, FileDiff, FileRef, GitOperation,
    GitStatusView, HunkWords, LineWords, MergeRefusal, NewComment, PushRejection, Request,
    Response, ReviewFailure, ReviewGh, ReviewGit, ReviewGlab, ReviewRequest, ReviewResponse,
    ReviewUpdate, ReviewView, SideText, TextAnswer, TextMeta, TextRef, Update,
};
use serde::Serialize;
use serde::de::DeserializeOwned;

use super::round_trip::round_trip;

fn workspace() -> WorkspaceId {
    "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d6f".parse().unwrap()
}

/// A fixed worktree id the round-trip fixtures share.
fn worktree() -> WorktreeId {
    "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d73".parse().unwrap()
}

fn session() -> SessionId {
    "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d70".parse().unwrap()
}

fn comment_id() -> CommentId {
    "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d71".parse().unwrap()
}

fn todo_id() -> TodoId {
    "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d72".parse().unwrap()
}

fn path() -> RepoPath {
    RepoPath::parse("src/lib.rs").unwrap()
}

fn hash(byte: u8) -> ContentHash {
    ContentHash::from_bytes([byte; 20])
}

fn commit() -> CommitId {
    CommitId::from_bytes([9; 20])
}

fn branch(name: &str) -> BranchName {
    BranchName::new(name).unwrap()
}

fn pr() -> PrRef {
    PrRef {
        number: 7,
        url: "https://github.com/o/r/pull/7".to_owned(),
        head: branch("feature"),
        base: branch("main"),
    }
}

fn check() -> Check {
    Check {
        name: "test".to_owned(),
        state: CheckState::Fail,
        required: Some(true),
        link: Some("https://github.com/o/r/runs/1".to_owned()),
        workflow: Some("CI".to_owned()),
    }
}

fn meta(byte: u8) -> TextMeta {
    TextMeta {
        hash: Some(hash(byte)),
        lines: 12,
        bytes: 340,
        binary: false,
        truncated: false,
    }
}

fn file_diff() -> FileDiff {
    FileDiff {
        path: path(),
        status: ChangeStatus::Renamed {
            from: RepoPath::parse("src/old.rs").unwrap(),
        },
        key: DiffKey {
            old: Some(hash(1)),
            new: Some(hash(2)),
        },
        old: meta(1),
        new: meta(2),
        hunks: vec![HunkSpan {
            old: 3..5,
            new: 3..4,
        }],
        lines: Some(Lines {
            added: 1,
            removed: 2,
        }),
        texts: vec![SideText {
            hash: hash(2),
            text: "fn main() {}\n".to_owned(),
        }],
    }
}

fn change_list() -> ChangeList {
    ChangeList {
        source: DiffSource::Commit { commit: commit() },
        base: None,
        files: vec![ChangedFile {
            path: path(),
            status: ChangeStatus::Conflicted,
            lines: None,
            binary: true,
            old: Some(hash(1)),
            new: None,
        }],
        totals: ChangeTotals {
            files: 1,
            ..ChangeTotals::default()
        },
        viewed: vec![path()],
        operation: Some(GitOperation::Rebase),
        degraded: None,
    }
}

fn comment() -> Comment {
    Comment {
        id: comment_id(),
        path: path(),
        anchor: Anchor {
            side: Side::Old,
            line: Some(4),
            content: hash(1),
            line_hash: Some(LineHash(42)),
            before: vec![LineHash(1)],
            after: vec![LineHash(2), LineHash(3)],
            excerpt: "let x = 1;".to_owned(),
        },
        body: "Why?".to_owned(),
        author: CommentAuthor::Agent { session: session() },
        at: 1_700_000_000_000,
        replies: Vec::new(),
        resolved: None,
    }
}

fn snapshot() -> PrSnapshot {
    PrSnapshot {
        pr: pr(),
        state: PrState::Open,
        title: "Add it".to_owned(),
        body: String::new(),
        head: commit(),
        base_commit: None,
        mergeable: Mergeable::Conflicting,
        merge_state: MergeStateStatus::Dirty,
        review_decision: None,
        checks: vec![check()],
        comments: 3,
        updated_at: 1_700_000_000_000,
        merge_detail: Some(MergeDetail::ChecksMustPass),
        approvals: Some(Approvals {
            approved: false,
            left: None,
        }),
    }
}

/// Checks that every one of `samples`, made a `T` by `wrap`, reads back with
/// `field` saying `review` and the tag `tag` gives it, and that no two share a
/// tag.
fn check_all<T, U>(samples: Vec<U>, wrap: fn(U) -> T, field: &str, tag: fn(&U) -> &'static str)
where
    T: Serialize + DeserializeOwned + PartialEq + Debug,
{
    let mut tags = BTreeSet::new();
    for sample in samples {
        let name = tag(&sample);
        assert!(tags.insert(name), "two samples of {name}");
        let json = round_trip(&wrap(sample), field, "review");
        assert_eq!(json["review"], name, "{json}");
    }
}

/// The wire tag of a `ReviewRequest`, written by hand so a new variant fails to compile here.
const fn request_tag(request: &ReviewRequest) -> &'static str {
    match request {
        ReviewRequest::SubscribeChanges { .. } => "subscribe_changes",
        ReviewRequest::ListCommits { .. } => "list_commits",
        ReviewRequest::ReadFileDiff { .. } => "read_file_diff",
        ReviewRequest::ReadWords { .. } => "read_words",
        ReviewRequest::ReadText { .. } => "read_text",
        ReviewRequest::SetViewed { .. } => "set_viewed",
        ReviewRequest::PreviewDiscard { .. } => "preview_discard",
        ReviewRequest::Discard { .. } => "discard",
        ReviewRequest::ListDirectory { .. } => "list_directory",
        ReviewRequest::IgnoredPaths { .. } => "ignored_paths",
        ReviewRequest::ExistingFiles { .. } => "existing_files",
        ReviewRequest::SubscribeFiles { .. } => "subscribe_files",
        ReviewRequest::ListConflicts { .. } => "list_conflicts",
        ReviewRequest::ReadConflict { .. } => "read_conflict",
        ReviewRequest::SubscribeReview { .. } => "subscribe_review",
        ReviewRequest::AddComments { .. } => "add_comments",
        ReviewRequest::ReplyToComment { .. } => "reply_to_comment",
        rest => request_tag_rest(rest),
    }
}

/// Returns the tag of `request`, one of the `ReviewRequest` variants
/// `request_tag` leaves to this one.
const fn request_tag_rest(request: &ReviewRequest) -> &'static str {
    match request {
        ReviewRequest::SubscribeChanges { .. }
        | ReviewRequest::ListCommits { .. }
        | ReviewRequest::ReadFileDiff { .. }
        | ReviewRequest::ReadWords { .. }
        | ReviewRequest::ReadText { .. }
        | ReviewRequest::SetViewed { .. }
        | ReviewRequest::PreviewDiscard { .. }
        | ReviewRequest::Discard { .. }
        | ReviewRequest::ListDirectory { .. }
        | ReviewRequest::IgnoredPaths { .. }
        | ReviewRequest::ExistingFiles { .. }
        | ReviewRequest::SubscribeFiles { .. }
        | ReviewRequest::ListConflicts { .. }
        | ReviewRequest::ReadConflict { .. }
        | ReviewRequest::SubscribeReview { .. }
        | ReviewRequest::AddComments { .. }
        | ReviewRequest::ReplyToComment { .. } => request_tag(request),
        ReviewRequest::SetResolved { .. } => "set_resolved",
        ReviewRequest::DeleteComment { .. } => "delete_comment",
        ReviewRequest::RenderDocuments { .. } => "render_documents",
        ReviewRequest::AddTodo { .. } => "add_todo",
        ReviewRequest::SetTodoDone { .. } => "set_todo_done",
        ReviewRequest::RemoveTodo { .. } => "remove_todo",
        ReviewRequest::SubscribeChecks { .. } => "subscribe_checks",
        ReviewRequest::SetChecksWant { .. } => "set_checks_want",
        ReviewRequest::RefreshPullRequest { .. } => "refresh_pull_request",
        ReviewRequest::AppVisibility { .. } => "app_visibility",
        ReviewRequest::Push { .. } => "push",
        ReviewRequest::SendAction { .. } => "send_action",
        ReviewRequest::CompareUrl { .. } => "compare_url",
        ReviewRequest::MarkReady { .. } => "mark_ready",
        ReviewRequest::PreviewMerge { .. } => "preview_merge",
        ReviewRequest::MergePullRequest { .. } => "merge_pull_request",
    }
}

/// Returns one named further issue, of each shape a message carries.
fn further() -> ClosingIssues {
    ClosingIssues {
        issues: vec![ClosingIssue {
            name: "ENG-2".to_owned(),
            url: Some("https://linear.app/acme/issue/ENG-2".to_owned()),
            fate: ClosingFate::OutOfScope,
            reason: None,
        }],
        unnamed: 1,
    }
}

#[test]
/// The first review requests survive the wire, each with its own tag.
fn every_early_review_request_reads_back_as_it_was_written() {
    let workspace = workspace();
    check_all(
        vec![
            ReviewRequest::SubscribeChanges {
                workspace,
                source: DiffSource::AllChanges,
                worktree: Some("0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d90".parse().unwrap()),
            },
            ReviewRequest::ListCommits {
                workspace,
                limit: 50,
                worktree: None,
            },
            ReviewRequest::ReadFileDiff {
                workspace,
                source: DiffSource::Uncommitted,
                path: path(),
                have: vec![hash(1)],
                worktree: None,
            },
            ReviewRequest::ReadWords {
                workspace,
                key: DiffKey {
                    old: None,
                    new: Some(hash(2)),
                },
                hunks: 3..9,
            },
            ReviewRequest::ReadText {
                workspace,
                text: TextRef::File {
                    file: FileRef::External {
                        path: PathBuf::from("~/notes/plan.md"),
                    },
                },
                worktree: Some(worktree()),
            },
            ReviewRequest::SetViewed {
                workspace,
                path: path(),
                viewed: true,
            },
            ReviewRequest::PreviewDiscard {
                workspace,
                scope: DiscardScope::AllUncommitted,
            },
            ReviewRequest::Discard {
                workspace,
                scope: DiscardScope::Files {
                    paths: vec![path()],
                },
                token: DiscardToken("ab12".to_owned()),
            },
            ReviewRequest::ListDirectory {
                workspace,
                dir: Some(RepoPath::parse("src").unwrap()),
                offset: 500,
                limit: 500,
                worktree: Some(worktree()),
            },
            ReviewRequest::IgnoredPaths {
                workspace,
                paths: vec![RepoPath::parse(".context/plan.md").unwrap()],
                worktree: Some(worktree()),
            },
            ReviewRequest::ExistingFiles {
                workspace,
                paths: vec![path()],
                worktree: None,
            },
        ],
        Request::Review,
        "type",
        request_tag,
    );
}

#[test]
/// The later review requests survive the wire, each with its own tag.
fn every_late_review_request_reads_back_as_it_was_written() {
    let workspace = workspace();
    check_all(
        vec![
            ReviewRequest::SubscribeFiles {
                workspace,
                worktree: Some(worktree()),
            },
            ReviewRequest::ListConflicts { workspace },
            ReviewRequest::ReadConflict {
                workspace,
                path: path(),
                have: Vec::new(),
            },
            ReviewRequest::SubscribeReview { workspace },
            ReviewRequest::AddComments {
                workspace,
                comments: vec![NewComment {
                    path: path(),
                    line: None,
                    side: Side::New,
                    body: "Rename this".to_owned(),
                }],
            },
            ReviewRequest::ReplyToComment {
                workspace,
                comment: comment_id(),
                body: "Done".to_owned(),
            },
            ReviewRequest::SetResolved {
                workspace,
                comments: vec![comment_id()],
                resolved: false,
            },
            ReviewRequest::DeleteComment {
                workspace,
                comment: comment_id(),
            },
            ReviewRequest::RenderDocuments {
                workspace,
                selection: DocumentSelection::Diff {
                    source: DiffSource::AllChanges,
                    path: path(),
                },
            },
            ReviewRequest::AddTodo {
                workspace,
                text: "Changelog".to_owned(),
            },
            ReviewRequest::SetTodoDone {
                workspace,
                todo: todo_id(),
                done: true,
            },
            ReviewRequest::RemoveTodo {
                workspace,
                todo: todo_id(),
            },
            ReviewRequest::SubscribeChecks {
                workspace,
                want: ChecksWant::BAND_ONLY,
            },
            ReviewRequest::SetChecksWant {
                workspace,
                want: ChecksWant::default(),
            },
            ReviewRequest::RefreshPullRequest { workspace },
            ReviewRequest::AppVisibility {
                workspace: Some(workspace),
                active: false,
            },
            ReviewRequest::Push { workspace },
            ReviewRequest::SendAction {
                workspace,
                session: None,
                new_id: Some(session()),
                action: PromptAction::UpdatePr {
                    title: "Add it".to_owned(),
                    body: String::new(),
                    title_touched: true,
                    body_touched: false,
                },
            },
            ReviewRequest::CompareUrl { workspace },
            ReviewRequest::MarkReady { workspace },
            ReviewRequest::PreviewMerge { workspace },
            ReviewRequest::MergePullRequest {
                workspace,
                method: MergeMethod::Rebase,
                override_checks: true,
                expected_head: commit(),
            },
        ],
        Request::Review,
        "type",
        request_tag,
    );
}

#[test]
fn a_subscription_request_says_so() {
    let workspace = workspace();
    assert!(
        ReviewRequest::SubscribeChecks {
            workspace,
            want: ChecksWant::default()
        }
        .subscribes()
    );
    assert!(
        ReviewRequest::SubscribeFiles {
            workspace,
            worktree: None
        }
        .subscribes()
    );
    assert!(!ReviewRequest::Push { workspace }.subscribes());
}

/// The wire tag of a `ReviewResponse`, written by hand so a new variant fails to compile here.
const fn response_tag(response: &ReviewResponse) -> &'static str {
    match response {
        ReviewResponse::ChangesSubscribed { .. } => "changes_subscribed",
        ReviewResponse::Commits { .. } => "commits",
        ReviewResponse::FileDiff { .. } => "file_diff",
        ReviewResponse::Words { .. } => "words",
        ReviewResponse::Text { .. } => "text",
        ReviewResponse::DiscardPreview { .. } => "discard_preview",
        ReviewResponse::Discarded { .. } => "discarded",
        ReviewResponse::Directory { .. } => "directory",
        ReviewResponse::Ignored { .. } => "ignored",
        ReviewResponse::Existing { .. } => "existing",
        ReviewResponse::FilesSubscribed => "files_subscribed",
        ReviewResponse::Conflicts { .. } => "conflicts",
        rest => response_tag_rest(rest),
    }
}

/// The tags of the `ReviewResponse` variants `response_tag` leaves to this one.
const fn response_tag_rest(response: &ReviewResponse) -> &'static str {
    match response {
        ReviewResponse::ChangesSubscribed { .. }
        | ReviewResponse::Commits { .. }
        | ReviewResponse::FileDiff { .. }
        | ReviewResponse::Words { .. }
        | ReviewResponse::Text { .. }
        | ReviewResponse::DiscardPreview { .. }
        | ReviewResponse::Discarded { .. }
        | ReviewResponse::Directory { .. }
        | ReviewResponse::Ignored { .. }
        | ReviewResponse::Existing { .. }
        | ReviewResponse::FilesSubscribed
        | ReviewResponse::Conflicts { .. } => response_tag(response),
        ReviewResponse::Conflict { .. } => "conflict",
        ReviewResponse::ReviewSubscribed { .. } => "review_subscribed",
        ReviewResponse::CommentsAdded { .. } => "comments_added",
        ReviewResponse::Replied { .. } => "replied",
        ReviewResponse::Resolved { .. } => "resolved",
        ReviewResponse::Documents { .. } => "documents",
        ReviewResponse::TodoAdded { .. } => "todo_added",
        ReviewResponse::ChecksSubscribed { .. } => "checks_subscribed",
        ReviewResponse::Pushed { .. } => "pushed",
        ReviewResponse::ActionSent { .. } => "action_sent",
        ReviewResponse::Url { .. } => "url",
        ReviewResponse::MergePreview { .. } => "merge_preview",
        ReviewResponse::Merged { .. } => "merged",
    }
}

#[test]
/// The first review responses survive the wire, each with its own tag.
fn every_early_review_response_reads_back_as_it_was_written() {
    check_all(
        vec![
            ReviewResponse::ChangesSubscribed {
                list: change_list(),
            },
            ReviewResponse::Commits {
                commits: vec![CommitInfo {
                    id: commit(),
                    subject: "Add it".to_owned(),
                    author: "Bach".to_owned(),
                    at: 1_700_000_000_000,
                }],
            },
            ReviewResponse::FileDiff {
                diff: Box::new(file_diff()),
            },
            ReviewResponse::Words {
                words: vec![HunkWords {
                    hunk: 0,
                    old: vec![LineWords {
                        line: 3,
                        ranges: vec![4..9, 12..14],
                    }],
                    new: Vec::new(),
                }],
            },
            ReviewResponse::Text {
                text: Box::new(TextAnswer {
                    hash: hash(3),
                    text: None,
                    bytes: 2048,
                    lines: 0,
                    truncated: false,
                    outside: true,
                    resolved: Some(PathBuf::from("/home/bach/notes.md")),
                }),
            },
            ReviewResponse::DiscardPreview {
                preview: DiscardPreview {
                    tracked: 2,
                    untracked: 1,
                    token: DiscardToken("ab12".to_owned()),
                    sessions_running: 1,
                },
            },
            ReviewResponse::Discarded {
                tracked: 2,
                untracked: 1,
            },
            ReviewResponse::Ignored {
                paths: vec![RepoPath::parse(".context/plan.md").unwrap()],
            },
            ReviewResponse::Existing {
                paths: vec![path()],
            },
            ReviewResponse::Directory {
                listing: DirListing {
                    dir: None,
                    entries: vec![DirEntry {
                        path: RepoPath::parse("node_modules").unwrap(),
                        kind: DirEntryKind::Directory,
                        ignored: true,
                        large: true,
                    }],
                    more: 12,
                },
            },
        ],
        Response::Review,
        "type",
        response_tag,
    );
}

#[test]
/// The later review responses survive the wire, each with its own tag.
fn every_late_review_response_reads_back_as_it_was_written() {
    let review = ReviewView {
        comments: vec![CommentView {
            comment: comment(),
            placement: Placement::Outdated,
        }],
        todos: vec![Todo {
            id: todo_id(),
            text: "Changelog".to_owned(),
            done: false,
        }],
        ..ReviewView::default()
    };
    let checks = ChecksView {
        github: false,
        forge: Some(Forge::Gitlab),
        pushed_head: Some(commit()),
        merge_policy: Some(GitlabMergePolicy {
            method: ProjectMergeMethod::SemiLinear,
            squash: SquashOption::DefaultOn,
        }),
        pr: Some(snapshot()),
        pill: Some(PrPill::Failing),
        ..ChecksView::default()
    };
    let preview = MergePreview {
        preserve_commits: true,
        pr: pr(),
        title: "Add it".to_owned(),
        state: PrState::Open,
        head: commit(),
        checks: vec![check()],
        pending: 0,
        unresolved_comments: 1,
        open_todos: 2,
        conflicts: Vec::new(),
        blockers: vec![Blocker::ChecksFailing {
            names: vec!["test".to_owned()],
        }],
        after: AfterMerge {
            card_done: true,
            issue: None,
            further: further(),
            base: None,
            base_sync: BaseSyncPlan::FastForward,
            archive: false,
        },
        methods: vec![MergeMethod::Squash, MergeMethod::Merge],
        unmerged_worktrees: 1,
        merge_policy: Some(GitlabMergePolicy {
            method: ProjectMergeMethod::FastForward,
            squash: SquashOption::Never,
        }),
        override_available: false,
    };
    check_all(
        vec![
            ReviewResponse::FilesSubscribed,
            ReviewResponse::Conflicts {
                conflicts: ConflictList {
                    against_base: vec![path()],
                    ..ConflictList::default()
                },
            },
            ReviewResponse::Conflict {
                conflict: Box::new(ConflictDiff {
                    kind: ConflictKind::InProgress,
                    diff: file_diff(),
                    base: Some(hash(4)),
                    worktree: Some(hash(5)),
                }),
            },
            ReviewResponse::ReviewSubscribed {
                view: Box::new(review),
            },
            ReviewResponse::CommentsAdded {
                comments: vec![comment_id()],
            },
            ReviewResponse::Replied {
                reply: "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d73"
                    .parse::<ReplyId>()
                    .unwrap(),
            },
            ReviewResponse::Resolved {
                changed: Vec::new(),
                not_found: vec![comment_id()],
            },
            ReviewResponse::Documents {
                documents: vec![Document {
                    file_name: "review-src-lib-rs-4.md".to_owned(),
                    markdown: "# src/lib.rs:5".to_owned(),
                }],
                capped: Some(14),
            },
            ReviewResponse::TodoAdded { todo: todo_id() },
            ReviewResponse::ChecksSubscribed {
                checks: Box::new(checks),
            },
            ReviewResponse::Pushed {
                set_upstream: false,
            },
            ReviewResponse::ActionSent {
                session: session(),
                disposition: Disposition::Start,
            },
            ReviewResponse::Url {
                url: "https://github.com/o/r/compare/main...feature?expand=1".to_owned(),
            },
            ReviewResponse::MergePreview {
                preview: Box::new(preview),
            },
            ReviewResponse::Merged {
                outcome: MergeOutcome::Merged {
                    number: 7,
                    issue: IssueCloseOut::Deferred,
                    unconnected: None,
                    further: further(),
                    base: LocalBaseSync::Blocked {
                        detail: Some("error: Your local changes would be overwritten".to_owned()),
                    },
                    archived: false,
                },
            },
        ],
        Response::Review,
        "type",
        response_tag,
    );
}

const fn update_tag(update: &ReviewUpdate) -> &'static str {
    match update {
        ReviewUpdate::Changes { .. } => "changes",
        ReviewUpdate::Files => "files",
        ReviewUpdate::Review { .. } => "review",
        ReviewUpdate::Checks { .. } => "checks",
    }
}

#[test]
fn every_review_update_reads_back_as_it_was_written() {
    check_all(
        vec![
            ReviewUpdate::Changes {
                list: change_list(),
            },
            ReviewUpdate::Files,
            ReviewUpdate::Review {
                view: Box::default(),
            },
            ReviewUpdate::Checks {
                checks: Box::new(ChecksView {
                    pr: Some(snapshot()),
                    ..ChecksView::default()
                }),
            },
        ],
        Update::Review,
        "type",
        update_tag,
    );
}

/// The wire tag of a `ReviewFailure`, written by hand so a new variant fails to compile here.
const fn failure_tag(failure: &ReviewFailure) -> &'static str {
    match failure {
        ReviewFailure::InvalidPath { .. } => "invalid_path",
        ReviewFailure::NotAFile { .. } => "not_a_file",
        ReviewFailure::NotADirectory { .. } => "not_a_directory",
        ReviewFailure::FileUnreadable { .. } => "file_unreadable",
        ReviewFailure::TextGone { .. } => "text_gone",
        ReviewFailure::UnknownCommit { .. } => "unknown_commit",
        ReviewFailure::UnknownComment { .. } => "unknown_comment",
        ReviewFailure::UnknownTodo { .. } => "unknown_todo",
        ReviewFailure::EmptyBody => "empty_body",
        ReviewFailure::BodyTooLong { .. } => "body_too_long",
        ReviewFailure::TooManyComments { .. } => "too_many_comments",
        ReviewFailure::LineOutOfRange { .. } => "line_out_of_range",
        ReviewFailure::DiscardStale => "discard_stale",
        ReviewFailure::NotGithub => "not_github",
        ReviewFailure::GhNotAuthenticated => "gh_not_authenticated",
        ReviewFailure::GhRateLimited { .. } => "gh_rate_limited",
        rest => failure_tag_rest(rest),
    }
}

/// The tags of the `ReviewFailure` variants `failure_tag` leaves to this one.
const fn failure_tag_rest(failure: &ReviewFailure) -> &'static str {
    match failure {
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
        | ReviewFailure::DiscardStale
        | ReviewFailure::NotGithub
        | ReviewFailure::GhNotAuthenticated
        | ReviewFailure::GhRateLimited { .. } => failure_tag(failure),
        ReviewFailure::GlabUnavailable => "glab_unavailable",
        ReviewFailure::GlabNotAuthenticated { .. } => "glab_not_authenticated",
        ReviewFailure::GlabRateLimited { .. } => "glab_rate_limited",
        ReviewFailure::GlabFailed { .. } => "glab_failed",
        ReviewFailure::NoPullRequest => "no_pull_request",
        ReviewFailure::PullRequestIsDraft => "pull_request_is_draft",
        ReviewFailure::PullRequestNotOpen { .. } => "pull_request_not_open",
        ReviewFailure::HeadMoved { .. } => "head_moved",
        ReviewFailure::ChecksBlockMerge { .. } => "checks_block_merge",
        ReviewFailure::MergeConflicts => "merge_conflicts",
        ReviewFailure::MergeRefused { .. } => "merge_refused",
        ReviewFailure::NoUpstream => "no_upstream",
        ReviewFailure::PushRejected { .. } => "push_rejected",
        ReviewFailure::NothingToPush => "nothing_to_push",
        ReviewFailure::Git { .. } => "git",
        ReviewFailure::Gh { .. } => "gh",
    }
}

#[test]
fn every_review_failure_reads_back_as_it_was_written() {
    check_all(
        vec![
            ReviewFailure::InvalidPath {
                problem: PathProblem::GitDir,
            },
            ReviewFailure::NotAFile { path: path() },
            ReviewFailure::NotADirectory { path: path() },
            ReviewFailure::FileUnreadable {
                path: "/etc/shadow".to_owned(),
            },
            ReviewFailure::TextGone { hash: hash(6) },
            ReviewFailure::UnknownCommit { commit: commit() },
            ReviewFailure::UnknownComment {
                comment: comment_id(),
            },
            ReviewFailure::UnknownTodo { todo: todo_id() },
            ReviewFailure::EmptyBody,
            ReviewFailure::BodyTooLong { max: 4000 },
            ReviewFailure::TooManyComments { max: 50 },
            ReviewFailure::LineOutOfRange {
                line: 90,
                lines: 12,
            },
            ReviewFailure::DiscardStale,
            ReviewFailure::NotGithub,
            ReviewFailure::GhNotAuthenticated,
            ReviewFailure::GhRateLimited {
                retry_after_s: Some(60),
            },
            ReviewFailure::GlabUnavailable,
            ReviewFailure::GlabNotAuthenticated {
                host: "git.example.test".to_owned(),
            },
            ReviewFailure::GlabRateLimited {
                retry_after_s: None,
            },
            ReviewFailure::GlabFailed {
                command: ReviewGlab::Project,
                status: Some(405),
            },
            ReviewFailure::NoPullRequest,
            ReviewFailure::PullRequestIsDraft,
            ReviewFailure::PullRequestNotOpen {
                state: PrState::Merged { at: 5 },
            },
            ReviewFailure::HeadMoved {
                expected: commit(),
                actual: CommitId::from_bytes([8; 20]),
            },
            ReviewFailure::ChecksBlockMerge {
                failing: vec!["test".to_owned()],
                pending: 1,
            },
            ReviewFailure::MergeConflicts,
            ReviewFailure::MergeRefused {
                reason: MergeRefusal::Permissions,
            },
            ReviewFailure::NoUpstream,
            ReviewFailure::PushRejected {
                reason: PushRejection::NonFastForward,
            },
            ReviewFailure::NothingToPush,
            ReviewFailure::Git {
                command: ReviewGit::MergeTree,
                status: Some(128),
            },
            ReviewFailure::Gh {
                command: ReviewGh::ApiGraphql,
                status: None,
            },
        ],
        Failure::Review,
        "code",
        failure_tag,
    );
}

/// The name each `gh` command goes by on the wire.
const fn gh_name(command: ReviewGh) -> &'static str {
    match command {
        ReviewGh::PrView => "pr_view",
        ReviewGh::PrChecks => "pr_checks",
        ReviewGh::PrMerge => "pr_merge",
        ReviewGh::PrReady => "pr_ready",
        ReviewGh::PrEdit => "pr_edit",
        ReviewGh::IssueClose => "issue_close",
        ReviewGh::ApiGraphql => "api_graphql",
        ReviewGh::ApiDeployments => "api_deployments",
        ReviewGh::RepoView => "repo_view",
    }
}

#[test]
fn every_gh_command_reads_back_by_its_name() {
    for command in [
        ReviewGh::PrView,
        ReviewGh::PrChecks,
        ReviewGh::PrMerge,
        ReviewGh::PrReady,
        ReviewGh::PrEdit,
        ReviewGh::IssueClose,
        ReviewGh::ApiGraphql,
        ReviewGh::ApiDeployments,
        ReviewGh::RepoView,
    ] {
        let json = serde_json::to_value(command).unwrap();
        assert_eq!(json, gh_name(command));
        assert_eq!(serde_json::from_value::<ReviewGh>(json).unwrap(), command);
    }
}

#[test]
fn a_subscription_written_before_checks_want_asks_for_everything() {
    let old = serde_json::json!({
        "type": "review",
        "review": "subscribe_checks",
        "workspace": workspace(),
    });
    let Request::Review(ReviewRequest::SubscribeChecks { want, .. }) =
        serde_json::from_value(old).unwrap()
    else {
        panic!("not a subscription");
    };
    assert_eq!(want, ChecksWant::default());
    assert!(want.threads && want.deployment);
}

#[test]
fn a_checks_view_and_a_preview_written_before_gitlab_read_with_their_defaults() {
    let old: ChecksView = serde_json::from_value(serde_json::json!({
        "github": true,
        "pr": null,
        "pill": null,
        "checking": false,
        "git": serde_json::to_value(GitStatusView::default()).unwrap(),
        "conflicts": serde_json::to_value(ConflictList::default()).unwrap(),
        "deployment": null,
        "fetched_at": null,
        "failure": null,
    }))
    .unwrap();
    assert!(old.github && old.forge.is_none() && old.pushed_head.is_none());
    assert!(old.merge_policy.is_none());
    let json = serde_json::to_value(&old).unwrap();
    assert_eq!(json["forge"], serde_json::Value::Null);
}
