//! Phase 19 part C's wire tags (ADR 0194): the Move's requests, answers and
//! refusals read back as they were written, under the tags the clients and
//! daemons of this version agree on.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken sample"
)]

use std::path::PathBuf;

use ensemblr_core::activity::Activity;
use ensemblr_core::session::HarnessId;
use ensemblr_core::{
    BoardColumn, BranchName, EnvironmentId, Lifecycle, MoveId, MovedTo, NameState, Ownership,
    PermissionMode, ProjectId, SessionId, WorkspaceId, WorkspaceName,
};
use ensemblr_protocol::{
    BlobChunk, BlobHash, Failure, MoveBusy, MoveCheck, MoveFailure, MoveManifest, MovePrepared,
    MoveRequest, MoveResponse, MoveState, PendingArrival, Request, Response, SetupState, WorkState,
    WorkspaceSummary,
};
use serde_json::{Value, json};

use super::agent::round_trip;

const ID: &str = "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d6e";

fn mv() -> MoveId {
    ID.parse().unwrap()
}

fn workspace() -> WorkspaceId {
    ID.parse().unwrap()
}

fn environment() -> EnvironmentId {
    ID.parse().unwrap()
}

fn manifest() -> MoveManifest {
    MoveManifest {
        mv: mv(),
        workspace: workspace(),
        from: environment(),
        from_machine: "ravel".to_owned(),
        name: WorkspaceName::new("poulenc").unwrap(),
        branch: BranchName::new("octocat/poulenc").unwrap(),
        origin: "github.com/ensemblr-hq/ensemblr".to_owned(),
        origin_url: "git@github.com:ensemblr-hq/ensemblr.git".to_owned(),
        harnesses: vec![HarnessId::ClaudeCode, HarnessId::Codex],
        sessions: 3,
        size: 120_000_000,
        hash: BlobHash(
            "9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08".to_owned(),
        ),
        skipped: vec!["tmp/agent.sock".to_owned()],
    }
}

#[test]
fn every_move_request_reads_back_under_its_op() {
    let project: ProjectId = ID.parse().unwrap();
    let requests = [
        (
            MoveRequest::Check {
                workspace: workspace(),
            },
            "check",
        ),
        (
            MoveRequest::Prepare {
                workspace: workspace(),
                to: environment(),
            },
            "prepare",
        ),
        (
            MoveRequest::Read {
                mv: mv(),
                offset: 8_388_608,
                len: 8_388_608,
            },
            "read",
        ),
        (MoveRequest::Finish { mv: mv() }, "finish"),
        (MoveRequest::Abandon { mv: mv() }, "abandon"),
        (MoveRequest::Status { mv: mv() }, "status"),
        (
            MoveRequest::Receive {
                manifest: Box::new(manifest()),
                project,
            },
            "receive",
        ),
        (
            MoveRequest::Write {
                mv: mv(),
                offset: 0,
                bytes: "AAEC".to_owned(),
            },
            "write",
        ),
        (MoveRequest::Apply { mv: mv() }, "apply"),
        (MoveRequest::Commit { mv: mv() }, "commit"),
        (MoveRequest::Discard { mv: mv() }, "discard"),
        (MoveRequest::Pending, "pending"),
    ];
    for (request, op) in requests {
        let json = round_trip(&Request::Move(request));
        assert_eq!((&json["type"], &json["op"]), (&json!("move"), &json!(op)));
    }
}

#[test]
fn every_move_answer_reads_back_under_its_name() {
    let answers = [
        (
            MoveResponse::Checked(MoveCheck {
                busy: vec![MoveBusy::Setup],
                harnesses: vec![HarnessId::Pi],
                estimate: 42,
                limit: 4_294_967_296,
                origin: None,
            }),
            "checked",
        ),
        (
            MoveResponse::Prepared(Box::new(MovePrepared {
                manifest: manifest(),
                chunk: 8_388_608,
            })),
            "prepared",
        ),
        (MoveResponse::Chunk(BlobChunk::new(16, &[0, 255])), "chunk"),
        (MoveResponse::Finished, "finished"),
        (MoveResponse::Abandoned, "abandoned"),
        (
            MoveResponse::State {
                state: MoveState::Reclaimed,
            },
            "state",
        ),
        (MoveResponse::Receiving { chunk: 8_388_608 }, "receiving"),
        (MoveResponse::Received { received: 64 }, "received"),
        (
            MoveResponse::Applied {
                worktree: PathBuf::from("/tmp/root/workspaces/concierge/poulenc"),
            },
            "applied",
        ),
        (MoveResponse::Discarded, "discarded"),
        (
            MoveResponse::Pending {
                arrivals: vec![PendingArrival {
                    manifest: manifest(),
                    applied: true,
                }],
            },
            "pending",
        ),
    ];
    for (answer, name) in answers {
        let json = round_trip(&Response::Move(answer));
        assert_eq!(
            (&json["type"], &json["answer"]),
            (&json!("move"), &json!(name))
        );
    }
}

#[test]
fn a_commit_answers_with_the_workspace_as_the_target_lists_it() {
    let json = round_trip(&Response::Move(MoveResponse::Committed(
        Box::new(summary()),
    )));

    assert_eq!(json["answer"], "committed");
    assert_eq!(json["moved_to"], Value::Null);
}

/// A summary with nothing set but what a Move's tests read.
fn summary() -> WorkspaceSummary {
    WorkspaceSummary {
        pickup: None,
        id: workspace(),
        project: ID.parse().unwrap(),
        name: WorkspaceName::new("poulenc").unwrap(),
        naming: NameState::default(),
        branch: BranchName::new("octocat/poulenc").unwrap(),
        ownership: Ownership::Cut,
        base: None,
        column: BoardColumn::InProgress,
        rank: String::new(),
        pinned: false,
        locked: false,
        lifecycle: Lifecycle::Live,
        state: WorkState::Ready,
        setup: SetupState::NotRun,
        changes: None,
        permission_mode: PermissionMode::WorkspaceTrusted,
        activity: Activity::default(),
        pr: None,
        pr_number: None,
        moved_to: None,
        children: Vec::new(),
        asked_from_another_machine: false,
        running: Vec::new(),
        linear_issue: None,
        issue_page: None,
    }
}

#[test]
fn a_held_workspace_reads_as_moving() {
    assert_eq!(round_trip(&WorkState::Moving), json!("moving"));
}

#[test]
fn a_summary_from_a_daemon_before_moves_has_no_place_it_went() {
    let summary = summary();
    assert_eq!(summary.moved_to, None);

    let moved = WorkspaceSummary {
        moved_to: Some(MovedTo {
            environment: environment(),
            machine: "ravel".to_owned(),
            mv: mv(),
        }),
        ..summary
    };
    let json = round_trip(&moved);

    assert_eq!(json["moved_to"]["machine"], "ravel");
}

#[test]
fn every_busy_reason_reads_back_under_its_name() {
    let session: SessionId = ID.parse().unwrap();
    let reasons = [
        (MoveBusy::Turn { session }, "turn"),
        (MoveBusy::Queued { session, count: 2 }, "queued"),
        (
            MoveBusy::RunScript {
                name: "dev".to_owned(),
            },
            "run_script",
        ),
        (MoveBusy::Setup, "setup"),
        (
            MoveBusy::Job {
                label: "cargo test".to_owned(),
            },
            "job",
        ),
    ];
    for (reason, name) in reasons {
        assert_eq!(round_trip(&reason)["busy"], name);
    }
}

#[test]
fn every_state_reads_back_as_its_word() {
    for (state, word) in [
        (MoveState::Prepared, "prepared"),
        (MoveState::Finished, "finished"),
        (MoveState::Abandoned, "abandoned"),
        (MoveState::Expired, "expired"),
        (MoveState::Reclaimed, "reclaimed"),
        (MoveState::Unknown, "unknown"),
    ] {
        assert_eq!(round_trip(&state), json!(word));
    }
}

#[test]
fn every_refusal_reads_back_with_its_numbers() {
    let branch = BranchName::new("octocat/poulenc").unwrap();
    let refusals = [
        (
            MoveFailure::Busy {
                busy: vec![MoveBusy::Setup],
            },
            "busy",
        ),
        (
            MoveFailure::Moving {
                workspace: workspace(),
            },
            "moving",
        ),
        (MoveFailure::NotLive, "not_live"),
        (MoveFailure::NoRemote, "no_remote"),
        (MoveFailure::SameEnvironment, "same_environment"),
        (
            MoveFailure::TooLarge {
                size: 5,
                limit: 4,
                largest: vec![("bundle".to_owned(), 3)],
            },
            "too_large",
        ),
        (MoveFailure::DiskFull { needed: 9, free: 1 }, "disk_full"),
        (MoveFailure::AlreadyHere, "already_here"),
        (
            MoveFailure::BranchDiverged {
                branch: branch.clone(),
            },
            "branch_diverged",
        ),
        (
            MoveFailure::BranchCheckedOut {
                branch,
                at: PathBuf::from("/tmp/other"),
            },
            "branch_checked_out",
        ),
        (
            MoveFailure::BaseMissing {
                commit: "abc123".to_owned(),
            },
            "base_missing",
        ),
        (
            MoveFailure::NamesCollide {
                first: ".context/A.md".to_owned(),
                second: ".context/a.md".to_owned(),
            },
            "names_collide",
        ),
        (MoveFailure::OutOfOrder { expected: 8 }, "out_of_order"),
        (MoveFailure::HashMismatch, "hash_mismatch"),
        (MoveFailure::Expired, "expired"),
        (MoveFailure::Unknown, "unknown"),
        (MoveFailure::Committed, "committed"),
        (
            MoveFailure::Failed {
                reason: "git failed".to_owned(),
            },
            "failed",
        ),
    ];
    for (refusal, name) in refusals {
        let json = round_trip(&Failure::Move(refusal));
        assert_eq!(
            (&json["code"], &json["problem"]),
            (&json!("move"), &json!(name))
        );
    }
}

#[test]
fn a_too_large_refusal_names_what_is_biggest() {
    let json = round_trip(&Failure::Move(MoveFailure::TooLarge {
        size: 5_000,
        limit: 4_000,
        largest: vec![
            ("bundle".to_owned(), 3_000),
            (".context/data".to_owned(), 2_000),
        ],
    }));

    assert_eq!(
        json,
        json!({
            "code": "move",
            "problem": "too_large",
            "size": 5_000,
            "limit": 4_000,
            "largest": [["bundle", 3_000], [".context/data", 2_000]],
        })
    );
}
