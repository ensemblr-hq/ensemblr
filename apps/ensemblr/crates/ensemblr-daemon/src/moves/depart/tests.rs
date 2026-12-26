//! The source's side of a Move, against a state with one live Workspace.

use std::time::Duration;

use ensemblr_core::{EnvironmentId, Lifecycle, MoveId};
use ensemblr_protocol::{MoveBusy, MoveFailure, MoveState, WorkState};
use sha2::{Digest as _, Sha256};

use super::{abandon, check, finish, package, prepare, read, status, sweep_leftovers};
use crate::moves::hold::fixture::{Fixture, git};
use crate::moves::pack::{Kind, Reader};
use crate::moves::{HOLD_EXPIRES, hold};
use crate::state::Running;

fn elsewhere() -> EnvironmentId {
    EnvironmentId::from_uuid(uuid::Uuid::from_u128(99))
}

/// Makes the setup script look as if it runs in the Workspace.
fn setup_runs(fixture: &Fixture) {
    let task = tokio::spawn(std::future::pending::<()>());
    fixture.shared.state.setups().insert(
        fixture.workspace,
        Running {
            task: task.abort_handle(),
        },
    );
}

fn live_and_unheld(fixture: &Fixture) {
    let records = fixture.shared.state.records();
    let entry = records.workspaces.get(&fixture.workspace).unwrap();
    assert_eq!(entry.workspace.lifecycle, Lifecycle::Live);
    assert_eq!(entry.work, WorkState::Ready);
    assert_eq!(hold::holding(&fixture.shared, fixture.workspace), None);
}

#[tokio::test]
async fn prepare_on_a_busy_workspace_leaves_it_live_unheld_and_ready() {
    let fixture = Fixture::new();
    setup_runs(&fixture);

    let refused = prepare(&fixture.shared, fixture.workspace, elsewhere()).await;

    assert_eq!(
        refused.unwrap_err(),
        MoveFailure::Busy {
            busy: vec![MoveBusy::Setup]
        }
    );
    live_and_unheld(&fixture);
    assert!(
        !package::directory(&fixture.shared).exists()
            || std::fs::read_dir(package::directory(&fixture.shared))
                .unwrap()
                .next()
                .is_none(),
        "no package was written"
    );
}

#[tokio::test]
async fn prepare_refuses_before_holding_what_cannot_move() {
    let fixture = Fixture::new();
    let own = crate::environment::facts(&fixture.shared).environment;

    let same = prepare(&fixture.shared, fixture.workspace, own).await;
    assert_eq!(same.unwrap_err(), MoveFailure::SameEnvironment);

    let unknown = prepare(
        &fixture.shared,
        ensemblr_core::WorkspaceId::from_uuid(uuid::Uuid::from_u128(77)),
        elsewhere(),
    )
    .await;
    assert_eq!(unknown.unwrap_err(), MoveFailure::NotLive);

    fixture
        .shared
        .state
        .records_mut()
        .workspaces
        .get_mut(&fixture.workspace)
        .unwrap()
        .work = WorkState::Creating;
    let creating = prepare(&fixture.shared, fixture.workspace, elsewhere()).await;
    assert_eq!(creating.unwrap_err(), MoveFailure::NotLive);
    fixture
        .shared
        .state
        .records_mut()
        .workspaces
        .get_mut(&fixture.workspace)
        .unwrap()
        .work = WorkState::Ready;

    git(&fixture.root, &["remote", "remove", "origin"]);
    let no_remote = prepare(&fixture.shared, fixture.workspace, elsewhere()).await;
    assert_eq!(no_remote.unwrap_err(), MoveFailure::NoRemote);
    live_and_unheld(&fixture);
}

#[tokio::test]
async fn a_held_workspace_cannot_be_prepared_or_checked_again() {
    let fixture = Fixture::new();
    hold::hold(
        &fixture.shared,
        fixture.workspace,
        crate::state::Held {
            mv: MoveId::from_uuid(uuid::Uuid::from_u128(1)),
            to: elsewhere(),
            before: WorkState::Ready,
            package: None,
            touched: tokio::time::Instant::now(),
        },
    )
    .unwrap();
    let moving = MoveFailure::Moving {
        workspace: fixture.workspace,
    };

    let again = prepare(&fixture.shared, fixture.workspace, elsewhere()).await;
    let checked = check(&fixture.shared, fixture.workspace).await;

    assert_eq!(again.unwrap_err(), moving);
    assert_eq!(checked.unwrap_err(), moving);
}

#[tokio::test]
async fn check_says_what_is_busy_and_where_the_project_came_from_and_holds_nothing() {
    let fixture = Fixture::new();
    setup_runs(&fixture);

    let checked = check(&fixture.shared, fixture.workspace).await.unwrap();

    assert_eq!(checked.busy, vec![MoveBusy::Setup]);
    assert_eq!(checked.origin.as_deref(), Some("github.com/acme/demo"));
    assert_eq!(checked.limit, crate::moves::MOVE_MOST);
    assert!(checked.harnesses.is_empty(), "the fake isn't listed");
    assert_eq!(hold::holding(&fixture.shared, fixture.workspace), None);
}

#[tokio::test]
async fn a_move_unknown_here_has_no_state_and_nothing_to_read_finish_or_abandon() {
    let fixture = Fixture::new();
    let mv = MoveId::from_uuid(uuid::Uuid::from_u128(5));

    assert_eq!(status(&fixture.shared, mv), Ok(MoveState::Unknown));
    assert_eq!(
        read(&fixture.shared, mv, 0, 10).await.unwrap_err(),
        MoveFailure::Unknown
    );
    assert_eq!(
        finish(&fixture.shared, mv).await.unwrap_err(),
        MoveFailure::Unknown
    );
    assert_eq!(
        abandon(&fixture.shared, mv).await.unwrap_err(),
        MoveFailure::Unknown
    );
}

/// What `Read` hands out, all of it, a few bytes at a time.
async fn package_of(fixture: &Fixture, mv: MoveId, size: u64) -> Vec<u8> {
    let mut package = Vec::new();
    while (package.len() as u64) < size {
        let chunk = read(&fixture.shared, mv, package.len() as u64, 4096)
            .await
            .unwrap();
        assert_eq!(chunk.offset, package.len() as u64);
        package.extend(chunk.decode().unwrap());
    }
    package
}

#[tokio::test]
async fn a_prepared_package_reads_back_whole_with_its_hash_and_what_it_holds() {
    let fixture = Fixture::real();
    std::fs::write(fixture.worktree.join("new.txt"), "untracked\n").unwrap();

    let prepared = prepare(&fixture.shared, fixture.workspace, elsewhere())
        .await
        .unwrap();
    let manifest = &prepared.manifest;
    let package = package_of(&fixture, manifest.mv, manifest.size).await;

    assert_eq!(package.len() as u64, manifest.size);
    assert_eq!(
        manifest.hash.0,
        format!("{:x}", Sha256::digest(&package)),
        "the manifest's hash is the package's"
    );
    assert_eq!(manifest.origin, "github.com/acme/demo");
    assert_eq!(manifest.branch.as_str(), "dune");
    assert_eq!(manifest.sessions, 1);
    assert_eq!(fixture.work(), WorkState::Moving);
    assert_eq!(
        status(&fixture.shared, manifest.mv),
        Ok(MoveState::Prepared)
    );
    let mut reader = Reader::new(package.as_slice()).unwrap();
    let mut seen = Vec::new();
    while let Some(record) = reader.next_record().unwrap() {
        let mut body = Vec::new();
        reader.copy_body(&mut body).unwrap();
        seen.push((record.kind, record.name, body));
    }
    let names: Vec<_> = seen
        .iter()
        .map(|(kind, name, _)| (*kind, name.as_str()))
        .collect();
    assert_eq!(
        names,
        [
            (Kind::Bundle, "bundle"),
            (Kind::Context, "plans/p.md"),
            (Kind::State, "state.json"),
        ]
    );
    let bundle = &seen[0].2;
    assert!(bundle.starts_with(b"# v2 git bundle") || bundle.starts_with(b"# v3 git bundle"));
    assert_eq!(seen[1].2, b"plan\n");
}

#[tokio::test]
async fn reading_past_the_end_names_the_size_and_the_end_is_empty() {
    let fixture = Fixture::real();
    let prepared = prepare(&fixture.shared, fixture.workspace, elsewhere())
        .await
        .unwrap();
    let (mv, size) = (prepared.manifest.mv, prepared.manifest.size);

    let end = read(&fixture.shared, mv, size, 10).await.unwrap();
    let past = read(&fixture.shared, mv, size + 1, 10).await;

    assert_eq!(end.bytes, "");
    assert_eq!(
        past.unwrap_err(),
        MoveFailure::OutOfOrder { expected: size }
    );
}

#[tokio::test]
async fn abandon_leaves_the_source_exactly_as_it_was() {
    let fixture = Fixture::real();
    let head = git(&fixture.worktree, &["rev-parse", "HEAD"]);
    std::fs::write(fixture.worktree.join("README.md"), "changed\n").unwrap();
    let prepared = prepare(&fixture.shared, fixture.workspace, elsewhere())
        .await
        .unwrap();
    let mv = prepared.manifest.mv;
    let package = package::path_of(&fixture.shared, mv);
    assert!(package.exists());

    abandon(&fixture.shared, mv).await.unwrap();
    abandon(&fixture.shared, mv).await.unwrap();

    live_and_unheld(&fixture);
    assert!(!package.exists(), "the package is deleted");
    assert_eq!(status(&fixture.shared, mv), Ok(MoveState::Abandoned));
    assert_eq!(git(&fixture.worktree, &["rev-parse", "HEAD"]), head);
    assert_eq!(
        std::fs::read_to_string(fixture.worktree.join("README.md")).unwrap(),
        "changed\n"
    );
    assert_eq!(
        git(&fixture.worktree, &["branch", "--show-current"]),
        "dune"
    );
    assert_eq!(
        read(&fixture.shared, mv, 0, 10).await.unwrap_err(),
        MoveFailure::Unknown,
        "nothing is read after it"
    );
}

#[tokio::test]
async fn finish_archives_the_source_copy_and_marks_where_it_went_and_is_idempotent() {
    let fixture = Fixture::real();
    let prepared = prepare(&fixture.shared, fixture.workspace, elsewhere())
        .await
        .unwrap();
    let mv = prepared.manifest.mv;

    finish(&fixture.shared, mv).await.unwrap();
    finish(&fixture.shared, mv).await.unwrap();

    let (lifecycle, moved, work) = {
        let records = fixture.shared.state.records();
        let entry = records.workspaces.get(&fixture.workspace).unwrap();
        (
            entry.workspace.lifecycle,
            entry.workspace.moved_to.clone().unwrap(),
            entry.work,
        )
    };
    assert_eq!(lifecycle, Lifecycle::Archived);
    assert_eq!((moved.environment, moved.mv), (elsewhere(), mv));
    assert_eq!(work, WorkState::Ready);
    assert_eq!(hold::holding(&fixture.shared, fixture.workspace), None);
    assert_eq!(status(&fixture.shared, mv), Ok(MoveState::Finished));
    assert!(!fixture.worktree.exists());
    assert_eq!(
        git(&fixture.root, &["rev-parse", "--verify", "refs/heads/dune"]).len(),
        40,
        "the branch stays"
    );
    assert_eq!(
        abandon(&fixture.shared, mv).await.unwrap_err(),
        MoveFailure::Failed {
            reason: "the Move already finished".to_owned()
        }
    );
}

#[tokio::test]
async fn finish_refuses_what_started_since_prepare_and_keeps_the_hold() {
    let fixture = Fixture::real();
    let prepared = prepare(&fixture.shared, fixture.workspace, elsewhere())
        .await
        .unwrap();
    setup_runs(&fixture);

    let refused = finish(&fixture.shared, prepared.manifest.mv).await;

    assert_eq!(
        refused.unwrap_err(),
        MoveFailure::Busy {
            busy: vec![MoveBusy::Setup]
        }
    );
    assert_eq!(fixture.work(), WorkState::Moving);
    assert!(fixture.worktree.exists());
}

/// The clock is paused only after Prepare, which waits on threads: a paused
/// one would run ahead while it does.
#[tokio::test]
async fn a_hold_that_ran_out_is_expired_for_read_finish_and_status_and_the_source_is_live() {
    let fixture = Fixture::real();
    let prepared = prepare(&fixture.shared, fixture.workspace, elsewhere())
        .await
        .unwrap();
    let mv = prepared.manifest.mv;

    tokio::time::pause();
    tokio::time::advance(HOLD_EXPIRES + Duration::from_secs(1)).await;
    tokio::task::yield_now().await;

    live_and_unheld(&fixture);
    assert_eq!(status(&fixture.shared, mv), Ok(MoveState::Expired));
    assert_eq!(
        read(&fixture.shared, mv, 0, 10).await.unwrap_err(),
        MoveFailure::Expired
    );
    assert_eq!(
        finish(&fixture.shared, mv).await.unwrap_err(),
        MoveFailure::Expired
    );
    assert!(fixture.worktree.exists());
}

#[tokio::test]
async fn the_start_sweeps_packages_a_stopped_daemon_left_and_nothing_else() {
    let fixture = Fixture::new();
    let directory = package::directory(&fixture.shared);
    std::fs::create_dir_all(&directory).unwrap();
    std::fs::write(directory.join("old.pack"), "left").unwrap();
    std::fs::write(directory.join("note.txt"), "kept").unwrap();

    sweep_leftovers(&fixture.shared);

    assert!(!directory.join("old.pack").exists());
    assert!(directory.join("note.txt").exists());
}

#[tokio::test]
async fn a_status_the_ledger_cannot_read_is_a_failure_not_a_state() {
    let fixture = Fixture::new();
    fixture
        .shared
        .state
        .store()
        .local(|sql| {
            sql.execute("DROP TABLE moves_out", [])?;
            Ok(())
        })
        .unwrap();
    let mv = MoveId::from_uuid(uuid::Uuid::from_u128(1));

    assert_eq!(
        status(&fixture.shared, mv),
        Err(MoveFailure::Failed {
            reason: "the store failed".to_owned()
        })
    );
}

#[tokio::test]
async fn a_hold_that_ran_out_while_packing_leaves_no_package() {
    let fixture = Fixture::real();
    let shared = &fixture.shared;
    let mv = MoveId::from_uuid(uuid::Uuid::now_v7());
    let source = super::source_of(shared, fixture.workspace).unwrap();
    let origin = super::origin_of(shared, source.project).unwrap();
    let facts = crate::environment::facts(shared);

    let failure = super::pack_up(
        shared,
        fixture.workspace,
        (mv, elsewhere()),
        &source,
        (&facts, origin),
    )
    .await
    .unwrap_err();

    assert_eq!(failure, MoveFailure::Expired);
    assert!(!package::path_of(shared, mv).exists());
}
