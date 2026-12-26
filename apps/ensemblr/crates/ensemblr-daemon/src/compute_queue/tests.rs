//! The queue without phase 12's ops: slots, Start now, a user's script
//! taking a slot, a Session's end, the panel's feed, the heavy verdict on,
//! a tree's unfinished jobs. Jobs go in as `submit` puts them, past its
//! Workspace lookup.

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use ensemblr_control::Tree;
use ensemblr_core::paths::Places;
use ensemblr_core::queue::{JobId, JobOwner};
use ensemblr_core::{AutomationName, AutomationRunId, ProjectId, SessionId, WorkspaceId};
use ensemblr_protocol::{AgentUpdate, JobState, JobView, RequestId, ServerFrame, Update};
use tokio::sync::{mpsc, oneshot, watch};
use tokio::time::timeout;

use super::launch::Preparation;
use super::{
    Deferred, Job, Launch, Prepared, cancel, defer, detail, enqueue, hold_slot, pump, report,
    runner, session_ended, start_now, stopping, subscribe, unfinished, unfinished_of, wait,
    workspace_closed,
};
use crate::config::Config;
use crate::control::ops::workspace::tests::fixture::Fixture;
use crate::outbox::{ConnectionId, Outbox, Subscriber};
use crate::shared::Shared;
use crate::state::lock;

const PATIENCE: Duration = Duration::from_secs(20);

/// Opens a daemon whose places are under `top`.
///
/// # Arguments
///
/// * `top` - the folder the daemon's places go under.
///
/// # Returns
///
/// The daemon's state.
///
/// # Panics
///
/// When the daemon can't be opened.
fn open(top: &Path) -> Arc<Shared> {
    Shared::open(Config {
        harnesses: false,
        ..Config::new(Places::under(&top.join("dirs"))).without_file_watching()
    })
    .unwrap()
}

/// Waits until a job run in `worktree` writes `ready`, which it does once its
/// `TERM` trap is set. A fixed wait isn't enough on a busy machine, where a
/// low-priority job can start late.
async fn trap_set(worktree: &Path) {
    timeout(PATIENCE, async {
        while !worktree.join("ready").exists() {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .unwrap();
}

/// Queues `command` for `session` in `workspace`, run in `worktree`.
fn queue(
    shared: &Shared,
    worktree: &Path,
    workspace: u128,
    session: Option<SessionId>,
    command: &str,
) -> JobId {
    let job = job(worktree, workspace, session, command);
    let id = job.view.id;
    lock(&shared.agent.queue.inner).jobs.push(job);
    id
}

/// A job of `command` for `session` in `workspace`, run in `worktree`.
fn job(worktree: &Path, workspace: u128, session: Option<SessionId>, command: &str) -> Job {
    let id = JobId::from_uuid(uuid::Uuid::now_v7());
    let view = JobView {
        id,
        owner: JobOwner::Workspace {
            workspace: WorkspaceId::from_uuid(uuid::Uuid::from_u128(workspace)),
        },
        session,
        label: command.to_owned(),
        command: command.to_owned(),
        state: JobState::Queued { position: 0 },
        queued_at: 0,
        log: runner::log_path(id),
    };
    Job {
        tree: session.map(Tree::Session),
        ..Job::queued(
            view,
            worktree.to_owned(),
            worktree.to_owned(),
            Launch::Ready(Vec::new(), ensemblr_core::terminal::Redactor::none()),
        )
    }
}

/// A job of `command` in `fixture`'s live Workspace, as `submit` makes it.
fn live_job(fixture: &Fixture, command: &str) -> Job {
    let mut job = job(&fixture.worktree, 0, None, command);
    job.view.owner = JobOwner::Workspace {
        workspace: fixture.workspace,
    };
    job
}

/// `job`'s state in `shared`'s queue.
///
/// # Arguments
///
/// * `shared` - the daemon's state.
/// * `job` - the job, which the queue must hold.
///
/// # Returns
///
/// Its state.
///
/// # Panics
///
/// When the queue doesn't hold `job`.
fn state(shared: &Shared, job: JobId) -> JobState {
    lock(&shared.agent.queue.inner)
        .jobs
        .iter()
        .find(|known| known.view.id == job)
        .unwrap()
        .view
        .state
}

/// How `job` ends, within [`PATIENCE`].
async fn ended(shared: &Shared, job: JobId) -> JobState {
    timeout(PATIENCE, wait(shared, job))
        .await
        .unwrap()
        .unwrap()
        .state
}

#[tokio::test]
async fn the_queues_debug_form_omits_environment_values() {
    let top = tempfile::tempdir().unwrap();
    let shared = open(top.path());
    queue(&shared, top.path(), 1, None, "true");
    lock(&shared.agent.queue.inner).jobs[0].launch = Launch::Ready(
        vec![("API_KEY".into(), Some("queue-debug-secret-sentinel".into()))],
        ensemblr_core::terminal::Redactor::none(),
    );

    let debug = format!("{:?}", shared.agent.queue);
    assert!(debug.contains("env_entries: 1"));
    assert!(!debug.contains("queue-debug-secret-sentinel"));
    shared.close();
}

/// Restart counts each queued or running job once and ignores completed jobs.
#[tokio::test]
async fn only_unfinished_jobs_count_towards_restart() {
    let fixture = Fixture::new().await;
    let shared = &fixture.shared;
    assert_eq!(super::interrupted_by_restart(shared), 0);
    let job = live_job(&fixture, "true");
    let id = job.view.id;
    lock(&shared.agent.queue.inner).jobs.push(job);
    assert_eq!(super::interrupted_by_restart(shared), 1);
    pump(shared);
    timeout(PATIENCE, wait(shared, id)).await.unwrap().unwrap();
    assert_eq!(super::interrupted_by_restart(shared), 0);
    shared.close();
}

/// Explicit approval and Bridge hints use the same Machine-wide work count.
#[tokio::test]
async fn restart_and_hints_share_the_admission_count() {
    use ensemblr_core::control::Lineage;
    use ensemblr_core::modes::SessionModes;
    use ensemblr_core::settings::Scripts;
    use ensemblr_protocol::{StartTerminal, UpdateRestart, UpdateState};
    use ensemblr_update::daemon::InstallAction;

    let fixture = Fixture::new().await;
    let shared = &fixture.shared;
    let session = fixture.session(Lineage::ROOT, SessionModes::OFF);
    let facts = crate::sessions::modes::read_facts(shared, session).unwrap();
    shared.agent.modes.put(
        session,
        crate::sessions::modes::Facts {
            running: true,
            ..facts
        },
    );
    crate::settings::write_scripts(
        shared,
        fixture.workspace,
        &Scripts {
            setup: Some("exec sleep 30".into()),
            ..Scripts::default()
        },
    )
    .await
    .unwrap();
    crate::terminals::start(shared, fixture.workspace, StartTerminal::Setup)
        .await
        .unwrap();
    let queued = live_job(&fixture, "true");
    lock(&shared.agent.queue.inner).jobs.push(queued);

    let version = "0.3.1";
    shared.updates.set_enabled(true);
    let reserve = |action| {
        shared.updates.set_state_for_test(UpdateState::Ready {
            version: version.into(),
        });
        shared.updates.reserve_for_test(version, action, || {
            crate::updates::interrupted_by_restart(shared)
        })
    };
    let restart = |approved| InstallAction::Restart {
        approved,
        desktop: None,
    };
    assert_eq!(
        reserve(restart(2)),
        Err(UpdateRestart::TurnsRunning { count: 3 })
    );
    assert_eq!(reserve(restart(3)), Ok(true));
    shared.agent.modes.forget(session);
    assert_eq!(reserve(InstallAction::Hint), Ok(false));
    crate::terminals::stopping(shared);
    assert_eq!(reserve(InstallAction::Hint), Ok(false));
    lock(&shared.agent.queue.inner).jobs.clear();
    assert_eq!(reserve(InstallAction::Hint), Ok(true));
    shared.close();
}

#[tokio::test]
async fn one_slot_runs_one_job_and_the_next_starts_when_it_ends() {
    let top = tempfile::tempdir().unwrap();
    let shared = open(top.path());
    let first = queue(&shared, top.path(), 1, None, "sleep 0.3");
    let second = queue(&shared, top.path(), 2, None, "echo second");

    pump(&shared);

    assert!(matches!(state(&shared, first), JobState::Running { .. }));
    assert!(matches!(state(&shared, second), JobState::Queued { .. }));
    let ended = timeout(PATIENCE, wait(&shared, second))
        .await
        .unwrap()
        .map(|finished| finished.state);
    assert_eq!(ended, Ok(JobState::Exited { code: Some(0) }));
    assert_eq!(state(&shared, first), JobState::Exited { code: Some(0) });
    let log = std::fs::read_to_string(top.path().join(runner::log_path(second))).unwrap();
    assert_eq!(log, "second\n");
    shared.close();
}

#[tokio::test]
async fn a_job_whose_workspace_a_move_held_meanwhile_is_refused_and_not_queued() {
    let top = tempfile::tempdir().unwrap();
    let shared = open(top.path());
    let job = job(top.path(), 1, None, "true");
    let workspace = job.view.owner.workspace().unwrap();
    // The Move began while the job's environment resolved.
    shared.state.holds().insert(
        workspace,
        crate::state::Held {
            mv: ensemblr_core::MoveId::from_uuid(uuid::Uuid::from_u128(1)),
            to: ensemblr_core::EnvironmentId::from_uuid(uuid::Uuid::from_u128(2)),
            before: ensemblr_protocol::WorkState::Ready,
            package: None,
            touched: tokio::time::Instant::now(),
        },
    );

    let queued = enqueue(&shared, job);

    assert!(
        matches!(queued, Err(ensemblr_protocol::Failure::Move(_))),
        "{queued:?}"
    );
    assert!(lock(&shared.agent.queue.inner).jobs.is_empty());
    shared.close();
}

#[tokio::test]
async fn a_job_whose_workspace_began_archiving_meanwhile_is_refused_and_not_queued() {
    let fixture = Fixture::new().await;
    let shared = &fixture.shared;
    let job = live_job(&fixture, "true");
    // Archive began while the job's environment resolved.
    if let Some(entry) = shared
        .state
        .records_mut()
        .workspaces
        .get_mut(&fixture.workspace)
    {
        entry.work = ensemblr_protocol::WorkState::Archiving;
    }

    let queued = enqueue(shared, job);

    assert!(
        matches!(queued, Err(ensemblr_protocol::Failure::NoLiveWorkspace)),
        "{queued:?}"
    );
    assert!(lock(&shared.agent.queue.inner).jobs.is_empty());
    shared.close();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_closing_workspace_waits_until_its_running_job_is_gone() {
    let top = tempfile::tempdir().unwrap();
    let shared = open(top.path());
    let stubborn = queue(
        &shared,
        top.path(),
        1,
        None,
        "trap '' TERM; echo > ready; sleep 30",
    );
    pump(&shared);
    trap_set(top.path()).await;

    workspace_closed(&shared, WorkspaceId::from_uuid(uuid::Uuid::from_u128(1))).await;

    assert_eq!(state(&shared, stubborn), JobState::Cancelled);
    shared.close();
}

#[tokio::test]
async fn jobs_cancelled_before_they_start_are_forgotten_past_the_kept_ones() {
    let fixture = Fixture::new().await;
    let shared = &fixture.shared;
    // The user's own script holds the one slot: nothing starts, nothing exits.
    let _script = hold_slot(shared);
    for n in 0..super::ENDED_KEPT + 5 {
        let job = enqueue(shared, live_job(&fixture, "true")).unwrap();
        assert!(matches!(job.state, JobState::Queued { .. }), "job {n}");
        cancel(shared, job.id).unwrap();
    }

    enqueue(shared, live_job(&fixture, "true")).unwrap();

    assert_eq!(
        lock(&shared.agent.queue.inner).jobs.len(),
        super::ENDED_KEPT + 1
    );
    shared.close();
}

#[tokio::test]
async fn start_now_and_a_users_own_script_take_a_slot_at_once() {
    let top = tempfile::tempdir().unwrap();
    let shared = open(top.path());
    let held = hold_slot(&shared);
    let job = queue(&shared, top.path(), 1, None, "true");

    pump(&shared);
    assert!(
        matches!(state(&shared, job), JobState::Queued { .. }),
        "the script holds the one slot"
    );
    start_now(&shared, job).unwrap();
    assert!(!matches!(state(&shared, job), JobState::Queued { .. }));

    let next = queue(&shared, top.path(), 1, None, "true");
    pump(&shared);
    timeout(PATIENCE, wait(&shared, job))
        .await
        .unwrap()
        .unwrap();
    assert!(matches!(state(&shared, next), JobState::Queued { .. }));
    drop(held);
    let ended = timeout(PATIENCE, wait(&shared, next))
        .await
        .unwrap()
        .map(|finished| finished.state);
    assert_eq!(
        ended,
        Ok(JobState::Exited { code: Some(0) }),
        "the slot came back"
    );
    shared.close();
}

#[tokio::test]
async fn a_sessions_end_cancels_its_jobs_and_stops_the_one_running() {
    let top = tempfile::tempdir().unwrap();
    let shared = open(top.path());
    let session = SessionId::from_uuid(uuid::Uuid::from_u128(9));
    let running = queue(&shared, top.path(), 1, Some(session), "sleep 30");
    let waiting = queue(&shared, top.path(), 1, Some(session), "true");
    let other = queue(&shared, top.path(), 1, None, "sleep 30");
    pump(&shared);

    session_ended(&shared, session);

    assert_eq!(state(&shared, waiting), JobState::Cancelled);
    assert_eq!(
        timeout(PATIENCE, wait(&shared, running))
            .await
            .unwrap()
            .map(|finished| finished.state),
        Ok(JobState::Cancelled)
    );
    timeout(PATIENCE, async {
        while !matches!(state(&shared, other), JobState::Running { .. }) {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .expect("the slot went on");
    cancel(&shared, other).unwrap();
    assert_eq!(
        timeout(PATIENCE, wait(&shared, other))
            .await
            .unwrap()
            .map(|finished| finished.state),
        Ok(JobState::Cancelled)
    );
    assert!(cancel(&shared, JobId::from_uuid(uuid::Uuid::from_u128(1))).is_err());
    shared.close();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_cancelled_job_keeps_its_slot_until_its_process_is_gone() {
    let top = tempfile::tempdir().unwrap();
    let shared = open(top.path());
    let stubborn = queue(
        &shared,
        top.path(),
        1,
        None,
        "trap '' TERM; echo > ready; sleep 60",
    );
    let next = queue(&shared, top.path(), 2, None, "true");
    pump(&shared);
    trap_set(top.path()).await;

    cancel(&shared, stubborn).unwrap();
    tokio::time::sleep(Duration::from_secs(1)).await;
    assert!(
        matches!(state(&shared, stubborn), JobState::Running { .. }),
        "the slot is free while the process runs"
    );
    assert!(matches!(state(&shared, next), JobState::Queued { .. }));

    let ended = timeout(PATIENCE, wait(&shared, stubborn))
        .await
        .unwrap()
        .map(|finished| finished.state);
    assert_eq!(ended, Ok(JobState::Cancelled));
    let next_ended = timeout(PATIENCE, wait(&shared, next))
        .await
        .unwrap()
        .map(|finished| finished.state);
    assert_eq!(next_ended, Ok(JobState::Exited { code: Some(0) }));
    shared.close();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_cancelled_jobs_group_is_killed_when_a_member_outlives_its_leader() {
    let top = tempfile::tempdir().unwrap();
    let shared = open(top.path());
    let script = "(trap '' TERM; echo > ready; exec sleep 60) & echo $! > member; wait";
    let stubborn = queue(&shared, top.path(), 1, None, script);
    let next = queue(&shared, top.path(), 2, None, "true");
    pump(&shared);
    let member = timeout(PATIENCE, async {
        loop {
            let written = std::fs::read_to_string(top.path().join("member")).unwrap_or_default();
            if let Ok(pid) = written.trim().parse::<i32>() {
                return rustix::process::Pid::from_raw(pid).unwrap();
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .unwrap();
    trap_set(top.path()).await;

    let asked = tokio::time::Instant::now();
    cancel(&shared, stubborn).unwrap();
    tokio::time::sleep(Duration::from_secs(1)).await;
    assert!(
        matches!(state(&shared, stubborn), JobState::Running { .. }),
        "the slot is free while a member of the group runs"
    );
    assert!(matches!(state(&shared, next), JobState::Queued { .. }));

    let ended = timeout(PATIENCE, wait(&shared, stubborn))
        .await
        .unwrap()
        .map(|finished| finished.state);
    assert_eq!(ended, Ok(JobState::Cancelled));
    assert!(
        asked.elapsed() < super::CANCEL_GRACE + Duration::from_secs(2),
        "{:?}",
        asked.elapsed()
    );
    let gone = timeout(PATIENCE, async {
        while rustix::process::test_kill_process(member).is_ok() {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await;
    assert!(gone.is_ok(), "the member that ignores SIGTERM still runs");
    let next_ended = timeout(PATIENCE, wait(&shared, next))
        .await
        .unwrap()
        .map(|finished| finished.state);
    assert_eq!(next_ended, Ok(JobState::Exited { code: Some(0) }));
    shared.close();
}

#[tokio::test]
async fn the_panel_hears_every_job_after_a_change() {
    let top = tempfile::tempdir().unwrap();
    let shared = open(top.path());
    let (frames, mut sent) = mpsc::channel(8);
    let subscriber = Subscriber::new(RequestId(4), Outbox::new(ConnectionId(1), frames));
    let _opened = subscribe(&shared, subscriber);

    let job = queue(&shared, top.path(), 1, None, "sleep 30");
    pump(&shared);
    let frame = timeout(PATIENCE, sent.recv()).await.unwrap().unwrap();

    let ServerFrame::Update {
        update: Update::Agent(AgentUpdate::QueueChanged { jobs }),
        ..
    } = frame
    else {
        panic!("{frame:?}");
    };
    assert_eq!(jobs.len(), 1);
    assert_eq!(jobs[0].id, job);
    assert!(matches!(jobs[0].state, JobState::Running { .. }));
    cancel(&shared, job).unwrap();
    shared.close();
}

#[tokio::test]
async fn the_panel_hears_a_job_that_waits_for_a_slot() {
    let fixture = Fixture::new().await;
    let shared = &fixture.shared;
    let _held = hold_slot(shared);
    let (frames, mut sent) = mpsc::channel(8);
    let subscriber = Subscriber::new(RequestId(4), Outbox::new(ConnectionId(1), frames));
    let _opened = subscribe(shared, subscriber);

    let queued = enqueue(shared, live_job(&fixture, "true")).unwrap();
    let frame = timeout(PATIENCE, sent.recv()).await.unwrap().unwrap();

    let ServerFrame::Update {
        update: Update::Agent(AgentUpdate::QueueChanged { jobs }),
        ..
    } = frame
    else {
        panic!("{frame:?}");
    };
    assert_eq!(jobs.len(), 1);
    assert_eq!(jobs[0].id, queued.id);
    assert_eq!(jobs[0].state, JobState::Queued { position: 1 });
    shared.close();
}

#[tokio::test]
async fn a_panel_whose_client_was_behind_hears_the_last_change_once_it_catches_up() {
    let top = tempfile::tempdir().unwrap();
    let shared = open(top.path());
    let (frames, mut sent) = mpsc::channel(1);
    let blocking = ServerFrame::Update {
        subscription: RequestId(9),
        update: Update::HarnessesChanged {
            harnesses: Vec::new(),
        },
    };
    frames.try_send(blocking).unwrap();
    let subscriber = Subscriber::new(RequestId(4), Outbox::new(ConnectionId(1), frames));
    let _opened = subscribe(&shared, subscriber);

    queue(&shared, top.path(), 1, None, "true");
    super::changed(&shared);
    tokio::time::sleep(crate::hub::FRAME * 3).await;
    assert!(
        sent.try_recv().is_ok(),
        "the frame that filled the queue is read"
    );

    let frame = timeout(PATIENCE, sent.recv()).await.unwrap().unwrap();
    assert!(
        matches!(
            frame,
            ServerFrame::Update {
                update: Update::Agent(AgentUpdate::QueueChanged { .. }),
                ..
            }
        ),
        "{frame:?}"
    );
    shared.close();
}

#[tokio::test]
async fn a_trees_unfinished_jobs_are_counted_and_reported() {
    let top = tempfile::tempdir().unwrap();
    let shared = open(top.path());
    let session = SessionId::from_uuid(uuid::Uuid::from_u128(9));
    let tree = Tree::Session(session);
    let first = queue(&shared, top.path(), 1, Some(session), "sleep 5");
    let second = queue(&shared, top.path(), 1, Some(session), "sleep 5");
    queue(&shared, top.path(), 1, None, "sleep 5");

    assert_eq!(unfinished(&shared, &tree), 2);
    assert_eq!(
        unfinished_of(&shared, &tree, Some(session)),
        [first, second]
    );
    let queued = report(&shared, second).unwrap();
    assert_eq!(queued.view.state, JobState::Queued { position: 2 });
    assert_eq!(queued.started_at, None);

    cancel(&shared, first).unwrap();
    assert_eq!(unfinished(&shared, &tree), 1);
    assert!(report(&shared, first).unwrap().ended_at.is_some());
    shared.close();
}

/// A running command exposes group usage and stops reporting it after completion.
///
/// Resident memory is checked on the second sample: the first can land
/// while the job's shell is still in `exec`, when Linux reports no
/// resident pages for it.
#[tokio::test]
async fn job_detail_samples_the_running_process_group_on_request() {
    let top = tempfile::tempdir().unwrap();
    let shared = open(top.path());
    let job = queue(&shared, top.path(), 1, None, "sleep 10 & wait");

    assert_eq!(detail(&shared, job).await.unwrap().usage, None);
    pump(&shared);
    let first = detail(&shared, job).await.unwrap().usage.unwrap();
    assert!(first.processes >= 1);
    assert_eq!(first.cpu_percent, None);
    tokio::time::sleep(Duration::from_millis(1100)).await;
    let second = detail(&shared, job).await.unwrap().usage.unwrap();
    assert!(second.processes >= 2);
    assert!(second.rss_bytes > 0);
    assert!(second.cpu_percent.is_some());

    cancel(&shared, job).unwrap();
    timeout(PATIENCE, wait(&shared, job))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(detail(&shared, job).await.unwrap().usage, None);
    shared.close();
}

/// A process that fails to launch leaves the most recent real run in history.
#[tokio::test]
async fn job_detail_ignores_launch_failures() {
    let fixture = Fixture::new().await;
    let shared = &fixture.shared;
    let first = queue(
        shared,
        &fixture.worktree,
        fixture.workspace.uuid().as_u128(),
        None,
        "true",
    );
    pump(shared);
    assert_eq!(
        wait(shared, first).await.unwrap().state,
        JobState::Exited { code: Some(0) }
    );

    let mut failed = live_job(&fixture, "true");
    failed.cwd = failed.cwd.join("missing");
    let failed_id = failed.view.id;
    lock(&shared.agent.queue.inner).jobs.push(failed);
    let before = detail(shared, failed_id).await.unwrap().history;
    assert_eq!(before.runs, 1);
    pump(shared);
    assert_eq!(
        wait(shared, failed_id).await.unwrap().state,
        JobState::Exited { code: None }
    );

    let next = queue(
        shared,
        &fixture.worktree,
        fixture.workspace.uuid().as_u128(),
        None,
        "true",
    );
    assert_eq!(detail(shared, next).await.unwrap().history, before);
}

#[tokio::test]
async fn job_detail_keeps_the_last_twenty_runs_by_command_and_folder_across_restart() {
    let fixture = Fixture::new().await;
    let shared = &fixture.shared;
    let workspace = fixture.workspace;
    let worktree = &fixture.worktree;
    let command = "test ! -f fail && sleep 0.05";
    let enqueue_run = |shared: &Shared, command: &str| {
        let job = live_job(&fixture, command);
        let id = job.view.id;
        lock(&shared.agent.queue.inner).jobs.push(job);
        id
    };
    let mut durations = Vec::new();
    for line in [format!(" {command} "), command.to_owned()] {
        let prior = enqueue_run(shared, &line);
        pump(shared);
        assert_eq!(
            ended(shared, prior).await,
            JobState::Exited { code: Some(0) }
        );
        let run = report(shared, prior).unwrap();
        durations.push(run.ended_at.unwrap() - run.started_at.unwrap());
    }
    std::fs::write(worktree.join("fail"), "").unwrap();
    let failed = enqueue_run(shared, command);
    pump(shared);
    assert_eq!(
        ended(shared, failed).await,
        JobState::Exited { code: Some(1) }
    );
    assert_eq!(detail(shared, failed).await.unwrap().history.runs, 2);
    for _ in 0..17 {
        let prior = enqueue_run(shared, command);
        pump(shared);
        assert_eq!(
            ended(shared, prior).await,
            JobState::Exited { code: Some(1) }
        );
    }
    let next = enqueue_run(shared, command);
    let history = detail(shared, next).await.unwrap().history;
    assert_eq!(history.runs, 20);
    assert_eq!(
        history.typical_ms,
        Some(i64::midpoint(durations[0], durations[1]))
    );
    let last = history.last.unwrap();
    assert_eq!(
        last.outcome,
        ensemblr_protocol::PastOutcome::Exited { code: Some(1) }
    );
    pump(shared);
    assert_eq!(
        ended(shared, next).await,
        JobState::Exited { code: Some(1) }
    );
    shared.close();

    let restarted = open(fixture.temp.path());
    let next = enqueue_run(&restarted, command);
    let history = detail(&restarted, next).await.unwrap().history;
    assert_eq!(history.runs, 20);
    assert_eq!(history.typical_ms, Some(durations[1]));
    let folder = worktree.join("other");
    std::fs::create_dir_all(&folder).unwrap();
    let other = super::submit(
        &restarted,
        super::Submit {
            workspace,
            session: None,
            label: command.to_owned(),
            command: command.to_owned(),
            cwd: Some(folder),
            worktree: None,
            tree: None,
            mark: None,
        },
    )
    .await
    .unwrap()
    .id;
    assert_eq!(detail(&restarted, other).await.unwrap().history.runs, 0);
    restarted
        .state
        .store()
        .local(|sql| crate::store::drop_workspace(sql, workspace))
        .unwrap();
    assert_eq!(detail(&restarted, next).await.unwrap().history.runs, 0);
    restarted.close();
}

/// History follows process end time and a detail read racing persistence excludes its own run.
/// A second worker lets the fixture's terminal prefetch wait without blocking the test.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn job_detail_orders_runs_by_end_time_even_when_logs_finish_out_of_order() {
    use ensemblr_protocol::PastOutcome;

    let fixture = Fixture::new().await;
    let shared = &fixture.shared;
    let command = "true";
    let running = |started_at| {
        let mut job = live_job(&fixture, command);
        job.started_at = Some(started_at);
        job.view.state = JobState::Running { started_at };
        let id = job.view.id;
        lock(&shared.agent.queue.inner).jobs.push(job);
        id
    };
    let known_later = running(150);
    let known_earlier = running(50);
    let (locked, ready) = oneshot::channel();
    let (release, held) = std::sync::mpsc::channel();
    let holding = Arc::clone(shared);
    let blocker = tokio::task::spawn_blocking(move || {
        let _store = holding.state.store();
        locked.send(()).unwrap();
        held.recv_timeout(PATIENCE).unwrap();
    });
    ready.await.unwrap();
    let finishing = Arc::clone(shared);
    let writer = tokio::spawn(async move {
        super::finish_running(
            &finishing,
            known_later,
            PastOutcome::Cancelled,
            200,
            false,
            None,
        )
        .await;
    });
    timeout(PATIENCE, async {
        while state(shared, known_later) != JobState::Cancelled {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    let reading = detail(shared, known_later);
    tokio::pin!(reading);
    assert!(
        timeout(Duration::from_millis(25), &mut reading)
            .await
            .is_err()
    );
    release.send(()).unwrap();
    blocker.await.unwrap();
    writer.await.unwrap();
    assert_eq!(reading.await.unwrap().history.runs, 0);

    super::finish_running(
        shared,
        known_earlier,
        PastOutcome::Exited { code: Some(1) },
        100,
        false,
        None,
    )
    .await;
    let next = queue(
        shared,
        &fixture.worktree,
        fixture.workspace.uuid().as_u128(),
        None,
        command,
    );
    let history = detail(shared, next).await.unwrap().history;
    assert_eq!(history.runs, 2);
    assert_eq!(history.last.unwrap().ended_at, 200);
    let history = detail(shared, known_later).await.unwrap().history;
    assert_eq!(history.runs, 1);
    assert_eq!(history.last.unwrap().ended_at, 100);
}

#[tokio::test]
async fn job_detail_records_running_cancellations_and_ignores_queued_cancellations() {
    use ensemblr_protocol::{JobHistory, PastOutcome};

    let fixture = Fixture::new().await;
    let shared = &fixture.shared;
    let command = "exec sleep 10";
    let enqueue_run = || {
        let job = live_job(&fixture, command);
        let id = job.view.id;
        lock(&shared.agent.queue.inner).jobs.push(job);
        id
    };

    let queued = enqueue_run();
    cancel(shared, queued).unwrap();
    assert_eq!(
        wait(shared, queued).await.unwrap().state,
        JobState::Cancelled
    );

    let running = enqueue_run();
    assert_eq!(
        detail(shared, running).await.unwrap().history,
        JobHistory::default()
    );
    pump(shared);
    assert!(matches!(state(shared, running), JobState::Running { .. }));
    tokio::time::sleep(Duration::from_millis(50)).await;
    cancel(shared, running).unwrap();
    assert_eq!(ended(shared, running).await, JobState::Cancelled);

    assert_eq!(
        detail(shared, queued).await.unwrap().history,
        JobHistory::default()
    );
    let later_queued = enqueue_run();
    cancel(shared, later_queued).unwrap();
    let next = enqueue_run();
    let history = detail(shared, next).await.unwrap().history;
    assert_eq!(history.runs, 1);
    assert_eq!(history.typical_ms, None);
    let last = history.last.unwrap();
    assert_eq!(last.outcome, PastOutcome::Cancelled);
    assert!(last.duration_ms > 0);
    let actual = report(shared, running).unwrap();
    assert_eq!(
        last.duration_ms,
        actual.ended_at.unwrap() - actual.started_at.unwrap()
    );
    shared.close();
}

/// A command that records, when `TERM` reaches it, whether the release had
/// run: `seen` holds `0` when it had.
const RELEASE_SEEN: &str =
    "trap 'test -e released; echo $? > seen; exit 0' TERM; echo > ready; sleep 60 & wait";

/// A deferred job of `command` in `directory`, which `release` follows.
///
/// # Arguments
///
/// * `directory` - where it runs and logs.
/// * `command` - its command line.
/// * `timeout` - how long it may run.
/// * `release` - what takes away what it was given.
///
/// # Returns
///
/// The job to defer.
///
/// # Panics
///
/// When the automation name it borrows is invalid.
fn deferred(
    directory: &Path,
    command: &str,
    timeout: Duration,
    release: impl FnOnce(&Shared) + Send + 'static,
) -> Deferred {
    Deferred {
        run: AutomationRunId::from_uuid(uuid::Uuid::now_v7()),
        owner: JobOwner::Automation {
            project: ProjectId::from_uuid(uuid::Uuid::from_u128(1)),
            automation: AutomationName::new("nightly").unwrap(),
        },
        label: command.to_owned(),
        command: command.to_owned(),
        directory: directory.to_owned(),
        log: directory.join("run.log"),
        timeout,
        release: Box::new(release),
    }
}

/// A preparation that is ready at once, with nothing added to the environment.
///
/// # Arguments
///
/// * `_cancelling` - turns when the job is cancelled.
///
/// # Returns
///
/// The preparation.
fn ready(_cancelling: watch::Receiver<bool>) -> Preparation {
    Box::pin(async {
        Ok(Prepared {
            env: Vec::new(),
            redactor: ensemblr_core::terminal::Redactor::none(),
            held: Vec::new(),
        })
    })
}

/// A release that leaves the file `released` in `directory`.
fn mark_released(directory: &Path) -> impl FnOnce(&Shared) + Send + 'static {
    let released = directory.join("released");
    move |_: &Shared| std::fs::write(released, "").unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn stop_finishes_release_before_the_signal() {
    let top = tempfile::tempdir().unwrap();
    let shared = open(top.path());
    let job = deferred(
        top.path(),
        RELEASE_SEEN,
        Duration::from_secs(60),
        mark_released(top.path()),
    );
    let (job, _progress) = defer(&shared, job, ready).unwrap();
    trap_set(top.path()).await;

    cancel(&shared, job.id).unwrap();

    let ended = timeout(PATIENCE, wait(&shared, job.id))
        .await
        .unwrap()
        .map(|finished| finished.state);
    assert_eq!(ended, Ok(JobState::Cancelled));
    assert_eq!(
        std::fs::read_to_string(top.path().join("seen")).unwrap(),
        "0\n"
    );
    shared.close();
}

#[tokio::test]
async fn a_timed_out_job_is_released_before_the_signal() {
    let top = tempfile::tempdir().unwrap();
    let shared = open(top.path());
    let limit = Duration::from_secs(600);
    let job = deferred(top.path(), RELEASE_SEEN, limit, mark_released(top.path()));
    let (job, _progress) = defer(&shared, job, ready).unwrap();
    trap_set(top.path()).await;

    tokio::time::pause();
    tokio::time::advance(limit).await;
    tokio::time::resume();

    let ended = timeout(PATIENCE, wait(&shared, job.id))
        .await
        .unwrap()
        .unwrap();
    assert!(ended.timed_out);
    assert_eq!(ended.state, JobState::Cancelled);
    assert_eq!(
        std::fs::read_to_string(top.path().join("seen")).unwrap(),
        "0\n"
    );
    shared.close();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_stopped_job_cannot_mint_later() {
    let top = tempfile::tempdir().unwrap();
    let shared = open(top.path());
    let released = Arc::new(AtomicBool::new(false));
    let releasing = Arc::clone(&released);
    let job = deferred(top.path(), "true", PATIENCE, move |_: &Shared| {
        releasing.store(true, Ordering::SeqCst);
    });
    let (mint, blocked) = oneshot::channel::<()>();
    let (job, _progress) = defer(&shared, job, |cancelling| {
        Box::pin(async move {
            drop(blocked.await);
            ready(cancelling).await
        })
    })
    .unwrap();

    cancel(&shared, job.id).unwrap();

    assert!(released.load(Ordering::SeqCst), "the cancel released");
    let ended = timeout(PATIENCE, wait(&shared, job.id))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(ended.state, JobState::Cancelled);
    assert!(
        ended
            .failure
            .is_some_and(|reason| reason.contains("cancelled before it started"))
    );
    assert!(mint.send(()).is_err(), "the preparation was dropped");
    shared.close();
}

#[tokio::test]
async fn the_daemons_stop_releases_before_it_returns() {
    let top = tempfile::tempdir().unwrap();
    let shared = open(top.path());
    let job = deferred(top.path(), "true", PATIENCE, mark_released(top.path()));
    let (_job, _progress) = defer(&shared, job, |_| Box::pin(std::future::pending())).unwrap();

    stopping(&shared);

    assert!(top.path().join("released").exists());
    shared.close();
}

#[tokio::test]
async fn a_run_whose_group_cannot_be_recorded_never_runs_its_command() {
    let top = tempfile::tempdir().unwrap();
    let shared = open(top.path());
    shared
        .state
        .store()
        .local(|sql| Ok(sql.execute_batch("DROP TABLE automation_groups")?))
        .unwrap();
    let job = deferred(top.path(), "touch ran", PATIENCE, |_| {});

    let (_job, mut progress) = defer(&shared, job, ready).unwrap();
    let end = super::finished(&mut progress).await.unwrap();

    assert_eq!(end.state, JobState::Exited { code: None });
    assert!(end.failure.unwrap().contains("recorded"));
    assert!(!top.path().join("ran").exists());
    shared.close();
}
