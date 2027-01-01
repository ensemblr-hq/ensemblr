//! What a Session keeps of the notices of problems that didn't stop a
//! turn: a sub-agent's Session none, and a Session whose Connectors were
//! said down reads so from the store for its next Harness run.

use std::sync::Arc;

use ensemblr_core::HarnessId;
use ensemblr_core::checkpoint::CheckpointProblem;
use ensemblr_core::control::Lineage;
use ensemblr_core::failure::{ConnectorTrouble, WarningSource};
use ensemblr_core::modes::SessionModes;
use ensemblr_core::timeline::{EntryKind, SessionNotice, TurnFailure};
use ensemblr_protocol::{Response, SessionState};

use super::{Position, Publisher, Spawn};
use crate::control::ops::workspace::tests::fixture::Fixture;
use crate::hub::sessions::SessionFeed;
use crate::sessions::{connectors_said, normalize::Normalizer, recorded, timeline};
use crate::state::lock;

/// A publisher for a new Session in `fixture` at `depth`, in `state`.
pub(super) fn publisher(fixture: &Fixture, depth: u8, state: SessionState) -> Publisher {
    let id = fixture.session(
        Lineage {
            depth,
            ..Lineage::ROOT
        },
        SessionModes::OFF,
    );
    let shared = Arc::clone(&fixture.shared);
    let workspace = fixture.workspace;
    let (_, record) = recorded(&shared, id).unwrap();
    let feed = Arc::new(SessionFeed::new(id, workspace, record, state, false));
    shared.live.hub.put_session(Arc::clone(&feed));
    Publisher {
        shared,
        id,
        workspace,
        harness: HarnessId::Fake,
        pi_wired: false,
        since: std::time::Instant::now(),
        feed,
        normalizer: Normalizer::default(),
        changes: Vec::new(),
        seq: 0,
        turn: 1,
        turn_open: false,
        failed_turn: None,
        state,
        resumable: false,
        unkept: Vec::new(),
    }
}

/// Records a notice of each problem that doesn't stop a turn, then a
/// failed turn, through `out`.
async fn record_problems(out: &mut Publisher) {
    let notices = [
        SessionNotice::CompactionFailed,
        SessionNotice::ConnectorDown {
            name: "linear".to_owned(),
            trouble: ConnectorTrouble::NeedsSignIn,
        },
        SessionNotice::HarnessWarning {
            source: WarningSource::Hook,
            name: None,
        },
        SessionNotice::CheckpointFailed {
            problem: CheckpointProblem::Git,
        },
    ];
    for notice in notices {
        let kind = EntryKind::Notice {
            notice,
            detail: None,
        };
        out.record(kind, None).await;
    }
    let failure = EntryKind::Failure {
        failure: TurnFailure::Other,
        detail: None,
    };
    out.record(failure, None).await;
}

/// The kinds of the entries `out`'s Session recorded, in order.
async fn kinds(out: &Publisher) -> Vec<&'static str> {
    let Response::Timeline { page } =
        timeline::read(&out.shared, out.id, timeline::Page::Latest, 20)
            .await
            .unwrap()
    else {
        panic!("expected a timeline");
    };
    page.entries
        .into_iter()
        .map(|entry| entry.kind.code())
        .collect()
}

#[tokio::test]
async fn a_sub_agents_session_records_no_notice_of_a_problem_that_did_not_stop_its_turn() {
    let fixture = Fixture::new().await;
    for (depth, expected) in [
        (
            0,
            ["notice", "notice", "notice", "notice", "failure"].as_slice(),
        ),
        (1, ["failure"].as_slice()),
        (2, ["failure"].as_slice()),
    ] {
        let mut out = publisher(&fixture, depth, SessionState::Idle);
        record_problems(&mut out).await;
        assert_eq!(kinds(&out).await, expected, "depth {depth}");
    }
}

/// A Harness run of `out`'s Session, whose timeline ends at entry `seq`.
fn run_of(out: &Publisher, seq: u64) -> Spawn {
    Spawn {
        id: out.id,
        workspace: out.workspace,
        harness: HarnessId::Fake,
        worktree: std::path::PathBuf::new(),
        position: Position { seq, turn: 1 },
        resumable: false,
        can_branch: false,
        pi_wired: false,
        native_memory: true,
        since: std::time::Instant::now(),
    }
}

#[tokio::test]
async fn a_session_that_said_its_connectors_are_down_tells_its_next_harness_run() {
    let fixture = Fixture::new().await;
    let shared = &fixture.shared;
    let mut said = publisher(&fixture, 0, SessionState::Idle);
    let mut other = publisher(&fixture, 0, SessionState::Idle);
    record_problems(&mut said).await;
    let warning = EntryKind::Notice {
        notice: SessionNotice::HarnessWarning {
            source: WarningSource::Hook,
            name: None,
        },
        detail: None,
    };
    other.record(warning, None).await;

    assert!(connectors_said(shared, &run_of(&said, 5)));
    assert!(!connectors_said(shared, &run_of(&said, 0)));
    assert!(!connectors_said(shared, &run_of(&other, 1)));

    crate::sessions::flush_timeline(shared);
    lock(&shared.sessions.connectors_said).clear();
    assert!(
        connectors_said(shared, &run_of(&said, 5)),
        "after a restart"
    );
    assert!(
        !connectors_said(shared, &run_of(&other, 1)),
        "after a restart"
    );
}
