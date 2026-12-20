//! Phase 11's wire: every `agent` request, answer, update and code
//! survives a round trip through its shared enum, under the tags step 0
//! froze, and what phase 11 added to the shared types defaults when an
//! older client leaves it out.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside #[test] functions fail the test on a broken sample"
)]

use std::path::PathBuf;

use ensemblr_core::checkpoint::TurnId;
use ensemblr_core::links::LinkProblem;
use ensemblr_core::message::Message;
use ensemblr_core::modes::{ModeChange, SessionModes};
use ensemblr_core::plan::{PlanRecord, PlanState};
use ensemblr_core::queue::{JobId, JobOwner};
use ensemblr_core::{HarnessId, SessionId, WorkspaceId};
use ensemblr_protocol::{
    AgentFailure, AgentRequest, AgentResponse, AgentUpdate, AttachmentProblem, CheckpointInfo,
    CheckpointPreview, Failure, FileChange, FileStatus, JobDetail, JobHistory, JobState, JobUsage,
    JobView, NewSession, PastOutcome, PastRun, PlanAnswer, Request, Response, SessionDetail,
    SessionState, SessionSummary, Update,
};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

fn id<T: std::str::FromStr>(last: u8) -> T
where
    T::Err: std::fmt::Debug,
{
    format!("0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d{last:02x}")
        .parse()
        .expect("a sample id")
}

/// `value` as JSON, which reads back as itself.
fn round_trip<T: Serialize + DeserializeOwned + PartialEq + std::fmt::Debug>(value: &T) -> Value {
    let written = serde_json::to_value(value).expect("it serializes");
    let read: T = serde_json::from_value(written.clone()).expect("it reads back");
    assert_eq!(&read, value);
    written
}

fn plan() -> PlanRecord {
    PlanRecord {
        path: ".context/plans/20261025-1400-parser.md".to_owned(),
        title: "Parser".to_owned(),
        revision: 1,
        state: PlanState::Pending,
    }
}

/// A queue job view for the round-trip tests.
///
/// # Returns
///
/// The view.
fn job() -> JobView {
    JobView {
        id: id::<JobId>(0x70),
        owner: JobOwner::Workspace {
            workspace: id::<WorkspaceId>(0x6f),
        },
        session: Some(id::<SessionId>(0x71)),
        label: "cargo test".to_owned(),
        command: "cargo test -p ensemblr-policy".to_owned(),
        state: JobState::Queued { position: 2 },
        queued_at: 1_761_400_000_000,
        log: ".context/compute-queue/0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d70.log".to_owned(),
    }
}

#[test]
fn every_agent_request_reads_back_under_its_tag() {
    let session = id::<SessionId>(0x71);
    let workspace = id::<WorkspaceId>(0x6f);
    let turn = id::<TurnId>(0x72);
    let requests = [
        (
            AgentRequest::SetSessionModes {
                session,
                change: ModeChange::Plan(true),
            },
            "set_session_modes",
        ),
        (
            AgentRequest::AnswerPlan {
                session,
                answer: PlanAnswer::Approve {
                    message: Some(Message::text("go")),
                },
                revision: Some(2),
            },
            "answer_plan",
        ),
        (AgentRequest::ReadPlan { session }, "read_plan"),
        (
            AgentRequest::ListCheckpoints {
                workspace,
                session: None,
            },
            "list_checkpoints",
        ),
        (
            AgentRequest::PreviewCheckpoint { workspace, turn },
            "preview_checkpoint",
        ),
        (
            AgentRequest::RestoreCheckpoint {
                workspace,
                turn,
                branch: true,
            },
            "restore_checkpoint",
        ),
        (
            AgentRequest::SetLinkedDirectories {
                session,
                dirs: vec![PathBuf::from("/home/user/code/sibling")],
            },
            "set_linked_directories",
        ),
        (AgentRequest::ListLinkedRecents, "list_linked_recents"),
        (AgentRequest::ListJobs, "list_jobs"),
        (AgentRequest::SubscribeQueue, "subscribe_queue"),
        (AgentRequest::JobDetail { job: job().id }, "job_detail"),
        (AgentRequest::CancelJob { job: job().id }, "cancel_job"),
        (AgentRequest::StartJobNow { job: job().id }, "start_job_now"),
    ];
    for (request, tag) in requests {
        assert_eq!(request.subscribes(), tag == "subscribe_queue");
        let written = round_trip(&Request::Agent(request));
        assert_eq!(
            (&written["type"], &written["agent"]),
            (&json!("agent"), &json!(tag))
        );
    }
    for (answer, tag) in [
        (PlanAnswer::Refine, "refine"),
        (PlanAnswer::HandOff { model: None }, "hand_off"),
    ] {
        assert_eq!(round_trip(&answer)["answer"], tag);
    }
}

#[test]
fn every_agent_answer_reads_back_under_its_tag() {
    let turn = id::<TurnId>(0x72);
    let responses = [
        (
            AgentResponse::Modes {
                modes: SessionModes {
                    plan: false,
                    afk: true,
                },
            },
            "modes",
        ),
        (
            AgentResponse::PlanAnswered { opened: None },
            "plan_answered",
        ),
        (
            AgentResponse::Plan {
                plan: plan(),
                markdown: "# Parser\n".to_owned(),
            },
            "plan",
        ),
        (
            AgentResponse::Checkpoints {
                checkpoints: vec![CheckpointInfo {
                    turn,
                    session: None,
                    prompt: "Fix the parser".to_owned(),
                    at: 1_761_400_000_000,
                    files: Some(3),
                }],
            },
            "checkpoints",
        ),
        (
            AgentResponse::Preview {
                preview: CheckpointPreview {
                    files: vec![FileChange {
                        path: "src/lib.rs".to_owned(),
                        status: FileStatus::Modified,
                        lines: None,
                    }],
                    commits_since: 1,
                },
            },
            "preview",
        ),
        (
            AgentResponse::Restored {
                backup: turn,
                files: 3,
                branched: None,
            },
            "restored",
        ),
        (
            AgentResponse::Linked {
                dirs: Vec::new(),
                pending: true,
            },
            "linked",
        ),
        (AgentResponse::Recents { dirs: Vec::new() }, "recents"),
        (AgentResponse::Jobs { jobs: vec![job()] }, "jobs"),
    ];
    for (response, tag) in responses {
        let written = round_trip(&Response::Agent(response));
        assert_eq!(
            (&written["type"], &written["agent"]),
            (&json!("agent"), &json!(tag))
        );
    }
}

#[test]
fn every_agent_update_and_code_reads_back_under_its_tag() {
    let update = round_trip(&Update::Agent(AgentUpdate::QueueChanged {
        jobs: vec![job()],
    }));
    assert_eq!(
        (&update["type"], &update["agent"]),
        (&json!("agent"), &json!("queue_changed"))
    );
    let failures = [
        AgentFailure::PlanReviewPending { session: id(0x71) },
        AgentFailure::TurnsRunning { running: 2 },
        AgentFailure::LinkedDirectoryInvalid {
            path: PathBuf::from("/"),
            reason: LinkProblem::Root,
        },
        AgentFailure::UnknownJob { job: job().id },
    ];
    for failure in failures {
        let written = round_trip(&Failure::Agent(failure));
        assert_eq!(written["code"], "agent");
        assert!(written["problem"].is_string(), "{written}");
    }
    for state in [
        JobState::Running {
            started_at: 1_761_400_000_000,
        },
        JobState::Exited { code: None },
        JobState::Cancelled,
    ] {
        assert!(round_trip(&state)["state"].is_string());
    }
    let outside = round_trip(&AttachmentProblem::FolderOutsideWorkspace {
        path: PathBuf::from("/home/user/code/sibling"),
    });
    assert_eq!(outside["problem"], "folder_outside_workspace");
}

#[test]
fn what_phase_11_added_defaults_when_left_out() {
    let session = id::<SessionId>(0x71);
    let workspace = id::<WorkspaceId>(0x6f);
    let summary = SessionSummary::new(
        session,
        workspace,
        HarnessId::Fake,
        None,
        SessionState::AwaitingPlanReview,
    );
    let mut written = round_trip(&summary);
    written.as_object_mut().expect("an object").remove("modes");
    let read: SessionSummary = serde_json::from_value(written).expect("a phase 8 summary reads");
    assert_eq!(read.modes, SessionModes::OFF);
    let detail: SessionDetail = serde_json::from_value(json!({
        "approvals": [], "questions": [], "queue": [], "models": [], "commands": [],
        "tools": null, "mcp_servers": null, "mode": "workspace-trusted", "branch_of": null,
        "can_branch": false,
    }))
    .expect("a phase 8 detail reads");
    assert_eq!(
        (detail.plan, detail.linked.len(), detail.links_pending),
        (None, 0, false)
    );
    let new: NewSession =
        serde_json::from_value(json!({ "workspace": workspace })).expect("a phase 8 open reads");
    assert_eq!((new.modes, new.linked.len()), (None, 0));
}

#[test]
fn every_phase_11_notice_reads_back_under_its_code() {
    use ensemblr_core::checkpoint::CheckpointProblem;
    use ensemblr_core::timeline::SessionNotice;

    let notices = [
        (SessionNotice::PlanSubmitted, "plan_submitted"),
        (
            SessionNotice::CheckpointFailed {
                problem: CheckpointProblem::TimedOut,
            },
            "checkpoint_failed",
        ),
        (
            SessionNotice::CheckpointRestored { turn: id(0x72) },
            "checkpoint_restored",
        ),
        (
            SessionNotice::LinkedDirectoriesApplied,
            "linked_directories_applied",
        ),
        (
            SessionNotice::ModesChanged {
                modes: SessionModes {
                    plan: true,
                    afk: false,
                },
                before: SessionModes::OFF,
            },
            "modes_changed",
        ),
    ];
    for (notice, code) in notices {
        assert_eq!(round_trip(&notice)["code"], code);
    }
}

#[test]
fn job_detail_round_trips_history_and_live_usage() {
    for outcome in [
        PastOutcome::Exited { code: Some(0) },
        PastOutcome::Exited { code: None },
        PastOutcome::Cancelled,
    ] {
        let detail = JobDetail {
            job: job().id,
            worktree: Some("worker".to_owned()),
            dir: Some("crates/daemon".to_owned()),
            history: JobHistory {
                runs: 2,
                typical_ms: Some(250),
                last: Some(PastRun {
                    outcome,
                    duration_ms: 500,
                    ended_at: 1000,
                }),
            },
            usage: Some(JobUsage {
                cpu_percent: Some(125.5),
                rss_bytes: 4096,
                processes: 3,
            }),
        };
        let value = round_trip(&Response::Agent(AgentResponse::JobDetail(detail)));
        assert_eq!(value["agent"], "job_detail");
    }
}
