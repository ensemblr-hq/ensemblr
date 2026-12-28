use super::*;

tag_fn! {
    response_tag(response: Response) {
        Response::Done => "done",
        Response::TakenQueued { .. } => "taken_queued",
        Response::UpdateSnapshot(_) => "update_snapshot",
        Response::UpdateRestart(_) => "update_restart",
        Response::BackgroundOutput(_) => "background_output",
        Response::Status { .. } => "status",
        Response::Cutover(_) => "cutover",
        Response::Projects { .. } => "projects",
        Response::Project { .. } => "project",
        Response::Branches { .. } => "branches",
        Response::PullRequests { .. } => "pull_requests",
        Response::Issues { .. } => "issues",
        Response::Workspaces { .. } => "workspaces",
        Response::Workspace { .. } => "workspace",
        Response::Archived { .. } => "archived",
        Response::WorkspacesSubscribed { .. } => "workspaces_subscribed",
        Response::WorkspaceSubscribed { .. } => "workspace_subscribed",
        Response::SessionStarted { .. } => "session_started",
        Response::WorktreeCut { .. } => "worktree_cut",
        Response::WorktreeMerged { .. } => "worktree_merged",
        Response::WorktreeDiscarded { .. } => "worktree_discarded",
        Response::Session { .. } => "session",
        Response::Sent { .. } => "sent",
        Response::Closed { .. } => "closed",
        Response::Timeline { .. } => "timeline",
        Response::Prompts { .. } => "prompts",
        Response::Harnesses { .. } => "harnesses",
        Response::Models { .. } => "models",
        Response::SessionSubscribed { .. } => "session_subscribed",
        Response::Metrics { .. } => "metrics",
        Response::Terminal(_) => "terminal",
        Response::Review(_) => "review",
        Response::Settings(_) => "settings",
        Response::ChatTab(_) => "chat_tab",
        Response::Agent(_) => "agent",
        Response::Control(_) => "control",
        Response::Integrations(_) => "integrations",
        // Round-tripped in `src/media.rs`.
        Response::Media { .. } => "media",
        // Round-tripped in `src/dictation.rs`.
        Response::Dictation { .. } => "dictation",
        Response::Transcribed { .. } => "transcribed",
        // Round-tripped in `tests/it/environments.rs`.
        Response::BlobStat(_) => "blob_stat",
        Response::BlobChunk(_) => "blob_chunk",
        Response::UploadStarted(_) => "upload_started",
        // Round-tripped in `tests/it/moves.rs`.
        Response::Move(_) => "move",
        // Round-tripped in `tests/it/fleet.rs`.
        Response::Fleet(_) => "fleet",
        Response::Automation(_) => "automation",
        Response::Folder(_) => "folder",
        Response::LogTail { .. } => "log_tail",
    }
}
fn status() -> DaemonStatus {
    DaemonStatus {
        product: Product::development(),
        version: "0.1.0".to_owned(),
        pid: 42,
        places: Places::under(Path::new("/tmp/next")),
        environment: "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d90".parse().unwrap(),
        machine: "bach".to_owned(),
        home: path(),
        addresses: vec!["192.168.1.20".parse().unwrap(), "fe80::1".parse().unwrap()],
    }
}

#[test]
fn every_worktree_response_reads_back_as_it_was_written() {
    check_all(
        &[
            Response::WorktreeCut {
                summary: worktree_summary(),
                root_uncommitted: 3,
            },
            Response::WorktreeMerged {
                commit: ensemblr_core::bundle::GitOid::parse(&"b".repeat(40)).unwrap(),
                files_changed: 4,
                files: vec!["src/parser.rs".to_owned()],
            },
            Response::WorktreeDiscarded {
                snapshot_ref: "refs/ensemblr/discarded/parser".to_owned(),
            },
        ],
        "type",
        response_tag,
    );
}

/// Round-trips one sample of every response variant.
#[test]
fn every_response_reads_back_as_it_was_written() {
    check_all(
        &[
            Response::Done,
            Response::TakenQueued {
                message: Some(Message::text("queued")),
            },
            Response::Status { status: status() },
            Response::Cutover(CutoverResponse::Plan {
                plan: cutover_plan(),
            }),
            Response::Projects {
                projects: vec![project_info()],
            },
            Response::Project {
                project: project_info(),
            },
            Response::Workspaces {
                workspaces: vec![summary()],
            },
            Response::Workspace {
                summary: summary(),
                notices: vec![Notice::NoBaseBranch],
            },
            Response::Archived {
                summary: summary(),
                bytes_reclaimed: 1_200_000_000,
                notices: vec![Notice::BranchKept {
                    reason: KeptBecause::Adopted,
                }],
            },
            Response::WorkspacesSubscribed {
                projects: vec![project_info()],
                workspaces: vec![summary()],
                sessions: vec![session_summary(SessionState::Idle)],
                harnesses: vec![harness()],
            },
            Response::WorkspaceSubscribed {
                detail: Box::new(detail()),
            },
            Response::SessionStarted {
                summary: session_summary(SessionState::Starting),
            },
            Response::Session {
                summary: session_summary(SessionState::AwaitingAnswer),
            },
            Response::Sent {
                disposition: Disposition::Queue,
            },
            Response::Closed { dropped: 2 },
            Response::Timeline {
                page: TimelinePage {
                    entries: vec![entry(
                        1,
                        EntryKind::Notice {
                            notice: SessionNotice::Compacted,
                            detail: None,
                        },
                    )],
                    more: true,
                    more_after: true,
                },
            },
            Response::ChatTab(ChatTabResponse::Attached {
                attachment: attachment(AttachmentKind::Image, "shot.png"),
            }),
            Response::Harnesses {
                harnesses: vec![harness()],
            },
            Response::Models {
                catalogue: Catalogue {
                    groups: vec![ProviderGroup {
                        provider: "fake".to_owned(),
                        models: vec![model()],
                    }],
                },
            },
            Response::SessionSubscribed {
                view: Box::new(session_view()),
            },
            Response::Metrics {
                metrics: DaemonMetrics {
                    events_in: 9,
                    deltas_in: 7,
                    entries_stored: 2,
                    store_commits: 1,
                    store_failures: 0,
                    frames_out: 3,
                    bytes_out: 900,
                    resyncs: 1,
                    sessions: 1,
                },
            },
            Response::Review(ReviewResponse::Pushed { set_upstream: true }),
        ],
        "type",
        response_tag,
    );
}

#[test]
fn update_responses_read_back_as_they_were_written() {
    check_all(
        &[
            Response::UpdateSnapshot(ensemblr_protocol::UpdateSnapshot {
                policy: ensemblr_protocol::UpdatePolicy::Developer,
                automatic_updates: true,
                last_install_error: None,
                state: ensemblr_protocol::UpdateState::Unsupported,
            }),
            Response::UpdateRestart(ensemblr_protocol::UpdateRestart::TurnsRunning { count: 2 }),
        ],
        "type",
        response_tag,
    );
}

#[test]
fn a_timelines_prompts_read_back_as_they_were_written() {
    check_all(
        &[Response::Prompts {
            prompts: vec![TimelinePrompt {
                seq: TimelineSeq(4),
                text: "Sort the invoices".to_owned(),
                reply: "I found **four**.".to_owned(),
            }],
        }],
        "type",
        response_tag,
    );
}

#[test]
fn every_create_from_response_reads_back_as_it_was_written() {
    check_all(
        &[
            Response::Branches {
                branches: vec![BranchInfo {
                    name: "feature/x".to_owned(),
                    local: false,
                    remote: true,
                    default: false,
                    checked_out: false,
                    updated: 1_730_000_000,
                }],
            },
            Response::PullRequests {
                pull_requests: vec![PullRequestInfo {
                    number: 7,
                    title: "Add it".to_owned(),
                    author: "octocat".to_owned(),
                    head: "pr-head".to_owned(),
                    base: "main".to_owned(),
                    url: "https://github.com/octocat/demo/pull/7".to_owned(),
                    draft: true,
                    state: PullRequestState::Merged,
                    cross_repository: true,
                    head_repository: Some("hubot/demo".to_owned()),
                    updated_at: "2026-10-28T12:00:00Z".to_owned(),
                    forge: Some(Forge::Github),
                }],
            },
            Response::Issues {
                issues: vec![IssueInfo {
                    number: 12,
                    title: "Slow search".to_owned(),
                    url: "https://github.com/octocat/demo/issues/12".to_owned(),
                    closed: true,
                    updated_at: "2026-10-28T12:00:00Z".to_owned(),
                    forge: None,
                }],
            },
        ],
        "type",
        response_tag,
    );
}

/// The tag an `Update` serializes under.
///
/// # Arguments
///
/// * `update` - the update.
///
/// # Returns
///
/// Its `type` tag. The `settings` tag is phase 15's own: `settings_round_trip.rs`
/// checks it.
const fn update_tag(update: &Update) -> &'static str {
    match update {
        Update::ProjectChanged { .. } => "project_changed",
        Update::ProjectRemoved { .. } => "project_removed",
        Update::WorkspaceChanged { .. } => "workspace_changed",
        Update::WorkspaceRemoved { .. } => "workspace_removed",
        Update::Detail { .. } => "detail",
        Update::HarnessesChanged { .. } => "harnesses_changed",
        Update::FleetChanged => "fleet_changed",
        Update::SessionsChanged { .. } => "sessions_changed",
        Update::SessionChanges { .. } => "session_changes",
        Update::SessionResync { .. } => "session_resync",
        Update::TerminalFrame { .. } => "terminal_frame",
        Update::Review(_) => "review",
        Update::Agent(_) => "agent",
        Update::Control(_) => "control",
        Update::Automation(_) => "automation",
        Update::Integrations(_) => "integrations",
        Update::Settings(_) => "settings",
    }
}

#[test]
fn every_update_reads_back_as_it_was_written() {
    check_all(
        &[
            Update::ProjectChanged {
                project: project_info(),
            },
            Update::ProjectRemoved { project: project() },
            Update::WorkspaceChanged {
                summary: Box::new(summary()),
            },
            Update::WorkspaceRemoved {
                workspace: workspace(),
            },
            Update::Detail {
                detail: Box::new(detail()),
            },
            Update::FleetChanged,
            Update::HarnessesChanged {
                harnesses: vec![harness()],
            },
            Update::SessionsChanged {
                sessions: vec![session_summary(SessionState::AwaitingApproval)],
            },
            Update::SessionChanges {
                changes: vec![SessionChange::Append {
                    block: 2,
                    text: "th\"e".to_owned(),
                }],
            },
            Update::SessionResync {
                view: Box::new(session_view()),
            },
            Update::Review(ReviewUpdate::Review {
                view: Box::default(),
            }),
        ],
        "type",
        update_tag,
    );
}

tag_fn! {
    failure_tag(failure: Failure) {
        Failure::InvalidRequest { .. } => "invalid_request",
        Failure::Unsupported => "unsupported",
        Failure::Refused => "refused",
        Failure::CommandUnavailable { .. } => "command_unavailable",
        Failure::BackgroundRunGone => "background_run_gone",
        Failure::GoalClearTimedOut => "goal_clear_timed_out",
        Failure::PromptNotSaved => "prompt_not_saved",
        Failure::UpdateInProgress => "update_in_progress",
        Failure::Internal => "internal",
        Failure::SettingsChanged => "settings_changed",
        Failure::Cutover(_) => "cutover",
        Failure::Dictation { .. } => "dictation",
        Failure::UnknownProject { .. } => "unknown_project",
        Failure::UnknownWorkspace { .. } => "unknown_workspace",
        Failure::UnknownSubscription => "unknown_subscription",
        Failure::WorkspaceBusy { .. } => "workspace_busy",
        Failure::WorkspaceTouched { .. } => "workspace_touched",
        Failure::NotARepository { .. } => "not_a_repository",
        Failure::NotRepositoryRoot { .. } => "not_repository_root",
        Failure::ProjectHasWorkspaces { .. } => "project_has_workspaces",
        Failure::ProjectHasLockedWorkspaces { .. } => "project_has_locked_workspaces",
        Failure::WorkspaceLocked => "workspace_locked",
        Failure::CloneDestinationExists { .. } => "clone_destination_exists",
        Failure::GhUnavailable => "gh_unavailable",
        Failure::GhFailed { .. } => "gh_failed",
        Failure::GlabUnavailable => "glab_unavailable",
        Failure::GlabFailed { .. } => "glab_failed",
        Failure::GitFailed { .. } => "git_failed",
        Failure::BranchNotFound { .. } => "branch_not_found",
        Failure::BranchCheckedOut { .. } => "branch_checked_out",
        Failure::BranchExists { .. } => "branch_exists",
        Failure::BranchPinned { .. } => "branch_pinned",
        Failure::InvalidBranchName { .. } => "invalid_branch_name",
        Failure::InvalidName { .. } => "invalid_name",
        Failure::BaseBranchMissing => "base_branch_missing",
        Failure::PullRequestNotFound { .. } => "pull_request_not_found",
        Failure::ForkAsks { .. } => "fork_asks",
        Failure::IssueNotFound { .. } => "issue_not_found",
        Failure::IssueNotOpen { .. } => "issue_not_open",
        Failure::DestinationExists { .. } => "destination_exists",
        Failure::AlreadyArchived => "already_archived",
        Failure::NotArchived => "not_archived",
        Failure::NotMerged => "not_merged",
        Failure::MergeRefused { .. } => "merge_refused",
        Failure::WorktreeCutRefused { .. } => "worktree_cut_refused",
        Failure::WorktreeNotFound => "worktree_not_found",
        Failure::UncommittedWouldBeOverwritten { .. } => "uncommitted_would_be_overwritten",
        Failure::CaptureFailed { .. } => "capture_failed",
        Failure::NoLiveWorkspace => "no_live_workspace",
        Failure::SettingsUnparseable { .. } => "settings_unparseable",
        Failure::ForbiddenPlace { .. } => "forbidden_place",
        Failure::UnknownSession { .. } => "unknown_session",
        Failure::UnknownModel { .. } => "unknown_model",
        Failure::HarnessUnavailable { .. } => "harness_unavailable",
        Failure::SessionNotRunning { .. } => "session_not_running",
        Failure::HarnessStartFailed { .. } => "harness_start_failed",
        Failure::SessionClosed { .. } => "session_closed",
        Failure::ModelOnOtherHarness { .. } => "model_on_other_harness",
        Failure::BranchUnsupported { .. } => "branch_unsupported",
        Failure::BranchPointMissing { .. } => "branch_point_missing",
        Failure::ChangeRefused { .. } => "change_refused",
        Failure::HarnessTimedOut { .. } => "harness_timed_out",
        Failure::NoResetWaiting { .. } => "no_reset_waiting",
        Failure::ResumeFailed { .. } => "resume_failed",
        Failure::TurnRunning => "turn_running",
        Failure::UnknownPrompt { .. } => "unknown_prompt",
        Failure::InvalidReply { .. } => "invalid_reply",
        Failure::Attachment { .. } => "attachment",
        Failure::NotNameable => "not_nameable",
        Failure::Terminal(_) => "terminal",
        Failure::Review(_) => "review",
        Failure::Agent(_) => "agent",
        Failure::Control(_) => "control",
        Failure::Integrations(_) => "integrations",
        // Round-tripped in `tests/it/environments.rs`.
        Failure::Blob(_) => "blob",
        Failure::Upload(_) => "upload",
        Failure::Move(_) => "move",
        Failure::Fleet(_) => "fleet",
        Failure::Automation(_) => "automation",
        Failure::Folder(_) => "folder",
        Failure::Settings(_) => "settings",
    }
}
#[test]
/// Every failure up to the branch ones survives the wire, each with its own tag.
fn every_early_failure_reads_back_as_it_was_written() {
    check_all(
        &[
            Failure::InvalidRequest {
                field: "name".to_owned(),
            },
            Failure::Unsupported,
            Failure::Refused,
            Failure::CommandUnavailable {
                command: "factory:build".to_owned(),
            },
            Failure::BackgroundRunGone,
            Failure::GoalClearTimedOut,
            Failure::PromptNotSaved,
            Failure::UpdateInProgress,
            Failure::Dictation {
                problem: ensemblr_protocol::DictationProblem::Network,
            },
            Failure::Internal,
            Failure::SettingsChanged,
            Failure::Cutover(CutoverFailure::WrongChannel {
                channel: ensemblr_core::product::Channel::Release,
            }),
            Failure::UnknownProject { project: project() },
            Failure::UnknownWorkspace {
                workspace: workspace(),
            },
            Failure::UnknownSubscription,
            Failure::WorkspaceTouched {
                workspace: workspace(),
            },
            Failure::WorkspaceBusy {
                workspace: workspace(),
            },
            Failure::NotARepository { path: path() },
            Failure::NotRepositoryRoot {
                path: path().join("src"),
                root: path(),
            },
            Failure::ProjectHasWorkspaces { count: 2 },
            Failure::ProjectHasLockedWorkspaces { count: 2 },
            Failure::WorkspaceLocked,
            Failure::CloneDestinationExists { path: path() },
            Failure::GhUnavailable,
            Failure::GhFailed {
                command: GhCommand::PrView,
                status: Some(1),
            },
            Failure::GlabUnavailable,
            Failure::GlabFailed {
                command: GlabCommand::MergeRequests,
                status: Some(404),
            },
            Failure::GitFailed {
                command: GitCommand::WorktreeAdd,
                status: None,
            },
        ],
        "code",
        failure_tag,
    );
}

#[test]
/// Every failure from the branch ones on survives the wire, each with its own tag.
fn every_late_failure_reads_back_as_it_was_written() {
    check_all(
        &[
            Failure::BranchNotFound { branch: branch() },
            Failure::BranchCheckedOut {
                branch: branch(),
                holder: Holder::Workspace {
                    workspace: workspace(),
                },
            },
            Failure::BranchExists { branch: branch() },
            Failure::BranchPinned { branch: branch() },
            Failure::InvalidBranchName {
                branch: "a..b".to_owned(),
            },
            Failure::InvalidName {
                problem: NameProblem::LeadingDot,
            },
            Failure::BaseBranchMissing,
            Failure::PullRequestNotFound { number: 7 },
            Failure::ForkAsks {
                number: 8,
                repository: None,
                author: "hubot".to_owned(),
                commit: CommitId::from_bytes([0xf1; 20]),
            },
            Failure::IssueNotFound { number: 9 },
            Failure::IssueNotOpen { number: 9 },
            Failure::DestinationExists { path: path() },
            Failure::AlreadyArchived,
            Failure::NotArchived,
            Failure::CaptureFailed {
                what: Capture::Snapshot,
            },
            Failure::NoLiveWorkspace,
            Failure::SettingsUnparseable { path: path() },
            Failure::ForbiddenPlace { path: path() },
            Failure::UnknownSession { session: session() },
            Failure::UnknownModel {
                model: "vibe/x".to_owned(),
            },
            Failure::HarnessUnavailable {
                harness: HarnessId::Fake,
            },
            Failure::SessionNotRunning { session: session() },
            Failure::HarnessStartFailed {
                harness: HarnessId::ClaudeCode,
                cause: ensemblr_core::failure::StartCause::Unknown,
                detail: None,
            },
            Failure::SessionClosed { session: session() },
            Failure::ModelOnOtherHarness {
                model: "gpt-5".to_owned(),
                harness: HarnessId::Codex,
            },
            Failure::BranchUnsupported {
                harness: HarnessId::Pi,
            },
            Failure::BranchPointMissing {
                seq: TimelineSeq(3),
            },
            Failure::ResumeFailed {
                harness: HarnessId::ClaudeCode,
                reason: ResumeProblem::NotFound,
                detail: None,
            },
            Failure::ChangeRefused {
                harness: HarnessId::Codex,
                setting: ensemblr_protocol::SessionSetting::Model,
                detail: None,
            },
            Failure::HarnessTimedOut {
                harness: HarnessId::Codex,
            },
            Failure::NoResetWaiting { session: session() },
            Failure::TurnRunning,
            Failure::UnknownPrompt {
                request: "perm-9".to_owned(),
            },
            Failure::InvalidReply {
                problem: ReplyProblem::OneAnswer,
            },
            Failure::NotNameable,
            Failure::NotMerged,
            Failure::MergeRefused {
                refusal: ensemblr_core::worktree::MergeRefusal::Conflicts {
                    files: vec!["src/lib.rs".to_owned()],
                },
            },
            Failure::WorktreeCutRefused {
                message: "fatal: a branch named 'x' already exists".to_owned(),
            },
            Failure::WorktreeNotFound,
            Failure::UncommittedWouldBeOverwritten {
                files: vec![ensemblr_core::RepoPath::parse("src/lib.rs").unwrap()],
            },
            Failure::Review(ReviewFailure::DiscardStale),
        ],
        "code",
        failure_tag,
    );
}

#[test]
fn phase_23_request_failures_keep_their_details() {
    use ensemblr_core::failure::{DetailSource, FailureDetail, StartCause};
    use ensemblr_protocol::SessionSetting;

    let detail = FailureDetail::new(DetailSource::Harness, "Rejected", Some(400));
    for cause in [
        StartCause::NotSignedIn,
        StartCause::Directory,
        StartCause::Program,
        StartCause::Unready { exit: Some(1) },
        StartCause::Unknown,
    ] {
        let failure = Failure::HarnessStartFailed {
            harness: HarnessId::Codex,
            cause,
            detail: detail.clone(),
        };
        round_trip(&failure, "code", "harness_start_failed");
    }

    round_trip(
        &Failure::ResumeFailed {
            harness: HarnessId::Codex,
            reason: ResumeProblem::NotFound,
            detail: detail.clone(),
        },
        "code",
        "resume_failed",
    );
    for setting in [SessionSetting::Model, SessionSetting::ThinkingLevel] {
        round_trip(
            &Failure::ChangeRefused {
                harness: HarnessId::Codex,
                setting,
                detail: detail.clone(),
            },
            "code",
            "change_refused",
        );
    }

    let signed_out = serde_json::to_value(HarnessId::Codex).unwrap();
    let resume =
        serde_json::json!({"code": "resume_failed", "harness": signed_out, "reason": "refused"});
    assert_eq!(
        serde_json::from_value::<Failure>(resume).unwrap(),
        Failure::ResumeFailed {
            harness: HarnessId::Codex,
            reason: ResumeProblem::Refused,
            detail: None
        }
    );
}

/// A message already sent or taken returns an explicit empty edit result.
#[test]
fn a_missing_queued_edit_round_trips_as_none() {
    round_trip(
        &Response::TakenQueued { message: None },
        "type",
        "taken_queued",
    );
}
