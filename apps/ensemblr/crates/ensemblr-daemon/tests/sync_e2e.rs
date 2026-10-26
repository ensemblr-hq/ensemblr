//! Workspaces moving between two Ensemblr Machines through one Sync
//! server, all in temporary directories (the phase 16 plan's §4.4): a
//! move with uncommitted files that resumes the same Harness session, a
//! busy holder, a lease that times out, a Collaborator in Approval
//! required, both apps on one Account, and isolation.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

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
use ensemblr_core::followup::Disposition;
use ensemblr_fake_harness::FakeCall;
use ensemblr_fake_harness::harness::SessionStart;
use ensemblr_server::testing::TestServer;
use support::git_out;
use support::sessions::{Follow, ended};
use sync_e2e::machines::{EMAIL, Machine, Pair, clone_on_github, runtime};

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

/// Whether the fake was sent `text`.
fn sent(calls: &[FakeCall], text: &str) -> bool {
    calls
        .iter()
        .any(|call| matches!(call, FakeCall::Send { text: sent, .. } if sent == text))
}

#[test]
fn a_workspace_moves_with_its_files_branch_and_session_and_resumes_there() {
    let server = TestServer::start();
    runtime().block_on(async {
        let mut pair = Pair::start(&server).await;
        let a_worktree = pair.worktree(&pair.a).await;
        let session = pair
            .a
            .client
            .start_session(pair.workspace, "fake/move-files", "edit the files")
            .await
            .unwrap()
            .id;
        let subscription = pair.a.client.subscribe_session(session).await.unwrap();
        let view = subscription.view().clone();
        let mut follow = Follow { subscription, view };
        follow.until_idle().await;
        drop(follow);
        assert_eq!(
            fs::read_to_string(a_worktree.join("README.md")).unwrap(),
            "demo, edited\n"
        );
        assert_eq!(
            fs::read_to_string(a_worktree.join("notes.txt")).unwrap(),
            "uncommitted\n"
        );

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
        assert_same_checkout(&a_worktree, &b_worktree, pair.workspace);

        // A is done with it; its writer has every row once it stops.
        pair.a.stop().await;
        let arrived = stored(&pair.a, session);
        assert!(!arrived.is_empty(), "A's turn left a timeline");

        // The fake keeps no transcript to move: B's learns A's sessions.
        let first = started(&pair.a.journal.calls());
        for id in &first {
            pair.b.journal.learn(*id);
        }
        pair.b
            .client
            .send_message(session, "carry on")
            .await
            .unwrap();
        pair.b
            .until(|_| (!resumed(&pair.b.journal.calls()).is_empty()).then_some(()))
            .await;
        assert_eq!(
            resumed(&pair.b.journal.calls()),
            first,
            "B resumes A's session"
        );

        // B's turn continues the timeline that arrived, writing over none of it.
        let last = u64::try_from(arrived.len()).unwrap();
        let subscription = pair.b.client.subscribe_session(session).await.unwrap();
        let view = subscription.view().clone();
        let mut follow = Follow { subscription, view };
        follow
            .until(|view| {
                ended(view.summary.state) && view.entries.iter().any(|entry| entry.seq.0 > last)
            })
            .await;
        drop(follow);
        pair.b.stop().await;
        let here = stored(&pair.b, session);
        assert!(here.len() > arrived.len(), "{} rows", here.len());
        assert_eq!(&here[..arrived.len()], arrived.as_slice());
        let seqs: Vec<u64> = here.iter().map(|(seq, _)| *seq).collect();
        let expected: Vec<u64> = (1..=u64::try_from(here.len()).unwrap()).collect();
        assert_eq!(seqs, expected);
    });
}

/// `session`'s rows in `machine`'s `timeline` table, in order: each seq
/// with its body. Read once its daemon stopped.
fn stored(machine: &Machine, session: ensemblr_core::SessionId) -> Vec<(u64, String)> {
    let store = rusqlite::Connection::open(machine.config.places.database()).unwrap();
    let mut select = store
        .prepare("SELECT seq, body FROM timeline WHERE session = ?1 ORDER BY seq")
        .unwrap();
    select
        .query_map([session.to_string()], |row| {
            Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
        })
        .unwrap()
        .map(|row| {
            let (seq, body) = row.unwrap();
            (u64::try_from(seq).unwrap(), body)
        })
        .collect()
}

/// Proves the complete transfer-eligible checkout arrived unchanged.
fn assert_same_checkout(
    a: &std::path::Path,
    b: &std::path::Path,
    workspace: ensemblr_core::WorkspaceId,
) {
    let files = |worktree: &std::path::Path| {
        git_out(
            worktree,
            &["ls-files", "--cached", "--others", "--exclude-standard"],
        )
        .lines()
        .map(ToOwned::to_owned)
        .collect::<Vec<_>>()
    };
    let a_files = files(a);
    assert_eq!(files(b), a_files, "the complete transfer-eligible tree");
    for file in &a_files {
        assert_eq!(
            fs::read(a.join(file)).unwrap(),
            fs::read(b.join(file)).unwrap(),
            "{file}"
        );
    }
    for (what, args) in [
        ("branch", &["branch", "--show-current"][..]),
        ("HEAD", &["rev-parse", "HEAD"][..]),
        (
            "unstaged state",
            &["status", "--porcelain=v2", "--untracked-files=all"][..],
        ),
    ] {
        assert_eq!(git_out(a, args), git_out(b, args), "{what}");
    }
    let checkpoint_prefix = format!("refs/ensemblr/checkpoints/{workspace}/");
    let checkpoints = |worktree: &std::path::Path| {
        git_out(
            worktree,
            &[
                "for-each-ref",
                "--format=%(refname) %(objectname)",
                checkpoint_prefix.as_str(),
            ],
        )
    };
    let a_checkpoints = checkpoints(a);
    assert!(
        !a_checkpoints.is_empty(),
        "A's turn created a checkpoint ref"
    );
    assert_eq!(checkpoints(b), a_checkpoints, "checkpoint refs");
}

#[test]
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
        let subscription = pair.a.client.subscribe_session(session).await.unwrap();
        let view = subscription.view().clone();
        let mut follow = Follow { subscription, view };
        follow
            .until(|view| view.summary.state == SessionState::Running)
            .await;
        pair.a.client.interrupt_session(session).await.unwrap();
        follow.until_idle().await;
        pair.map_on_b().await;
        let harness_session = session.to_string().parse().unwrap();
        pair.b.journal.learn(harness_session);
        pair.b
            .client
            .move_here(pair.workspace, false)
            .await
            .unwrap();
        pair.b
            .lease_until(pair.workspace, |lease| *lease == LeaseView::Here)
            .await;
        pair.a
            .client
            .move_here(pair.workspace, false)
            .await
            .unwrap();
        pair.a
            .lease_until(pair.workspace, |lease| *lease == LeaseView::Here)
            .await;
        pair.b
            .lease_until(pair.workspace, |lease| {
                matches!(lease, LeaseView::Elsewhere { .. })
            })
            .await;
        pair.a
            .client
            .send_message(session, "work a while longer")
            .await
            .unwrap();
        follow
            .until(|view| view.summary.state == SessionState::Running)
            .await;
        let disposition = pair
            .b
            .client
            .send_message(session, "continue on B")
            .await
            .unwrap();
        assert_eq!(disposition, Disposition::Queue);
        pair.b
            .lease_until(pair.workspace, |lease| {
                matches!(lease, LeaseView::Asking { .. })
            })
            .await;
        pair.a
            .lease_until(pair.workspace, |lease| *lease == LeaseView::Here)
            .await;
        assert!(
            !sent(&pair.b.journal.calls(), "continue on B"),
            "B must not run the parked message while A is busy"
        );

        pair.a.client.interrupt_session(session).await.unwrap();
        follow.until_idle().await;
        pair.b
            .lease_until(pair.workspace, |lease| *lease == LeaseView::Here)
            .await;
        pair.b
            .until(|_| {
                let calls = pair.b.journal.calls();
                (resumed(&calls).contains(&harness_session) && sent(&calls, "continue on B"))
                    .then_some(())
            })
            .await;
        assert!(
            sent(&pair.b.journal.calls(), "continue on B"),
            "B runs the message after the lease moves"
        );
        let summaries = pair.a.client.subscribe_workspaces().await.unwrap();
        let state = support::sessions::session_in(summaries.sessions(), session)
            .map(|summary| summary.state);
        assert_eq!(state, Some(SessionState::Idle));
    });
}

#[test]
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
fn a_collaborator_shares_the_lease_and_starts_in_approval_required() {
    let server = TestServer::start();
    runtime().block_on(async {
        let pair = Pair::start(&server).await;
        // A works in it first, so A holds the lease a Collaborator asks for.
        pair.a
            .client
            .start_session(pair.workspace, "fake/hello", "start")
            .await
            .unwrap();
        pair.a
            .lease_until(pair.workspace, |lease| *lease == LeaseView::Here)
            .await;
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
        // The Collaborator's own clone of the shared Project.
        let c_root = pair.fixture.temp.path().join("c/src/demo");
        clone_on_github(&pair.fixture, &c_root);
        collaborator
            .client
            .map_project(pair.project, c_root)
            .await
            .unwrap();
        collaborator
            .client
            .move_here(pair.workspace, false)
            .await
            .unwrap();
        // Once the Collaborator's Machine claims it, the server names its
        // Account.
        let held = pair
            .a
            .lease_until(pair.workspace, |lease| {
                matches!(lease, LeaseView::Elsewhere { machine } if machine.email.is_some())
            })
            .await;
        let LeaseView::Elsewhere { machine } = held.lease else {
            unreachable!()
        };
        assert_eq!(
            machine.email.as_ref().map(EmailAddress::as_str),
            Some(other)
        );
        collaborator
            .lease_until(pair.workspace, |lease| *lease == LeaseView::Here)
            .await;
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
fn a_concierge_machine_of_the_same_account_sees_none_of_ensemblrs_leases() {
    let server = TestServer::start();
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
    // Signed in once Ensemblr's Machine made the Account; the lease A took
    // is still the server's.
    let concierge = server.sign_in(EMAIL, support_machine(9));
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
