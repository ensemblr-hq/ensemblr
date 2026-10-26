//! Workspaces moving between two Ensemblr Machines through one Sync
//! server, all in temporary directories (the phase 16 plan's §4.4): a
//! move with uncommitted files that resumes the same Harness session, a
//! busy holder, a lease that times out, a Collaborator in Approval
//! required, both apps on one Account, and isolation.
//!
//! They need A's engine and B's hand-over, so they run on the merged tree:
//! the orchestrator drops the `#[ignore]`s once both are in.

#[allow(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod support;
mod sync_e2e {
    pub(crate) mod machines;
}

use std::fs;
use std::time::Duration;

use ensemblr_client::{LeaseView, SessionState};
use ensemblr_core::EmailAddress;
use ensemblr_fake_harness::FakeCall;
use ensemblr_fake_harness::harness::SessionStart;
use ensemblr_server::testing::TestServer;
use support::git_out;
use sync_e2e::machines::{EMAIL, Machine, Pair, runtime};

const MERGED: &str = "needs A's engine and B's hand-over: runs on the merged tree";

/// The Harness session ids each start in `calls` resumed.
fn resumed(calls: &[FakeCall]) -> Vec<ensemblr_base::SessionId> {
    calls
        .iter()
        .filter_map(|call| match call {
            FakeCall::Start(SessionStart::Resume(id)) => Some(*id),
            _ => None,
        })
        .collect()
}

/// The Harness session ids each start in `calls` began.
fn started(calls: &[FakeCall]) -> Vec<ensemblr_base::SessionId> {
    calls
        .iter()
        .filter_map(|call| match call {
            FakeCall::Start(SessionStart::New(id)) => Some(*id),
            _ => None,
        })
        .collect()
}

#[test]
#[ignore = "needs A's engine and B's hand-over: runs on the merged tree"]
fn a_workspace_moves_with_its_files_branch_and_session_and_resumes_there() {
    let _ = MERGED;
    let server = TestServer::start();
    runtime().block_on(async {
        let pair = Pair::start(&server).await;
        let a_worktree = pair.worktree(&pair.a).await;
        let session = pair
            .a
            .client
            .start_session(pair.workspace, "fake/hello", "start")
            .await
            .unwrap()
            .id;
        // What the turn leaves: a commit, an edit and a new file, not committed.
        fs::write(a_worktree.join("README.md"), "demo, edited\n").unwrap();
        fs::write(a_worktree.join("notes.txt"), "uncommitted\n").unwrap();
        pair.a
            .until(|_| (!started(&pair.a.journal.calls()).is_empty()).then_some(()))
            .await;

        pair.map_on_b().await;
        pair.b
            .client
            .move_here(pair.workspace, false)
            .await
            .unwrap();
        pair.b
            .lease_until(pair.workspace, |lease| *lease == LeaseView::Here)
            .await;
        pair.a
            .lease_until(pair.workspace, |lease| {
                matches!(lease, LeaseView::Elsewhere { .. })
            })
            .await;

        let b_worktree = pair.worktree(&pair.b).await;
        for file in ["README.md", "notes.txt"] {
            assert_eq!(
                fs::read(a_worktree.join(file)).unwrap(),
                fs::read(b_worktree.join(file)).unwrap(),
                "{file}"
            );
        }
        assert_eq!(
            git_out(&a_worktree, &["rev-parse", "HEAD"]),
            git_out(&b_worktree, &["rev-parse", "HEAD"])
        );
        assert_eq!(
            git_out(&b_worktree, &["diff", "--cached", "--name-only"]),
            ""
        );

        pair.b
            .client
            .send_message(session, "carry on")
            .await
            .unwrap();
        let first = started(&pair.a.journal.calls());
        pair.b
            .until(|_| (!resumed(&pair.b.journal.calls()).is_empty()).then_some(()))
            .await;
        assert_eq!(
            resumed(&pair.b.journal.calls()),
            first,
            "B resumes A's session"
        );
    });
}

#[test]
#[ignore = "needs A's engine and B's hand-over: runs on the merged tree"]
fn a_message_waits_for_a_busy_holder_and_runs_after_it_releases() {
    let server = TestServer::start();
    runtime().block_on(async {
        let pair = Pair::start(&server).await;
        let session = pair
            .a
            .client
            .start_session(pair.workspace, "fake/long", "work a while")
            .await
            .unwrap()
            .id;
        pair.map_on_b().await;
        pair.b
            .client
            .move_here(pair.workspace, false)
            .await
            .unwrap();
        pair.b
            .lease_until(pair.workspace, |lease| {
                matches!(lease, LeaseView::Asking { .. })
            })
            .await;
        tokio::time::sleep(Duration::from_secs(3)).await;
        pair.a
            .lease_until(pair.workspace, |lease| *lease == LeaseView::Here)
            .await;

        pair.a.client.interrupt_session(session).await.unwrap();
        pair.b
            .lease_until(pair.workspace, |lease| *lease == LeaseView::Here)
            .await;
        let summaries = pair.a.client.subscribe_workspaces().await.unwrap();
        let state = support::sessions::session_in(summaries.sessions(), session)
            .map(|summary| summary.state);
        assert_eq!(state, Some(SessionState::Idle));
    });
}

#[test]
#[ignore = "needs A's engine and B's hand-over: runs on the merged tree"]
fn stop_it_and_move_here_stops_the_holders_turn() {
    let server = TestServer::start();
    runtime().block_on(async {
        let pair = Pair::start(&server).await;
        pair.a
            .client
            .start_session(pair.workspace, "fake/long", "work a while")
            .await
            .unwrap();
        pair.map_on_b().await;
        pair.b.client.move_here(pair.workspace, true).await.unwrap();
        pair.b
            .lease_until(pair.workspace, |lease| *lease == LeaseView::Here)
            .await;
    });
}

#[test]
#[ignore = "needs A's engine and B's hand-over: runs on the merged tree"]
fn a_lease_that_times_out_keeps_the_holders_later_changes_as_an_orphaned_ref() {
    let server = TestServer::start();
    let runtime = runtime();
    let (mut pair, late) = runtime.block_on(async {
        let mut pair = Pair::start(&server).await;
        pair.a
            .client
            .start_session(pair.workspace, "fake/hello", "start")
            .await
            .unwrap();
        pair.map_on_b().await;
        // An idle part goes up ten seconds after the turn.
        tokio::time::sleep(Duration::from_secs(12)).await;
        let a_worktree = pair.worktree(&pair.a).await;
        let late = a_worktree.join("late.txt");
        fs::write(&late, "after the last part\n").unwrap();
        pair.a.stop().await;
        (pair, late)
    });
    server.clock.advance(Duration::from_secs(91));
    server.sweep_turns();
    runtime.block_on(async {
        pair.b
            .client
            .move_here(pair.workspace, false)
            .await
            .unwrap();
        pair.b
            .lease_until(pair.workspace, |lease| *lease == LeaseView::Here)
            .await;
        let b_worktree = pair.worktree(&pair.b).await;
        assert!(!b_worktree.join("late.txt").exists(), "B has A's last part");

        pair.a.restart().await;
        let view = pair
            .b
            .until(|overview| {
                overview
                    .workspaces
                    .iter()
                    .find(|view| view.workspace == pair.workspace && !view.orphaned.is_empty())
                    .cloned()
            })
            .await;
        let orphan = &view.orphaned[0].name;
        assert!(orphan.starts_with(&format!("refs/ensemblr/orphaned/{}/", pair.workspace)));
        let a_worktree = pair.worktree(&pair.a).await;
        let kept = git_out(&a_worktree, &["show", &format!("{orphan}:late.txt")]);
        assert_eq!(kept, "after the last part");
        assert!(late.exists(), "nothing is lost on A");
    });
}

#[test]
#[ignore = "needs A's engine and B's hand-over: runs on the merged tree"]
fn a_collaborator_shares_the_lease_and_starts_in_approval_required() {
    let server = TestServer::start();
    runtime().block_on(async {
        let pair = Pair::start(&server).await;
        // Another Account, with its own Machine.
        let other = "grace@example.com";
        let sent = server.request_code(other);
        assert_eq!(sent.status, 200, "{sent:?}");
        let collaborator = Machine::start(
            ensemblr_daemon::Config {
                places: ensemblr_core::paths::Places::under(
                    &pair.fixture.temp.path().join("c/dirs"),
                ),
                ..pair.fixture.config()
            },
            50.0,
        )
        .await;
        let address = format!("http://{}", server.address());
        let email = EmailAddress::parse(other).unwrap();
        collaborator
            .client
            .request_sign_in_code(address.clone(), email.clone())
            .await
            .unwrap();
        collaborator
            .client
            .sign_in(address, email.clone(), server.code_for(other), None)
            .await
            .unwrap();

        let view = pair
            .a
            .client
            .invite_collaborator(pair.workspace, email)
            .await
            .unwrap();
        assert_eq!(view.collaborators.len(), 1);
        collaborator
            .until(|overview| {
                overview
                    .workspaces
                    .iter()
                    .any(|view| view.workspace == pair.workspace)
                    .then_some(())
            })
            .await;
        collaborator
            .client
            .move_here(pair.workspace, false)
            .await
            .unwrap();
        let held = pair
            .a
            .lease_until(pair.workspace, |lease| {
                matches!(lease, LeaseView::Elsewhere { .. })
            })
            .await;
        let LeaseView::Elsewhere { machine } = held.lease else {
            unreachable!()
        };
        assert_eq!(
            machine.email.as_ref().map(EmailAddress::as_str),
            Some(other)
        );
        let workspaces = collaborator
            .client
            .list_workspaces(None, false)
            .await
            .unwrap();
        let mode = workspaces
            .iter()
            .find(|summary| summary.id == pair.workspace)
            .map(|summary| summary.permission_mode);
        assert_eq!(
            mode,
            Some(ensemblr_core::PermissionMode::ApprovalRequired),
            "a Collaborator's Workspace starts in Approval required"
        );
    });
}

#[test]
#[ignore = "needs A's engine and B's hand-over: runs on the merged tree"]
fn a_concierge_machine_of_the_same_account_sees_none_of_ensemblrs_leases() {
    let server = TestServer::start();
    let concierge = server.sign_in(EMAIL, support_machine(9));
    runtime().block_on(async {
        let pair = Pair::start(&server).await;
        pair.a
            .client
            .start_session(pair.workspace, "fake/hello", "start")
            .await
            .unwrap();
        pair.a
            .lease_until(pair.workspace, |lease| *lease == LeaseView::Here)
            .await;
    });
    let turns = server.get("/v1/turns", Some(&concierge));
    assert_eq!(turns.status, 200, "{turns:?}");
    let listed = turns.body["turns"].as_array().map_or(0, Vec::len);
    assert_eq!(listed, 0, "Concierge's Machine lists no Workspace lease");
}

#[test]
fn every_place_a_sync_test_uses_is_in_its_temporary_directory() {
    let fixture = support::Fixture::new();
    let config = fixture.config();
    let top = fixture.temp.path();
    for place in [
        config.places.data_dir.clone(),
        config.places.config_dir.clone(),
        config.places.workspaces(),
        config.places.database(),
    ] {
        assert!(
            place.starts_with(top),
            "{} is outside the test's directory",
            place.display()
        );
    }
}

/// A Machine id for a Machine the test signs in by hand.
fn support_machine(n: u128) -> ensemblr_core::MachineId {
    ensemblr_server::testing::machine(n)
}
