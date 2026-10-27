//! Every `Request`, `Response`, `Update`, `Failure`, `Notice` and
//! `SessionChange` variant reads back as it was written, under the tag its
//! name gives it.
//!
//! The `tag` functions match without a wildcard, so a new variant doesn't
//! compile until it has an arm here; give it a sample in the list beside it.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken sample"
)]

use std::collections::BTreeSet;
use std::fmt::Debug;
use std::path::{Path, PathBuf};

use ensemblr_core::activity::{Activity, Mark, NeedsYou};
use ensemblr_core::attachment::{Attachment, AttachmentKind};
use ensemblr_core::catalogue::{Catalogue, ModelEntry, ProviderGroup};
use ensemblr_core::cutover::{ConfigDigest, CutoverFacts, CutoverPath, CutoverPlaces, CutoverPlan};
use ensemblr_core::followup::{Disposition, SendHow};
use ensemblr_core::layers::PersonalSetting;
use ensemblr_core::message::{Message, Token};
use ensemblr_core::paths::Places;
use ensemblr_core::permission::{ApprovalAnswer, AskReason, PermissionMode, RefuseReason};
use ensemblr_core::plan::PlanDecision;
use ensemblr_core::product::Product;
use ensemblr_core::review::pr::PrPill;
use ensemblr_core::settings::{Infisical, RepoSettings, Scripts};
use ensemblr_core::timeline::{
    EntryKind, QuestionChoice, QuestionItem, SessionNotice, SubagentOutcome, TaskItem, TaskStatus,
    TimelineEntry, TimelineSeq, TurnFailure,
};
use ensemblr_core::{
    BaseBranch, BoardColumn, BranchName, BranchOrigin, Diagnostic, DiagnosticCode, HarnessId,
    Holder, Lifecycle, NameProblem, NameState, Ownership, ProjectId, ProjectName, SessionId,
    Severity, Source, ThinkingLevel, WorkspaceId, WorkspaceName,
};
use ensemblr_protocol::{
    AttachmentProblem, AttachmentSource, Capture, ChangeTotals, ChatTabRequest, ChatTabResponse,
    ClientFrame, ContextUsage, CutoverFailure, CutoverRequest, CutoverResponse, DaemonMetrics,
    DaemonStatus, Failure, FileChange, FileMatch, FileStatus, GhCommand, GitCommand, HarnessInfo,
    IndexState, KeptBecause, LineCounts, LiveBlock, LiveKind, McpServerInfo, NewSession,
    NewWorkspace, Notice, Outcome, PendingApproval, PendingQuestion, PlanUsage, PlanWindow,
    ProjectInfo, QuestionAnswer, QuestionReply, QueuedMessage, Readiness, RefreshSkip,
    ReplyProblem, Request, RequestId, Response, ResumeProblem, ReviewFailure, ReviewRequest,
    ReviewResponse, ReviewUpdate, ServerFrame, SessionChange, SessionDetail, SessionState,
    SessionSummary, SessionView, SetupState, SlashCommandInfo, SourceRequest, TimelinePage, Update,
    WatchState, WorkState, WorkspaceDetail, WorkspaceSummary,
};
use serde::Serialize;
use serde::de::DeserializeOwned;

fn project() -> ProjectId {
    "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d6e".parse().unwrap()
}

fn workspace() -> WorkspaceId {
    "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d6f".parse().unwrap()
}

fn session() -> SessionId {
    "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d70".parse().unwrap()
}

fn cutover_plan() -> CutoverPlan {
    let path = |value: &str| CutoverPath::from_path(Path::new(value)).unwrap();
    CutoverPlan::from_facts(CutoverFacts {
        places: CutoverPlaces {
            source_root: path("/home/u/Ensemblr"),
            source_config: path("/home/u/.config/ensemblr"),
            destination_root: path("/srv/ensemblr"),
            destination_config: path("/etc/ensemblr"),
            destination_data: path("/var/lib/ensemblr"),
        },
        config_digest: ConfigDigest::of(b"{}"),
        projects: Vec::new(),
        workspaces: Vec::new(),
        sessions: Vec::new(),
        skips: Vec::new(),
        not_migrated: Vec::new(),
    })
    .unwrap()
}

fn session_summary(state: SessionState) -> SessionSummary {
    SessionSummary {
        thinking: Some(ThinkingLevel::Xhigh),
        name: Some("Parser".to_owned()),
        unread: 2,
        last_line: "Reading the module".to_owned(),
        queued: 1,
        context: Some(ContextUsage {
            used: 12_000,
            window: 200_000,
        }),
        cost_micros: Some(41_500),
        plan: Some(PlanUsage {
            windows: vec![PlanWindow {
                window: "five_hour".to_owned(),
                percent: Some(40),
                resets_at: Some(1_700_000_360_000),
            }],
        }),
        ..SessionSummary::new(
            session(),
            workspace(),
            HarnessId::Fake,
            Some("fake/mix-a".to_owned()),
            state,
        )
    }
}

fn entry(seq: u64, kind: EntryKind) -> TimelineEntry {
    TimelineEntry {
        seq: TimelineSeq(seq),
        turn: 1,
        at: 1_700_000_000_000,
        parent_call: None,
        kind,
    }
}

fn model() -> ModelEntry {
    ModelEntry {
        id: "mix-a".to_owned(),
        harness: HarnessId::Fake,
        provider: "fake".to_owned(),
        display_name: "Mix A".to_owned(),
        levels: vec![ThinkingLevel::Low, ThinkingLevel::High],
        default_level: Some(ThinkingLevel::High),
        is_default: true,
        context_window: Some(200_000),
    }
}

fn question() -> QuestionItem {
    QuestionItem {
        header: "Scope".to_owned(),
        question: "Which module?".to_owned(),
        multi_select: false,
        options: vec![QuestionChoice {
            label: "parser".to_owned(),
            description: String::new(),
        }],
    }
}

fn session_detail() -> SessionDetail {
    SessionDetail {
        approvals: vec![PendingApproval {
            request: "perm-1".to_owned(),
            tool: "Bash".to_owned(),
            input: serde_json::json!({"command": "cargo clean"}),
            reason: AskReason::OutsideWorkspace,
            parent_call: Some("call-3".to_owned()),
        }],
        questions: vec![PendingQuestion {
            request: "perm-2".to_owned(),
            questions: vec![question()],
            parent_call: None,
        }],
        queue: vec![QueuedMessage {
            message: message(),
            parked: true,
        }],
        models: vec![model()],
        commands: vec![SlashCommandInfo {
            name: "review".to_owned(),
            description: "Review the diff".to_owned(),
        }],
        tools: Some(vec!["Read".to_owned()]),
        mcp_servers: Some(vec![McpServerInfo {
            name: "ensemblr".to_owned(),
            status: "connected".to_owned(),
        }]),
        mode: PermissionMode::ApprovalRequired,
        branch_of: Some(BranchOrigin {
            session: session(),
            at: TimelineSeq(4),
        }),
        can_branch: true,
        plan: None,
        linked: Vec::new(),
        links_pending: false,
    }
}

fn session_view() -> SessionView {
    SessionView {
        summary: session_summary(SessionState::Running),
        detail: session_detail(),
        entries: vec![entry(
            1,
            EntryKind::UserPrompt {
                text: "go".to_owned(),
                steered: false,
                tokens: Vec::new(),
                tray: Vec::new(),
                linked: Vec::new(),
                checkpoint: None,
            },
        )],
        live: vec![LiveBlock {
            block: 2,
            kind: LiveKind::ToolInput {
                call: "call-1".to_owned(),
                tool: "Read".to_owned(),
            },
            text: "{\"file_pa".to_owned(),
        }],
        earlier: true,
    }
}

fn branch() -> BranchName {
    BranchName::new("me/bach").unwrap()
}

fn path() -> PathBuf {
    PathBuf::from("/tmp/root/repos/concierge")
}

fn project_info() -> ProjectInfo {
    ProjectInfo {
        id: project(),
        name: ProjectName::new("concierge").unwrap(),
        remote: Some("psoldunov/concierge".to_owned()),
        path: path(),
        cloned: false,
    }
}

fn summary() -> WorkspaceSummary {
    WorkspaceSummary {
        id: workspace(),
        project: project(),
        name: WorkspaceName::new("bach").unwrap(),
        naming: NameState {
            placeholder: true,
            provisional: false,
            named: false,
        },
        branch: branch(),
        ownership: Ownership::Cut,
        base: Some(BaseBranch::new("main").unwrap()),
        column: BoardColumn::InProgress,
        rank: "V".to_owned(),
        pinned: false,
        lifecycle: Lifecycle::Live,
        state: WorkState::Ready,
        setup: SetupState::Failed { status: Some(1) },
        changes: Some(ChangeTotals {
            files: 2,
            added: 10,
            removed: 3,
            ahead: 1,
            behind: 0,
        }),
        permission_mode: PermissionMode::WorkspaceTrusted,
        activity: Activity {
            mark: Mark::NeedsYou {
                why: NeedsYou::Approval,
            },
            last_line: Some("May I run cargo clean?".to_owned()),
            unread: true,
            running: 2,
            waiting: 1,
        },
        pr: Some(PrPill::Checking),
    }
}

fn detail() -> WorkspaceDetail {
    WorkspaceDetail {
        summary: summary(),
        path: PathBuf::from("/tmp/root/workspaces/concierge/bach"),
        port: 41_234,
        source: Source::Branch {
            name: branch(),
            duplicate: true,
        },
        settings: RepoSettings::default(),
        settings_diagnostics: vec![Diagnostic {
            severity: Severity::Warning,
            path: "$.scripts.run.dev.icon".to_owned(),
            code: DiagnosticCode::UnknownKey,
        }],
        files: vec![
            FileChange {
                path: "src/main.rs".to_owned(),
                status: FileStatus::Renamed {
                    from: "src/old.rs".to_owned(),
                },
                lines: Some(LineCounts {
                    added: 4,
                    removed: 1,
                }),
            },
            FileChange {
                path: "logo.png".to_owned(),
                status: FileStatus::Untracked,
                lines: None,
            },
        ],
        watch: WatchState::Degraded {
            reason: ensemblr_protocol::WatchProblem::WatchLimit,
        },
        dock: ensemblr_protocol::Dock::default(),
    }
}

fn harness() -> HarnessInfo {
    HarnessInfo {
        harness: HarnessId::Codex,
        readiness: Readiness::Ready {
            version: "0.163.0".to_owned(),
            untested: false,
        },
        program: Some(PathBuf::from("/usr/bin/codex")),
        can_branch: true,
    }
}

fn attachment(kind: AttachmentKind, name: &str) -> Attachment {
    Attachment {
        kind,
        name: name.to_owned(),
        path: PathBuf::from(format!(".context/attachments/ab12/{name}")),
        bytes: 2048,
        preview: (kind == AttachmentKind::Text).then(|| "fn main() {\n    run();".to_owned()),
    }
}

/// A message with a token and a tray (phase 8).
fn message() -> Message {
    Message {
        text: "compare shot.png with the paste".to_owned(),
        tokens: vec![Token {
            range: 8..16,
            attachment: attachment(AttachmentKind::Image, "shot.png"),
        }],
        tray: vec![attachment(AttachmentKind::Text, "Pasted text.txt")],
    }
}

/// Writes `value`, checks its `field` is `tag`, and reads it back.
/// What `start_session` opens a fake Session with.
fn new_session(thinking: Option<ThinkingLevel>) -> NewSession {
    NewSession {
        workspace: workspace(),
        model: Some("fake/mix-a".to_owned()),
        thinking,
        prompt: Some(Message::text("go")),
        modes: None,
        linked: Vec::new(),
    }
}

fn round_trip<T>(value: &T, field: &str, tag: &str)
where
    T: Serialize + DeserializeOwned + PartialEq + Debug,
{
    let json = serde_json::to_value(value).unwrap();
    assert_eq!(json[field], tag, "{json}");
    let read: T = serde_json::from_value(json).unwrap();
    assert_eq!(&read, value);
}

/// Checks every sample, and that no two share a tag.
fn check_all<T>(samples: &[T], field: &str, tag: fn(&T) -> &'static str)
where
    T: Serialize + DeserializeOwned + PartialEq + Debug,
{
    let mut tags = BTreeSet::new();
    for sample in samples {
        round_trip(sample, field, tag(sample));
        assert!(tags.insert(tag(sample)), "two samples of {}", tag(sample));
    }
}

const fn request_tag(request: &Request) -> &'static str {
    match request {
        Request::Status => "status",
        Request::Cutover(_) => "cutover",
        Request::Stop => "stop",
        Request::ListProjects => "list_projects",
        Request::AddProject { .. } => "add_project",
        Request::CloneProject { .. } => "clone_project",
        Request::RemoveProject { .. } => "remove_project",
        Request::ListWorkspaces { .. } => "list_workspaces",
        Request::CreateWorkspace(_) => "create_workspace",
        Request::RenameWorkspace { .. } => "rename_workspace",
        Request::ProposeName { .. } => "propose_name",
        Request::SetColumn { .. } => "set_column",
        Request::SetPinned { .. } => "set_pinned",
        Request::ArchiveWorkspace { .. } => "archive_workspace",
        Request::RestoreWorkspace { .. } => "restore_workspace",
        Request::DeleteWorkspace { .. } => "delete_workspace",
        Request::WriteScripts { .. } => "write_scripts",
        Request::WriteInfisical { .. } => "write_infisical",
        Request::SetPersonalSetting { .. } => "set_personal_setting",
        Request::SubscribeWorkspaces => "subscribe_workspaces",
        Request::SubscribeWorkspace { .. } => "subscribe_workspace",
        Request::Unsubscribe { .. } => "unsubscribe",
        Request::Review(_) => "review",
        Request::StartSession(_) => "start_session",
        Request::SendMessage { .. } => "send_message",
        Request::InterruptSession { .. } => "interrupt_session",
        Request::CloseSession { .. } => "close_session",
        Request::BranchSession { .. } => "branch_session",
        Request::SetSessionModel { .. } => "set_session_model",
        Request::SetSessionThinking { .. } => "set_session_thinking",
        Request::RenameSession { .. } => "rename_session",
        Request::MarkRead { .. } => "mark_read",
        Request::AnswerApproval { .. } => "answer_approval",
        Request::AnswerQuestion { .. } => "answer_question",
        Request::EditQueue { .. } => "edit_queue",
        Request::ResumeQueue { .. } => "resume_queue",
        Request::ReadTimeline { .. } => "read_timeline",
        Request::ListHarnesses => "list_harnesses",
        Request::ProbeHarnesses => "probe_harnesses",
        Request::ListModels => "list_models",
        Request::SetPermissionMode { .. } => "set_permission_mode",
        Request::SetBranchName { .. } => "set_branch_name",
        Request::Metrics => "metrics",
        // Phase 9's, round-tripped in `tests/terminals.rs`.
        Request::Terminal(_) => "terminal",
        Request::SubscribeSession { .. } => "subscribe_session",
        // Phase 15's own tags: `settings_round_trip.rs` checks them.
        Request::Settings(_) => "settings",
        Request::ChatTab(_) => "chat_tab",
        // Phase 11's, round-tripped in `tests/agent.rs`.
        Request::Agent(_) => "agent",
        Request::Control(_) => "control",
        Request::Sync(_) => "sync",
        Request::Integrations(_) => "integrations",
    }
}

#[test]
fn every_request_reads_back_as_it_was_written() {
    let new = |source| {
        Request::CreateWorkspace(NewWorkspace {
            project: project(),
            source,
            base: Some("develop".to_owned()),
            name: Some("Bach".to_owned()),
            prompt: Some("fix the thing".to_owned()),
        })
    };
    check_all(
        &[
            Request::Status,
            Request::Cutover(CutoverRequest::DryRun),
            Request::Stop,
            Request::ListProjects,
            Request::AddProject { path: path() },
            Request::CloneProject {
                repository: "psoldunov/concierge".to_owned(),
                destination: Some(path()),
            },
            Request::RemoveProject { project: project() },
            Request::ListWorkspaces {
                project: Some(project()),
                archived: true,
            },
            new(SourceRequest::PullRequest { number: 7 }),
            Request::RenameWorkspace {
                workspace: workspace(),
                name: Some("Brahms".to_owned()),
                branch: None,
            },
            Request::ProposeName {
                workspace: workspace(),
                prompt: "make it fast".to_owned(),
            },
            Request::SetColumn {
                workspace: workspace(),
                column: BoardColumn::InReview,
                before: Some(workspace()),
            },
            Request::SetPinned {
                workspace: workspace(),
                pinned: true,
            },
            Request::ArchiveWorkspace {
                workspace: workspace(),
            },
            Request::RestoreWorkspace {
                workspace: workspace(),
            },
            Request::DeleteWorkspace {
                workspace: workspace(),
            },
            Request::WriteScripts {
                workspace: workspace(),
                scripts: Scripts {
                    setup: Some("just setup".to_owned()),
                    ..Scripts::default()
                },
            },
            Request::WriteInfisical {
                workspace: workspace(),
                infisical: Some(Infisical {
                    project_id: "p".to_owned(),
                    environment: "dev".to_owned(),
                    path: None,
                    recursive: Some(true),
                    site_url: None,
                    project_name: None,
                }),
            },
            Request::SetPersonalSetting {
                project: project(),
                setting: PersonalSetting::BranchPrefix(Some("me/".to_owned())),
            },
            Request::SubscribeWorkspaces,
            Request::SubscribeWorkspace {
                workspace: workspace(),
            },
            Request::Unsubscribe {
                subscription: RequestId(3),
            },
            Request::Review(ReviewRequest::AppFocused { workspace: None }),
            Request::StartSession(new_session(Some(ThinkingLevel::Low))),
            Request::SendMessage {
                session: session(),
                message: message(),
                how: SendHow::Steer,
            },
            Request::InterruptSession { session: session() },
            Request::Metrics,
            Request::SubscribeSession { session: session() },
        ],
        "type",
        request_tag,
    );
}

#[test]
fn every_phase_6_request_reads_back_as_it_was_written() {
    check_all(
        &[
            Request::CloseSession { session: session() },
            Request::BranchSession {
                session: session(),
                at: TimelineSeq(4),
            },
            Request::SetSessionModel {
                session: session(),
                model: None,
            },
            Request::SetSessionThinking {
                session: session(),
                thinking: Some(ThinkingLevel::Max),
            },
            Request::RenameSession {
                session: session(),
                name: "Parser".to_owned(),
            },
            Request::MarkRead { session: session() },
            Request::AnswerApproval {
                session: session(),
                request: "perm-1".to_owned(),
                answer: ApprovalAnswer::AllowForSession,
            },
            Request::AnswerQuestion {
                session: session(),
                request: "perm-2".to_owned(),
                answer: QuestionAnswer::Replies {
                    replies: vec![QuestionReply {
                        picked: vec!["parser".to_owned()],
                        ..QuestionReply::default()
                    }],
                },
            },
            Request::EditQueue {
                session: session(),
                queue: vec![message(), Message::text("and the docs")],
            },
            Request::ResumeQueue { session: session() },
            Request::ReadTimeline {
                session: session(),
                before: Some(TimelineSeq(101)),
                after: None,
                limit: 100,
            },
            Request::ListHarnesses,
            Request::ProbeHarnesses,
            Request::ListModels,
            Request::SetPermissionMode {
                workspace: workspace(),
                mode: Some(PermissionMode::ReadOnly),
            },
            Request::SetBranchName {
                workspace: workspace(),
                name: "me/parser".to_owned(),
            },
        ],
        "type",
        request_tag,
    );
}

#[test]
fn every_source_of_a_new_workspace_reads_back() {
    for source in [
        SourceRequest::DefaultBranch,
        SourceRequest::Branch {
            name: "feature".to_owned(),
            duplicate: false,
        },
        SourceRequest::PullRequest { number: 7 },
        SourceRequest::Issue {
            repo: Some("octocat/demo".to_owned()),
            number: 12,
        },
        SourceRequest::IssueLink {
            title: "Crash".to_owned(),
            url: "https://linear.app/x".to_owned(),
        },
    ] {
        let json = serde_json::to_value(&source).unwrap();
        assert_eq!(
            serde_json::from_value::<SourceRequest>(json).unwrap(),
            source
        );
    }
}

const fn response_tag(response: &Response) -> &'static str {
    match response {
        Response::Done => "done",
        Response::Status { .. } => "status",
        Response::Cutover(_) => "cutover",
        Response::Projects { .. } => "projects",
        Response::Project { .. } => "project",
        Response::Workspaces { .. } => "workspaces",
        Response::Workspace { .. } => "workspace",
        Response::Archived { .. } => "archived",
        Response::WorkspacesSubscribed { .. } => "workspaces_subscribed",
        Response::WorkspaceSubscribed { .. } => "workspace_subscribed",
        Response::SessionStarted { .. } => "session_started",
        Response::Session { .. } => "session",
        Response::Sent { .. } => "sent",
        Response::Closed { .. } => "closed",
        Response::Timeline { .. } => "timeline",
        Response::Harnesses { .. } => "harnesses",
        Response::Models { .. } => "models",
        Response::SessionSubscribed { .. } => "session_subscribed",
        Response::Metrics { .. } => "metrics",
        Response::Terminal(_) => "terminal",
        Response::Review(_) => "review",
        // Phase 15's own tags: `settings_round_trip.rs` checks them.
        Response::Settings(_) => "settings",
        Response::ChatTab(_) => "chat_tab",
        Response::Agent(_) => "agent",
        Response::Control(_) => "control",
        Response::Sync(_) => "sync",
        Response::Integrations(_) => "integrations",
    }
}

#[test]
fn every_response_reads_back_as_it_was_written() {
    check_all(
        &[
            Response::Done,
            Response::Status {
                status: DaemonStatus {
                    product: Product::development(),
                    version: "0.1.0".to_owned(),
                    pid: 42,
                    places: Places::under(Path::new("/tmp/next")),
                },
            },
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
                notices: vec![Notice::SetupSkipped],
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

const fn update_tag(update: &Update) -> &'static str {
    match update {
        Update::ProjectChanged { .. } => "project_changed",
        Update::ProjectRemoved { .. } => "project_removed",
        Update::WorkspaceChanged { .. } => "workspace_changed",
        Update::WorkspaceRemoved { .. } => "workspace_removed",
        Update::Detail { .. } => "detail",
        Update::HarnessesChanged { .. } => "harnesses_changed",
        Update::SessionsChanged { .. } => "sessions_changed",
        Update::SessionChanges { .. } => "session_changes",
        Update::SessionResync { .. } => "session_resync",
        Update::TerminalFrame { .. } => "terminal_frame",
        Update::Review(_) => "review",
        Update::Agent(_) => "agent",
        Update::Control(_) => "control",
        Update::Sync(_) => "sync",
        Update::Integrations(_) => "integrations",
        // Phase 15's own tags: `settings_round_trip.rs` checks them.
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
            Update::WorkspaceChanged { summary: summary() },
            Update::WorkspaceRemoved {
                workspace: workspace(),
            },
            Update::Detail {
                detail: Box::new(detail()),
            },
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

const fn failure_tag(failure: &Failure) -> &'static str {
    match failure {
        Failure::InvalidRequest { .. } => "invalid_request",
        Failure::Unsupported => "unsupported",
        Failure::Internal => "internal",
        Failure::Cutover(_) => "cutover",
        Failure::UnknownProject { .. } => "unknown_project",
        Failure::UnknownWorkspace { .. } => "unknown_workspace",
        Failure::UnknownSubscription => "unknown_subscription",
        Failure::WorkspaceBusy { .. } => "workspace_busy",
        Failure::NotARepository { .. } => "not_a_repository",
        Failure::NotRepositoryRoot { .. } => "not_repository_root",
        Failure::ProjectHasWorkspaces { .. } => "project_has_workspaces",
        Failure::CloneDestinationExists { .. } => "clone_destination_exists",
        Failure::GhUnavailable => "gh_unavailable",
        Failure::GhFailed { .. } => "gh_failed",
        Failure::GitFailed { .. } => "git_failed",
        Failure::BranchNotFound { .. } => "branch_not_found",
        Failure::BranchCheckedOut { .. } => "branch_checked_out",
        Failure::BranchExists { .. } => "branch_exists",
        Failure::BranchPinned { .. } => "branch_pinned",
        Failure::InvalidBranchName { .. } => "invalid_branch_name",
        Failure::InvalidName { .. } => "invalid_name",
        Failure::BaseBranchMissing => "base_branch_missing",
        Failure::PullRequestNotFound { .. } => "pull_request_not_found",
        Failure::PullRequestFromFork { .. } => "pull_request_from_fork",
        Failure::IssueNotFound { .. } => "issue_not_found",
        Failure::DestinationExists { .. } => "destination_exists",
        Failure::AlreadyArchived => "already_archived",
        Failure::NotArchived => "not_archived",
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
        Failure::Sync(_) => "sync",
        Failure::Integrations(_) => "integrations",
        // Phase 15's own tags: `settings_round_trip.rs` checks them.
        Failure::Settings(_) => "settings",
    }
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "the exhaustive fixture is clearest as one list of every protocol failure"
)]
fn every_failure_reads_back_as_it_was_written() {
    check_all(
        &[
            Failure::InvalidRequest {
                field: "name".to_owned(),
            },
            Failure::Unsupported,
            Failure::Internal,
            Failure::Cutover(CutoverFailure::WrongChannel {
                channel: ensemblr_core::product::Channel::Dev,
            }),
            Failure::UnknownProject { project: project() },
            Failure::UnknownWorkspace {
                workspace: workspace(),
            },
            Failure::UnknownSubscription,
            Failure::WorkspaceBusy {
                workspace: workspace(),
            },
            Failure::NotARepository { path: path() },
            Failure::NotRepositoryRoot {
                path: path().join("src"),
                root: path(),
            },
            Failure::ProjectHasWorkspaces { count: 2 },
            Failure::CloneDestinationExists { path: path() },
            Failure::GhUnavailable,
            Failure::GhFailed {
                command: GhCommand::PrView,
                status: Some(1),
            },
            Failure::GitFailed {
                command: GitCommand::WorktreeAdd,
                status: None,
            },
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
            Failure::PullRequestFromFork { number: 8 },
            Failure::IssueNotFound { number: 9 },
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
            },
            Failure::TurnRunning,
            Failure::UnknownPrompt {
                request: "perm-9".to_owned(),
            },
            Failure::InvalidReply {
                problem: ReplyProblem::OneAnswer,
            },
            Failure::NotNameable,
            Failure::Review(ReviewFailure::DiscardStale),
        ],
        "code",
        failure_tag,
    );
}

const fn notice_tag(notice: &Notice) -> &'static str {
    match notice {
        Notice::BaseRefreshSkipped { .. } => "base_refresh_skipped",
        Notice::ForkedFromLocalBase => "forked_from_local_base",
        Notice::NoBaseBranch => "no_base_branch",
        Notice::BranchKept { .. } => "branch_kept",
        Notice::SetupSkipped => "setup_skipped",
        Notice::ArchiveScriptFailed { .. } => "archive_script_failed",
        Notice::ArchivedChangesNotApplied => "archived_changes_not_applied",
        Notice::NameKept => "name_kept",
        // Phase 15's own tags: `settings_round_trip.rs` checks them.
        Notice::Settings(_) => "settings",
    }
}

#[test]
fn every_notice_reads_back_as_it_was_written() {
    check_all(
        &[
            Notice::BaseRefreshSkipped {
                reason: RefreshSkip::Offline,
            },
            Notice::ForkedFromLocalBase,
            Notice::NoBaseBranch,
            Notice::BranchKept {
                reason: KeptBecause::Adopted,
            },
            Notice::SetupSkipped,
            Notice::ArchiveScriptFailed { status: Some(2) },
            Notice::ArchivedChangesNotApplied,
            Notice::NameKept,
        ],
        "code",
        notice_tag,
    );
}

const fn session_change_tag(change: &SessionChange) -> &'static str {
    match change {
        SessionChange::Begin { .. } => "begin",
        SessionChange::Append { .. } => "append",
        SessionChange::Entry { .. } => "entry",
        SessionChange::Summary { .. } => "summary",
        SessionChange::Detail { .. } => "detail",
    }
}

#[test]
fn every_session_change_reads_back_as_it_was_written() {
    check_all(
        &[
            SessionChange::Begin {
                block: 4,
                kind: LiveKind::Thinking,
            },
            SessionChange::Append {
                block: 4,
                text: "the parser [[t:12]]".to_owned(),
            },
            SessionChange::Entry {
                entry: entry(
                    5,
                    EntryKind::TaskList {
                        items: vec![TaskItem {
                            content: "Write the parser".to_owned(),
                            status: TaskStatus::InProgress,
                            active_form: "Writing the parser".to_owned(),
                        }],
                    },
                ),
                completes: Some(4),
            },
            SessionChange::Summary {
                summary: session_summary(SessionState::Failed {
                    failure: TurnFailure::RateLimit { resets_at: None },
                }),
            },
            SessionChange::Detail {
                detail: Box::new(session_detail()),
            },
        ],
        "type",
        session_change_tag,
    );
}

#[test]
fn every_entry_kind_reads_back_as_it_was_written() {
    let kinds = [
        EntryKind::UserPrompt {
            text: message().text,
            steered: true,
            tokens: message().tokens,
            tray: message().tray,
            linked: vec![PathBuf::from("/home/user/code/sibling")],
            checkpoint: Some("0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d72".parse().unwrap()),
        },
        EntryKind::Text {
            text: "Done.".to_owned(),
            incomplete: true,
        },
        EntryKind::Thinking {
            text: "Hmm.".to_owned(),
            incomplete: false,
        },
        EntryKind::ToolCall {
            call: "call-1".to_owned(),
            tool: "Read".to_owned(),
            input: serde_json::json!({"file_path": "src/lib.rs"}),
        },
        EntryKind::ToolResult {
            call: "call-1".to_owned(),
            output: "pub fn parse() {}".to_owned(),
            is_error: false,
            truncated: true,
        },
        EntryKind::SubagentStarted {
            call: "call-3".to_owned(),
            description: "Find the callers".to_owned(),
        },
        EntryKind::SubagentEnded {
            call: "call-3".to_owned(),
            outcome: SubagentOutcome::Completed,
            summary: "One caller.".to_owned(),
        },
        EntryKind::TaskList { items: vec![] },
        EntryKind::ApprovalRequested {
            request: "perm-1".to_owned(),
            tool: "Bash".to_owned(),
            input: serde_json::json!({"command": "cargo clean"}),
            reason: AskReason::ApprovalRequired,
        },
        EntryKind::ApprovalWithdrawn {
            request: "perm-1".to_owned(),
        },
        EntryKind::ApprovalAnswered {
            request: "perm-1".to_owned(),
            answer: ApprovalAnswer::Deny,
        },
        EntryKind::ToolRefused {
            request: "perm-3".to_owned(),
            tool: "Write".to_owned(),
            reason: RefuseReason::ReadOnly,
        },
        EntryKind::QuestionAsked {
            request: "perm-2".to_owned(),
            questions: vec![question()],
        },
        EntryKind::QuestionAnswered {
            request: "perm-2".to_owned(),
            answers: vec![Some("parser".to_owned())],
            declined: false,
        },
        EntryKind::Plan {
            title: "Parser".to_owned(),
            path: ".context/plans/20261025-1400-parser.md".to_owned(),
            revision: 2,
            markdown: "# Parser\n".to_owned(),
        },
        EntryKind::PlanDecided {
            decision: PlanDecision::HandedOff { to: session() },
        },
        EntryKind::Notice {
            notice: SessionNotice::SteerQueued,
        },
        EntryKind::Failure {
            failure: TurnFailure::Interrupted,
        },
    ];
    check_all(&kinds, "type", EntryKind::code);
}

#[test]
fn frames_carry_their_id_and_their_outcome() {
    let request = ClientFrame {
        id: RequestId(9),
        request: Request::Status,
    };
    assert_eq!(
        serde_json::to_value(&request).unwrap(),
        serde_json::json!({"id": 9, "request": {"type": "status"}})
    );
    round_trip(
        &ServerFrame::Response {
            id: RequestId(9),
            outcome: Outcome::Err(Failure::Unsupported),
        },
        "frame",
        "response",
    );
    round_trip(
        &ServerFrame::Response {
            id: RequestId(10),
            outcome: Outcome::Ok(Response::Done),
        },
        "frame",
        "response",
    );
    round_trip(
        &ServerFrame::Update {
            subscription: RequestId(9),
            update: Update::WorkspaceRemoved {
                workspace: workspace(),
            },
        },
        "frame",
        "update",
    );
}

/// Phase 8 made the first prompt and a sent message a `Message`, which a
/// client on the old version never sends (the handshake refuses it); what
/// is left out of the new shapes still reads with its default.
#[test]
fn what_phase_8_added_defaults_when_left_out() {
    let start: Request = serde_json::from_value(serde_json::json!({
        "type": "start_session", "workspace": workspace(), "model": "fake/mix-a",
        "prompt": {"text": "go"},
    }))
    .unwrap();
    let send: Request = serde_json::from_value(serde_json::json!({
        "type": "send_message", "session": session(), "message": {"text": "continue"},
    }))
    .unwrap();
    let read: Request = serde_json::from_value(serde_json::json!({
        "type": "read_timeline", "session": session(), "before": null, "limit": 100,
    }))
    .unwrap();
    let column: Request = serde_json::from_value(serde_json::json!({
        "type": "set_column", "workspace": workspace(), "column": "done",
    }))
    .unwrap();
    let page: TimelinePage =
        serde_json::from_value(serde_json::json!({"entries": [], "more": true})).unwrap();
    let prompt: TimelineEntry = serde_json::from_value(serde_json::json!({
        "seq": 1, "turn": 1, "at": 0, "parent_call": null,
        "kind": {"type": "user_prompt", "text": "go"},
    }))
    .unwrap();

    assert_eq!(start, Request::StartSession(new_session(None)));
    assert_eq!(
        send,
        Request::SendMessage {
            session: session(),
            message: Message::text("continue"),
            how: SendHow::Auto,
        }
    );
    assert!(matches!(read, Request::ReadTimeline { after: None, .. }));
    assert!(matches!(column, Request::SetColumn { before: None, .. }));
    assert!(!page.more_after);
    assert_eq!(
        prompt.kind,
        EntryKind::UserPrompt {
            text: "go".to_owned(),
            steered: false,
            tokens: Vec::new(),
            tray: Vec::new(),
            linked: Vec::new(),
            checkpoint: None,
        }
    );
}

const fn chat_tab_tag(request: &ChatTabRequest) -> &'static str {
    match request {
        ChatTabRequest::StoreAttachment { .. } => "store_attachment",
        ChatTabRequest::SearchFiles { .. } => "search_files",
        ChatTabRequest::MoveSession { .. } => "move_session",
    }
}

#[test]
fn every_chat_tab_request_and_answer_reads_back_as_it_was_written() {
    let requests = [
        ChatTabRequest::StoreAttachment {
            workspace: workspace(),
            source: AttachmentSource::Workspace {
                path: PathBuf::from("src/lib.rs"),
            },
        },
        ChatTabRequest::SearchFiles {
            workspace: workspace(),
            query: "libr".to_owned(),
            limit: 50,
        },
        ChatTabRequest::MoveSession {
            session: session(),
            before: None,
        },
    ];
    for request in requests {
        let tag = chat_tab_tag(&request);
        let request = Request::ChatTab(request);
        round_trip(&request, "type", "chat_tab");
        round_trip(&request, "chat_tab", tag);
    }
    let sources = [
        (
            AttachmentSource::External {
                path: PathBuf::from("/tmp/paste-1.png"),
                remove_after: true,
            },
            "external",
        ),
        (
            AttachmentSource::Text {
                text: "cargo test\n".to_owned(),
                kind: AttachmentKind::TerminalSelection,
                name: "Run · dev-server.txt".to_owned(),
            },
            "text",
        ),
    ];
    for (source, tag) in sources {
        round_trip(&source, "from", tag);
    }
    let matches = Response::ChatTab(ChatTabResponse::FileMatches {
        matches: vec![FileMatch {
            path: PathBuf::from("src/lib.rs"),
            dir: false,
            positions: vec![4, 5, 6],
        }],
        state: IndexState::Capped { cap: 200_000 },
    });
    round_trip(&matches, "chat_tab", "file_matches");
    round_trip(
        &AttachmentProblem::Unreadable {
            path: PathBuf::from("/tmp/gone.png"),
        },
        "problem",
        "unreadable",
    );
    round_trip(&IndexState::Building, "state", "building");
    let refused = Failure::Attachment {
        problem: AttachmentProblem::TooLarge {
            bytes: 60_000_000,
            cap: 52_428_800,
        },
    };
    assert_eq!(failure_tag(&refused), "attachment");
    round_trip(&refused, "code", "attachment");
}

#[test]
fn every_readiness_reads_back_as_it_was_written() {
    let tag = |readiness: &Readiness| match readiness {
        Readiness::Ready { .. } => "ready",
        Readiness::Unprobed => "unprobed",
        Readiness::NotInstalled => "not_installed",
        Readiness::NotExecutable { .. } => "not_executable",
        Readiness::VersionUnreadable => "version_unreadable",
        Readiness::NotSignedIn => "not_signed_in",
        Readiness::NoModels => "no_models",
        Readiness::ProbeTimedOut => "probe_timed_out",
    };
    check_all(
        &[
            Readiness::Ready {
                version: "2.1.309".to_owned(),
                untested: true,
            },
            Readiness::Unprobed,
            Readiness::NotInstalled,
            Readiness::NotExecutable { path: path() },
            Readiness::VersionUnreadable,
            Readiness::NotSignedIn,
            Readiness::NoModels,
            Readiness::ProbeTimedOut,
        ],
        "state",
        tag,
    );
}
