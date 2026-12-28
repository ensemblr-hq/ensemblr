//! The Move across two Environments (phase 19, part C3; ADR 0194), against
//! two real daemons in temporary directories, the second reached through a
//! route that is no socket of its own and that a test can cut. Each test
//! proves one sentence of the phase's "Move" line of Done when: a Move
//! carries the Workspace whole and its Session resumes; a Move is refused
//! while work runs; a Move that fails halfway leaves the source live; one
//! that fails after the source archived its copy is finished by the next
//! run, or given up when the user restored the source.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

mod kept_files;
mod world;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use crate::support::sessions::{ended, eventually};
use crate::support::{archive_folder, git, git_ok, git_out};
use ensemblr_client::move_workspace::{
    FinishedArrival, MoveError, MoveStep, finish_pending, move_workspace,
};
use ensemblr_core::followup::SendHow;
use ensemblr_core::message::Message;
use ensemblr_core::{Lifecycle, WorkspaceId};
use ensemblr_fake_harness::FakeCall;
use ensemblr_harness::SessionStart;
use ensemblr_protocol::{
    MoveBusy, MoveFailure, SessionState, StartTerminal, WorkState, WorkspaceSummary,
};
use world::{Env, Pair, Snapshot};

/// A Move nobody cancels.
static KEEP_GOING: AtomicBool = AtomicBool::new(false);

/// A run script that outlives every test.
const RUN: &str = "[scripts.run.web]\ncommand = \"sleep 60\"\ndefault = true\n";

fn refusal<T: std::fmt::Debug>(result: Result<T, MoveError>) -> MoveFailure {
    match result {
        Err(MoveError::Refused(failure)) => failure,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

/// Both Snapshots hold the same files (bytes included), branch, head, status
/// and refs.
fn assert_same(before: &Snapshot, after: &Snapshot) {
    let names = |snapshot: &Snapshot| snapshot.files.keys().cloned().collect::<Vec<_>>();
    assert_eq!(names(before), names(after), "the files differ");
    for (name, bytes) in &before.files {
        assert!(after.files[name] == *bytes, "{name} differs");
    }
    assert_eq!(before.branch, after.branch);
    assert_eq!(before.head, after.head);
    assert_eq!(before.status, after.status);
    assert_eq!(before.refs, after.refs);
}

/// `workspace` is live and not held on `env`.
async fn assert_live_and_unheld(env: &Env, workspace: WorkspaceId) {
    let summary = env.find(workspace, false).await.unwrap();
    assert_eq!(summary.lifecycle, Lifecycle::Live);
    assert_ne!(summary.state, WorkState::Moving);
}

/// Nothing of a Move is left on the target: no Workspace, no pending
/// arrival, no worktree, no Ensemblr ref and no staging.
async fn assert_nothing_on(target: &Env, branch: &str) {
    assert_eq!(target.all().await, Vec::new());
    assert_eq!(target.client.move_pending().await.unwrap(), Vec::new());
    let worktrees = std::fs::read_dir(target.fixture.places.workspaces().join("demo"))
        .map_or(0, Iterator::count);
    assert_eq!(worktrees, 0, "a worktree is left");
    let root = &target.fixture.root;
    assert_eq!(git_out(root, &["for-each-ref", "refs/ensemblr/"]), "");
    assert_eq!(git_out(root, &["branch", "--list", branch]), "");
    let staged = std::fs::read_dir(target.fixture.places.data_dir.join("moves/in"))
        .map_or(0, Iterator::count);
    assert_eq!(staged, 0, "a staging directory is left");
}

/// The Workspace arrives with identical files, branch, checkpoints and
/// Session, the Session's next turn resumes it, and the source's copy is
/// archived.
#[tokio::test(flavor = "multi_thread")]
async fn a_moved_workspace_arrives_whole_and_its_session_resumes() {
    let pair = Pair::new("").await;
    let (source, target) = (&pair.source, &pair.target);
    let (summary, session, _follow) = pair.worked(true).await;
    pair.share_origin();
    let before = Snapshot::of(&source.fixture.worktree(&summary));
    let said = source
        .client
        .read_timeline(session.id, None, 500)
        .await
        .unwrap();
    assert!(!said.more);
    assert!(said.entries.len() > 1);
    assert!(before.files.contains_key("committed.txt"));
    assert!(before.files.contains_key(".context/big.bin"));
    assert!(
        !before.status.is_empty(),
        "the turn left changes uncommitted"
    );
    assert!(!before.refs.is_empty(), "the turn took a checkpoint");
    let steps = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&steps);

    let moved = move_workspace(
        &source.client,
        summary.id,
        &target.client,
        target.environment,
        &KEEP_GOING,
        move |step| seen.lock().unwrap().push(step),
    )
    .await
    .unwrap();

    assert_eq!(moved.id, summary.id);
    assert_eq!(moved.project, target.project);
    assert_eq!(moved.lifecycle, Lifecycle::Live);
    let steps = steps.lock().unwrap().clone();
    assert_eq!(steps.first(), Some(&MoveStep::Checking));
    assert_eq!(steps.last(), Some(&MoveStep::Committing));
    let sent: Vec<u64> = steps
        .iter()
        .filter_map(|step| match step {
            MoveStep::Sending { sent, .. } => Some(*sent),
            _ => None,
        })
        .collect();
    assert!(
        sent.len() >= 4,
        "three chunks of a 20 MiB package: {sent:?}"
    );

    // The files, the branch, the unpushed commit, the checkpoints.
    let after = Snapshot::of(&target.fixture.worktree(&moved));
    assert_same(&before, &after);

    // The Session: its id, Harness, model and what it said.
    let listed = target.client.subscribe_workspaces().await.unwrap();
    let there = listed
        .sessions()
        .iter()
        .find(|there| there.id == session.id)
        .unwrap();
    assert_eq!(
        (there.harness, &there.model),
        (session.harness, &session.model)
    );
    let there = target
        .client
        .read_timeline(session.id, None, 500)
        .await
        .unwrap();
    assert!(there.entries == said.entries, "the timeline differs");
    let mut on_target = target.follow(session.id).await;

    // Its next turn resumes the conversation, as a real Harness would from
    // the transcript the Move placed.
    target
        .client
        .send(session.id, Message::text("again"), SendHow::Auto)
        .await
        .unwrap();
    let conversation = ensemblr_base::SessionId::from_uuid(session.id.uuid());
    let resumed = FakeCall::Start(SessionStart::Resume(conversation));
    eventually(|| async { pair.journal.calls().contains(&resumed).then_some(()) }).await;
    on_target
        .until(|view| !view.entries.is_empty() && ended(view.summary.state))
        .await;
    assert_eq!(on_target.view.summary.state, SessionState::Idle);

    // The source's copy is archived, and says where it went.
    assert!(source.find(summary.id, false).await.is_none());
    let left = source.find(summary.id, true).await.unwrap();
    assert_eq!(left.lifecycle, Lifecycle::Archived);
    assert_eq!(
        left.moved_to.map(|to| to.environment),
        Some(target.environment)
    );
    drop(listed);
    pair.source.shutdown().await;
    pair.target.shutdown().await;
}

/// What git ignores stays behind: a file that Files to copy covers is kept in
/// the source's archive, and any other is gone from both computers.
#[tokio::test(flavor = "multi_thread")]
async fn a_move_leaves_ignored_files_behind_and_keeps_only_the_files_to_copy() {
    let pair = Pair::new("").await;
    let (source, target) = (&pair.source, &pair.target);
    let (summary, _session, _follow) = pair.worked(false).await;
    pair.share_origin();
    let worktree = source.fixture.worktree(&summary);
    std::fs::write(
        source.fixture.root.join(".git/info/exclude"),
        ".env\nsecret.local\n",
    )
    .unwrap();
    std::fs::write(worktree.join(".env"), "KEPT=1\n").unwrap();
    std::fs::write(worktree.join("secret.local"), "lost\n").unwrap();

    let moved = move_workspace(
        &source.client,
        summary.id,
        &target.client,
        target.environment,
        &KEEP_GOING,
        |_| {},
    )
    .await
    .unwrap();

    let there = target.fixture.worktree(&moved);
    assert!(!there.join(".env").exists());
    assert!(!there.join("secret.local").exists());
    assert!(!worktree.exists());
    let folder = archive_folder(&source.fixture);
    assert_eq!(
        std::fs::read_to_string(folder.join("files/.env")).unwrap(),
        "KEPT=1\n"
    );
    assert!(!folder.join("files/secret.local").exists());
    pair.source.shutdown().await;
    pair.target.shutdown().await;
}

/// A Workspace with nothing to push, only a conversation on a branch origin
/// has never seen, moves to a clone that is behind origin: the target
/// fetches the Base branch the Workspace sits on, and the conversation
/// arrives whole.
#[tokio::test(flavor = "multi_thread")]
async fn a_workspace_with_nothing_to_push_moves_to_a_clone_behind_origin() {
    let pair = Pair::new("").await;
    let (source, target) = (&pair.source, &pair.target);
    std::fs::write(source.fixture.seed.join("newer.txt"), "newer\n").unwrap();
    source.fixture.push_main("Newer than the target's clone");
    git(&source.fixture.root, &["pull", "--quiet", "origin", "main"]);
    let made = source.create().await;
    let (session, _follow) = source.play(made.id, "move-talk").await;
    let summary = source.ready(made.id).await;
    pair.share_origin();
    pair.serve_origin_to_target();
    let before = Snapshot::of(&source.fixture.worktree(&summary));
    assert_eq!(before.status, "", "the Workspace has no changes");
    let base = git_out(&source.fixture.root, &["rev-parse", "origin/main"]);
    assert_eq!(before.head, base, "the Workspace sits on origin's tip");
    let commit = format!("{base}^{{commit}}");
    let root = &target.fixture.root;
    assert!(
        !git_ok(root, &["cat-file", "-e", &commit]),
        "the target lacks it"
    );
    let said = source
        .client
        .read_timeline(session.id, None, 500)
        .await
        .unwrap();
    assert_ne!(said.entries, Vec::new(), "the Session said something");

    let moved = move_workspace(
        &source.client,
        summary.id,
        &target.client,
        target.environment,
        &KEEP_GOING,
        |_| {},
    )
    .await
    .unwrap();

    assert_eq!(moved.lifecycle, Lifecycle::Live);
    let after = Snapshot::of(&target.fixture.worktree(&moved));
    assert_same(&before, &after);
    let there = target
        .client
        .read_timeline(session.id, None, 500)
        .await
        .unwrap();
    assert!(there.entries == said.entries, "the timeline differs");
    pair.source.shutdown().await;
    pair.target.shutdown().await;
}

/// A Workspace with work running in it can't move: each kind of work is
/// named, and the source is live and unheld after.
#[tokio::test(flavor = "multi_thread")]
async fn a_move_started_while_work_runs_is_refused_and_the_source_stays_live() {
    let pair = Pair::new(RUN).await;
    let (source, target) = (&pair.source, &pair.target);
    pair.share_origin();
    let attempt = |workspace| {
        move_workspace(
            &source.client,
            workspace,
            &target.client,
            target.environment,
            &KEEP_GOING,
            |_| {},
        )
    };

    // A turn that runs.
    let turn = source.create().await;
    let running = source
        .client
        .start_session(turn.id, "fake/long", "go")
        .await
        .unwrap();
    source
        .follow(running.id)
        .await
        .until(|view| !ended(view.summary.state))
        .await;
    let MoveFailure::Busy { busy } = refusal(attempt(turn.id).await) else {
        panic!("not busy")
    };
    assert!(
        busy.contains(&MoveBusy::Turn {
            session: running.id
        }),
        "{busy:?}"
    );
    assert_live_and_unheld(source, turn.id).await;

    // A message waiting in the queue of a Session whose turn runs.
    let queue = source.create().await;
    let queued = source
        .client
        .start_session(queue.id, "fake/long", "go")
        .await
        .unwrap();
    source
        .follow(queued.id)
        .await
        .until(|view| !ended(view.summary.state))
        .await;
    source
        .client
        .send(queued.id, Message::text("later"), SendHow::Queue)
        .await
        .unwrap();
    let MoveFailure::Busy { busy } = refusal(attempt(queue.id).await) else {
        panic!("not busy")
    };
    assert!(
        busy.iter()
            .any(|busy| matches!(busy, MoveBusy::Queued { session, .. } if *session == queued.id)),
        "{busy:?}"
    );
    assert_live_and_unheld(source, queue.id).await;

    // A run script.
    let script = source.create().await;
    source
        .client
        .start_terminal(
            script.id,
            StartTerminal::Run {
                script: None,
                restart: false,
            },
        )
        .await
        .unwrap();
    let MoveFailure::Busy { busy } = refusal(attempt(script.id).await) else {
        panic!("not busy")
    };
    assert!(
        busy.iter()
            .any(|busy| matches!(busy, MoveBusy::RunScript { name } if name == "web")),
        "{busy:?}"
    );
    assert_live_and_unheld(source, script.id).await;

    // Nothing reached the target.
    assert_eq!(target.all().await, Vec::new());
    assert_eq!(target.client.move_pending().await.unwrap(), Vec::new());
    pair.source.shutdown().await;
    pair.target.shutdown().await;
}

/// The connection to the target drops after half the package: the source
/// is live, holds nothing and takes a message; what the target staged goes
/// when the next run finds the Move over.
#[tokio::test(flavor = "multi_thread")]
async fn a_move_that_loses_the_target_halfway_leaves_the_source_live() {
    let pair = Pair::new("").await;
    let (source, target) = (&pair.source, &pair.target);
    let (summary, session, _follow) = pair.worked(true).await;
    pair.share_origin();
    let link = Arc::clone(&target.link);

    let failed = move_workspace(
        &source.client,
        summary.id,
        &target.client,
        target.environment,
        &KEEP_GOING,
        move |step| {
            if let MoveStep::Sending { sent, total } = step
                && sent * 2 >= total
                && sent < total
            {
                link.cut();
            }
        },
    )
    .await;

    assert!(matches!(failed, Err(MoveError::Client(_))), "{failed:?}");
    assert_live_and_unheld(source, summary.id).await;
    // Not held: a message goes through.
    source
        .client
        .send(session.id, Message::text("more"), SendHow::Auto)
        .await
        .unwrap();
    // The target is back; the source says the Move was abandoned, so its
    // staged copy goes.
    target.link.heal();
    let finished = finish_pending(&source.client, source.environment, &target.client)
        .await
        .unwrap();
    assert!(
        matches!(finished.as_slice(), [FinishedArrival::Discarded(_)]),
        "{finished:?}"
    );
    assert_nothing_on(target, summary.branch.as_str()).await;
    pair.source.shutdown().await;
    pair.target.shutdown().await;
}

/// The target's branch has a commit the bundle lacks: Apply refuses, the
/// source is live and the target has nothing of the Move, its own branch
/// untouched.
#[tokio::test(flavor = "multi_thread")]
async fn a_diverged_branch_on_the_target_fails_the_move_and_changes_nothing() {
    let pair = Pair::new("").await;
    let (source, target) = (&pair.source, &pair.target);
    let (summary, _session, _follow) = pair.worked(false).await;
    pair.share_origin();
    let root = &target.fixture.root;
    let tree = git_out(root, &["rev-parse", "HEAD^{tree}"]);
    let head = git_out(root, &["rev-parse", "HEAD"]);
    let own = git_out(
        root,
        &["commit-tree", &tree, "-p", &head, "-m", "target's own work"],
    );
    git(root, &["branch", summary.branch.as_str(), &own]);

    let failed = move_workspace(
        &source.client,
        summary.id,
        &target.client,
        target.environment,
        &KEEP_GOING,
        |_| {},
    )
    .await;

    assert!(
        matches!(
            refusal(failed),
            MoveFailure::BranchDiverged { branch } if branch == summary.branch
        ),
        "the branch diverged"
    );
    assert_live_and_unheld(source, summary.id).await;
    assert_eq!(
        git_out(root, &["rev-parse", summary.branch.as_str()]),
        own,
        "the target's branch didn't move"
    );
    assert_eq!(target.all().await, Vec::new());
    assert_eq!(target.client.move_pending().await.unwrap(), Vec::new());
    pair.source.shutdown().await;
    pair.target.shutdown().await;
}

/// The user cancels while the source packs: `Prepare` answers first, so
/// the source is given back and nothing reaches the target.
#[tokio::test(flavor = "multi_thread")]
async fn a_move_cancelled_while_packing_gives_the_source_back() {
    let pair = Pair::new("").await;
    let (source, target) = (&pair.source, &pair.target);
    let (summary, _session, _follow) = pair.worked(true).await;
    pair.share_origin();
    let cancel = Arc::new(AtomicBool::new(false));
    let set = Arc::clone(&cancel);

    let cancelled = move_workspace(
        &source.client,
        summary.id,
        &target.client,
        target.environment,
        &cancel,
        move |step| {
            if step == MoveStep::Packing {
                set.store(true, Ordering::Relaxed);
            }
        },
    )
    .await;

    assert!(
        matches!(cancelled, Err(MoveError::Cancelled)),
        "{cancelled:?}"
    );
    assert_live_and_unheld(source, summary.id).await;
    assert_eq!(target.client.move_pending().await.unwrap(), Vec::new());
    pair.source.shutdown().await;
    pair.target.shutdown().await;
}

/// The user cancels during the last Write: the Move stops before Apply
/// unpacks, and the source is given back.
#[tokio::test(flavor = "multi_thread")]
async fn a_move_cancelled_on_the_last_write_rolls_back_without_unpacking() {
    let pair = Pair::new("").await;
    let (source, target) = (&pair.source, &pair.target);
    let (summary, _session, _follow) = pair.worked(true).await;
    pair.share_origin();
    let cancel = Arc::new(AtomicBool::new(false));
    let unpacked = Arc::new(AtomicBool::new(false));
    let (set, saw) = (Arc::clone(&cancel), Arc::clone(&unpacked));

    let cancelled = move_workspace(
        &source.client,
        summary.id,
        &target.client,
        target.environment,
        &cancel,
        move |step| match step {
            MoveStep::Sending { sent, total } if sent == total && total > 0 => {
                set.store(true, Ordering::Relaxed);
            }
            MoveStep::Unpacking => saw.store(true, Ordering::Relaxed),
            _ => {}
        },
    )
    .await;

    assert!(
        matches!(cancelled, Err(MoveError::Cancelled)),
        "{cancelled:?}"
    );
    assert!(!unpacked.load(Ordering::Relaxed));
    assert_live_and_unheld(source, summary.id).await;
    assert_eq!(target.client.move_pending().await.unwrap(), Vec::new());
    pair.source.shutdown().await;
    pair.target.shutdown().await;
}

/// The target is lost between the source's `Finish` and its `Commit`: the
/// source is archived and the next run commits, once, with nothing lost.
#[tokio::test(flavor = "multi_thread")]
async fn a_move_lost_after_the_commit_point_is_finished_by_the_next_run() {
    let pair = Pair::new("").await;
    let (source, target) = (&pair.source, &pair.target);
    let (summary, _session, _follow) = pair.worked(true).await;
    pair.share_origin();
    let before = Snapshot::of(&source.fixture.worktree(&summary));
    let link = Arc::clone(&target.link);

    let unfinished = move_workspace(
        &source.client,
        summary.id,
        &target.client,
        target.environment,
        &KEEP_GOING,
        move |step| {
            if step == MoveStep::Committing {
                link.cut();
            }
        },
    )
    .await;

    assert!(
        matches!(unfinished, Err(MoveError::Unfinished { .. })),
        "{unfinished:?}"
    );
    let left = source.find(summary.id, true).await.unwrap();
    assert!(left.moved_to.is_some());
    target.link.heal();
    assert_eq!(target.all().await, Vec::new(), "not live yet");
    assert_eq!(target.client.move_pending().await.unwrap().len(), 1);

    // A source that can't answer fails that arrival alone: the pass still
    // answers, and the arrival waits for the next one.
    source.link.cut();
    assert_eq!(
        finish_pending(&source.client, source.environment, &target.client)
            .await
            .unwrap(),
        Vec::<FinishedArrival>::new()
    );
    source.link.heal();
    assert_eq!(target.client.move_pending().await.unwrap().len(), 1);

    let finished = finish_pending(&source.client, source.environment, &target.client)
        .await
        .unwrap();

    let [FinishedArrival::Committed(committed)] = finished.as_slice() else {
        panic!("expected one commit, got {finished:?}");
    };
    assert_eq!(committed.id, summary.id);
    assert_eq!(target.all().await, vec![summary.id]);
    assert_same(&before, &Snapshot::of(&target.fixture.worktree(committed)));
    // Once only: a second run finds nothing to do.
    assert_eq!(
        finish_pending(&source.client, source.environment, &target.client)
            .await
            .unwrap(),
        Vec::<FinishedArrival>::new()
    );
    assert_eq!(source.all().await, vec![summary.id]);
    assert!(source.find(summary.id, false).await.is_none());
    pair.source.shutdown().await;
    pair.target.shutdown().await;
}

/// The user restores the source's copy before the arrival is committed: the
/// next run discards the arrival, so only one copy is live.
#[tokio::test(flavor = "multi_thread")]
async fn a_restored_source_makes_the_next_run_discard_the_arrival() {
    let pair = Pair::new("").await;
    let (source, target) = (&pair.source, &pair.target);
    let (summary, _session, _follow) = pair.worked(false).await;
    pair.share_origin();
    let link = Arc::clone(&target.link);
    let unfinished = move_workspace(
        &source.client,
        summary.id,
        &target.client,
        target.environment,
        &KEEP_GOING,
        move |step| {
            if step == MoveStep::Committing {
                link.cut();
            }
        },
    )
    .await;
    let Err(MoveError::Unfinished { mv, .. }) = unfinished else {
        panic!("expected an unfinished Move, got {unfinished:?}");
    };
    target.link.heal();

    source.client.restore_workspace(summary.id).await.unwrap();
    let finished = finish_pending(&source.client, source.environment, &target.client)
        .await
        .unwrap();

    assert_eq!(finished, vec![FinishedArrival::Discarded(mv)]);
    assert_nothing_on(target, summary.branch.as_str()).await;
    assert_live_and_unheld(source, summary.id).await;
    assert_eq!(source.all().await, vec![summary.id]);
    pair.source.shutdown().await;
    pair.target.shutdown().await;
}

/// Source to target and back: the second Move replaces the archived copy
/// on the source and the Workspace is live there once, with the source's
/// own Project.
#[tokio::test(flavor = "multi_thread")]
async fn a_workspace_moved_there_and_back_is_live_once_where_it_started() {
    let pair = Pair::new("").await;
    let (source, target) = (&pair.source, &pair.target);
    let (summary, session, _follow) = pair.worked(false).await;
    pair.share_origin();
    let before = Snapshot::of(&source.fixture.worktree(&summary));
    let there = move_workspace(
        &source.client,
        summary.id,
        &target.client,
        target.environment,
        &KEEP_GOING,
        |_| {},
    )
    .await
    .unwrap();
    target.ready(there.id).await;
    target
        .client
        .rename_session(session.id, "Renamed away")
        .await
        .unwrap();
    target.client.mark_read(session.id).await.unwrap();

    let back = move_workspace(
        &target.client,
        summary.id,
        &source.client,
        source.environment,
        &KEEP_GOING,
        |_| {},
    )
    .await
    .unwrap();

    assert_eq!(back.project, source.project);
    assert_eq!(back.lifecycle, Lifecycle::Live);
    assert_same(&before, &Snapshot::of(&source.fixture.worktree(&back)));
    let source_has: Vec<WorkspaceSummary> =
        source.client.list_workspaces(None, false).await.unwrap();
    assert_eq!(source_has.len(), 1);
    assert!(
        source
            .find(summary.id, true)
            .await
            .is_none_or(|left| left.moved_to.is_none())
    );
    let away = target.find(summary.id, true).await.unwrap();
    assert_eq!(
        away.moved_to.map(|to| to.environment),
        Some(source.environment)
    );
    assert!(target.find(summary.id, false).await.is_none());
    let listed = source.client.subscribe_workspaces().await.unwrap();
    let returned = listed
        .sessions()
        .iter()
        .find(|returned| returned.id == session.id)
        .unwrap();
    assert_eq!(returned.name.as_deref(), Some("Renamed away"));
    assert_eq!(returned.unread, 0);
    pair.source.shutdown().await;
    pair.target.shutdown().await;
}
