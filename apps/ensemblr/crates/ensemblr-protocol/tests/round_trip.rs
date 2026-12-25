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
use ensemblr_core::forge::{Forge, ForgeCapabilities};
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
    Severity, Source, ThinkingLevel, WorkspaceId, WorkspaceName, WorktreeId, WorktreeName,
    WorktreeState,
};
use ensemblr_protocol::{
    AttachmentProblem, AttachmentSource, BranchInfo, Capture, ChangeTotals, ChatTabRequest,
    ChatTabResponse, ClientFrame, ContextUsage, CutoverFailure, CutoverRequest, CutoverResponse,
    DaemonMetrics, DaemonStatus, Failure, FileChange, FileMatch, FileStatus, ForgeInfo,
    ForkedBecause, GhCommand, GitCommand, GlabCommand, HarnessInfo, IndexState, IssueInfo,
    KeptBecause, LineCounts, LiveBlock, LiveKind, McpServerInfo, NewSession, NewWorkspace, Notice,
    Outcome, PendingApproval, PendingQuestion, ProjectInfo, PullRequestInfo, PullRequestState,
    QuestionAnswer, QuestionReply, QueuedMessage, Readiness, RefreshSkip, ReplyProblem, Request,
    RequestId, Response, ResumeProblem, ReviewFailure, ReviewRequest, ReviewResponse, ReviewUpdate,
    SavedSummary, ServerFrame, SessionChange, SessionDetail, SessionState, SessionSummary,
    SessionView, SetupState, SlashCommandInfo, SourceRequest, TimelinePage, TimelinePrompt, Update,
    WatchState, WorkState, WorkspaceDetail, WorkspaceSummary, WorktreeSummary,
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
        root_identity: ensemblr_core::cutover::CutoverRootIdentity::default(),
        config_digest: ConfigDigest::of(b"{}"),
        config: ensemblr_core::cutover::CutoverConfig::default(),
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
        activity: ensemblr_protocol::ActivityBrief {
            background: 1,
            goal: Some(ensemblr_protocol::GoalStatus::Active),
            stale: false,
        },
        depth: 1,
        parent: Some("0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d71".parse().unwrap()),
        worktree: Some(worktree()),
        context: Some(ContextUsage {
            used: 12_000,
            window: 200_000,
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
            preview: None,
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
            prompt_id: None,
            message: message(),
            parked: true,
        }],
        models: vec![model()],
        commands: vec![SlashCommandInfo {
            name: "review".to_owned(),
            description: "Review the diff".to_owned(),
        }],
        tools: Some(vec!["Read".to_owned()]),
        mcp_servers: Some(vec![McpServerInfo::named("ensemblr", "connected")]),
        mode: PermissionMode::ApprovalRequired,
        branch_of: Some(BranchOrigin {
            session: session(),
            at: TimelineSeq(4),
        }),
        can_branch: true,
        plan: None,
        linked: Vec::new(),
        links_pending: false,
        activity: activity::activity(),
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
                prompt_id: None,
                continued_by: None,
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
        remote: Some("ensemblr-hq/ensemblr".to_owned()),
        path: path(),
        cloned: false,
        origin: Some("github.com/ensemblr-hq/ensemblr".to_owned()),
        origin_url: Some("git@github.com:ensemblr-hq/ensemblr.git".to_owned()),
        forge: Some(ForgeInfo {
            forge: Forge::Github,
            host: "github.com".to_owned(),
            path: "ensemblr-hq/ensemblr".to_owned(),
            web_url: "https://github.com/ensemblr-hq/ensemblr".to_owned(),
            capabilities: ForgeCapabilities::default(),
        }),
    }
}

fn worktree() -> WorktreeId {
    "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d90".parse().unwrap()
}

fn worktree_summary() -> WorktreeSummary {
    WorktreeSummary {
        id: worktree(),
        name: WorktreeName::new("parser").unwrap(),
        branch: BranchName::new("octocat/bach--parser").unwrap(),
        path: Some("/work/bach/parser".into()),
        state: WorktreeState::Live,
        ahead: Some(2),
        behind: None,
        dirty: Some(1),
        sessions: 1,
        working: 0,
    }
}

/// Returns a Workspace summary for wire round-trip tests.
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
        locked: false,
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
        pr_number: Some(93),
        moved_to: None,
        children: vec![worktree_summary()],
        asked_from_another_machine: false,
        running: Vec::new(),
        linear_issue: None,
    }
}

#[test]
fn a_summary_from_a_daemon_older_than_the_asker_mark_reads_as_asked_here() {
    let mut value = serde_json::to_value(summary()).unwrap();
    value
        .as_object_mut()
        .unwrap()
        .remove("asked_from_another_machine");
    let read: WorkspaceSummary = serde_json::from_value(value).unwrap();
    assert!(!read.asked_from_another_machine);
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

/// Returns Codex, ready at a tested version.
fn harness() -> HarnessInfo {
    HarnessInfo {
        harness: HarnessId::Codex,
        readiness: Readiness::Ready {
            version: "0.163.0".to_owned(),
            fit: ensemblr_protocol::VersionFit::Tested,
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
        prompt_id: None,
        id: None,
        workspace: workspace(),
        model: Some("fake/mix-a".to_owned()),
        thinking,
        prompt: Some(Message::text("go")),
        modes: None,
        linked: Vec::new(),
        worktree: None,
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

macro_rules! tag_fn {
    ($name:ident($value:ident: $type:ty) { $($pattern:pat => $tag:literal),+ $(,)? }) => {
        pub(super) const fn $name($value: &$type) -> &'static str {
            match $value {
                $($pattern => $tag),+
            }
        }
    };
}

#[path = "round_trip/activity.rs"]
mod activity;
#[path = "round_trip/events.rs"]
mod events;
#[path = "round_trip/replies.rs"]
mod replies;
#[path = "round_trip/requests.rs"]
mod requests;

#[test]
fn a_summary_from_a_daemon_without_the_pull_request_number_still_reads() {
    let mut json = serde_json::to_value(summary()).unwrap();
    json.as_object_mut().unwrap().remove("pr_number");
    let read: WorkspaceSummary = serde_json::from_value(json).unwrap();
    assert_eq!(read.pr_number, None);
    assert_eq!(read.pr, summary().pr);
}

#[test]
fn a_summary_from_a_daemon_that_sent_plan_usage_and_cost_still_loads() {
    let summary = session_summary(SessionState::Idle);
    let mut old = serde_json::to_value(&summary).unwrap();
    let fields = old.as_object_mut().unwrap();
    fields.insert("cost_micros".to_owned(), serde_json::json!(890_000));
    fields.insert(
        "plan".to_owned(),
        serde_json::json!({"windows": [
            {"window": "five_hour", "percent": null, "resets_at": 1_700_000_360_000_i64}
        ]}),
    );

    let loaded: SessionSummary = serde_json::from_value(old).unwrap();

    assert_eq!(loaded, summary);
}

#[test]
fn phase_23_session_problem_and_continue_round_trip_and_default_for_older_summaries() {
    use ensemblr_core::failure::{ContinueBy, DetailSource, FailureDetail, StartCause};
    use ensemblr_protocol::{ContinueAt, ProblemKind, ResumeProblem, SessionProblem};

    let summary = session_summary(SessionState::Idle);
    let older = serde_json::to_value(&summary).unwrap();
    assert!(older.get("problem").is_none());
    assert!(older.get("continue_at").is_none());
    assert_eq!(
        serde_json::from_value::<SessionSummary>(older).unwrap(),
        summary
    );
    for (kind, tag, by) in [
        (
            ProblemKind::StartFailed {
                cause: StartCause::Program,
            },
            "start_failed",
            ContinueBy::User,
        ),
        (
            ProblemKind::ResumeFailed {
                reason: ResumeProblem::Refused,
            },
            "resume_failed",
            ContinueBy::Afk,
        ),
    ] {
        round_trip(&kind, "code", tag);
        let with_problem = SessionSummary {
            problem: Some(SessionProblem {
                kind,
                detail: FailureDetail::new(DetailSource::Stderr, "Failed", None),
            }),
            continue_at: Some(ContinueAt { at: 30_000, by }),
            ..summary.clone()
        };
        let value = serde_json::to_value(&with_problem).unwrap();
        assert_eq!(
            serde_json::from_value::<SessionSummary>(value).unwrap(),
            with_problem
        );
    }
}

/// Older summaries omit the timestamp, and a live silence preserves it.
#[test]
fn session_summary_round_trips_unresponsive_since() {
    let summary = session_summary(SessionState::Running);
    let value = serde_json::to_value(&summary).unwrap();
    assert!(value.get("unresponsive_since").is_none());
    assert_eq!(
        serde_json::from_value::<SessionSummary>(value).unwrap(),
        summary
    );

    let silent = SessionSummary {
        unresponsive_since: Some(123_456),
        ..summary
    };
    let value = serde_json::to_value(&silent).unwrap();
    assert_eq!(value["unresponsive_since"], 123_456);
    assert_eq!(
        serde_json::from_value::<SessionSummary>(value).unwrap(),
        silent
    );
}

/// Older summaries omit the automation, and one an automation started keeps it.
#[test]
fn session_summary_round_trips_started_by_automation() {
    let summary = session_summary(SessionState::Running);
    let value = serde_json::to_value(&summary).unwrap();
    assert!(value.get("started_by_automation").is_none());

    let started = SessionSummary {
        started_by_automation: Some(ensemblr_core::AutomationRef {
            project: "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d72".parse().unwrap(),
            automation: ensemblr_core::AutomationName::new("nightly").unwrap(),
            run: "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d73".parse().unwrap(),
        }),
        ..summary
    };
    let value = serde_json::to_value(&started).unwrap();
    assert_eq!(
        serde_json::from_value::<SessionSummary>(value).unwrap(),
        started
    );
}
