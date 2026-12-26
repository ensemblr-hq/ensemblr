//! What happens around a run: a Project's removal, a run's move from queued
//! to running, and Projects ticking independently of each other.

use std::pin::pin;
use std::sync::Arc;
use std::time::{Duration, Instant};

use ensemblr_core::ProjectId;
use ensemblr_core::automation::declaration::Shown;
use ensemblr_protocol::{
    AutomationRequest, AutomationResponse, AutomationUpdate, Request, Response, RunOutcome, Update,
};

use super::fixture::{Fixture, MINUTE, T0, git, name, settings};
use crate::automation::{engine, places, store};
use crate::hub::tests::{subscriber, updates};
use crate::ops;
use crate::workspaces::pause::{Pause, PauseAt};

/// A settings file with one automation, `job`, every minute.
fn one(command: &str) -> String {
    settings(&[("job", "1m", command, "30s")])
}

/// Turns `job` on in `project`, showing the command its checkout declares.
async fn enable_in(fixture: &Fixture, project: ProjectId) {
    let Ok(AutomationResponse::Listed(list)) = fixture
        .request(AutomationRequest::Refresh { project })
        .await
    else {
        panic!("no list");
    };
    let shown = list.automations[0].action.shown();
    fixture
        .request(AutomationRequest::Enable {
            project,
            automation: name("job"),
            shown,
        })
        .await
        .unwrap();
}

#[tokio::test]
async fn removing_a_project_deletes_its_automation_state_and_checkout() {
    let fixture = Fixture::new(&one("echo hello")).await;
    fixture.enable_declared("job").await;
    fixture.tick(T0 + MINUTE + 1_000).await;
    fixture.wait_ended("job").await;
    let folder = places::project_dir(&fixture.shared.config.places, fixture.project);
    assert!(folder.join("checkout").exists());
    assert!(git(&fixture.users_checkout(), &["worktree", "list"]).contains("automations"));

    let removed = ops::handle(
        &fixture.shared,
        Request::RemoveProject {
            project: fixture.project,
        },
    )
    .await;

    assert!(matches!(removed, Ok(Response::Done)), "{removed:?}");
    assert!(!folder.exists());
    let rows: i64 = fixture
        .shared
        .state
        .store()
        .read(|connection| {
            Ok(connection.query_row(
                "SELECT (SELECT count(*) FROM automation_enabled)
                      + (SELECT count(*) FROM automation_state)
                      + (SELECT count(*) FROM automation_runs)",
                [],
                |row| row.get(0),
            )?)
        })
        .unwrap();
    assert_eq!(rows, 0);
    let deadline = Instant::now() + Duration::from_secs(10);
    while git(&fixture.users_checkout(), &["worktree", "list"]).contains("automations") {
        assert!(
            Instant::now() < deadline,
            "the registration was never pruned"
        );
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

#[tokio::test]
async fn a_run_shows_running_once_its_job_holds_a_slot() {
    let fixture = Fixture::new(&one("sleep 3")).await;
    let (subscription, mut received) = subscriber(1, 1, 64);
    fixture.shared.live.hub.subscribe_summaries(subscription);
    fixture.enable_declared("job").await;
    fixture.tick(T0 + MINUTE + 1_000).await;

    let deadline = Instant::now() + Duration::from_secs(10);
    let mut pushed_running = false;
    let mut shown_running = false;
    while !(pushed_running && shown_running) {
        assert!(Instant::now() < deadline, "the run never showed running");
        fixture.shared.live.hub.flush();
        pushed_running |= updates(&mut received).into_iter().any(|update| {
            matches!(
                update,
                Update::Automation(AutomationUpdate::Changed(list))
                    if list.automations.iter().any(|view| {
                        view.latest.as_ref().is_some_and(|run| run.outcome == RunOutcome::Running)
                    })
            )
        });
        let view = fixture.view("job").await;
        shown_running |= view
            .latest
            .is_some_and(|run| run.outcome == RunOutcome::Running);
        tokio::time::sleep(Duration::from_millis(20)).await;
    }

    assert!(fixture.list().await.busy);
    assert_eq!(
        fixture.wait_ended("job").await.outcome,
        RunOutcome::Succeeded
    );
}

#[tokio::test]
async fn one_projects_stuck_fetch_does_not_delay_another_projects_tick() {
    let fixture = Fixture::new(&one("echo first")).await;
    let other = fixture.add_project("-b", &one("echo second")).await;
    enable_in(&fixture, fixture.project).await;
    enable_in(&fixture, other).await;
    let (stuck_tag, stuck, healthy) = if fixture.project.to_string() < other.to_string() {
        ("", fixture.project, other)
    } else {
        ("-b", other, fixture.project)
    };
    fixture.hang_remote(stuck_tag);
    let shared = Arc::clone(&fixture.shared);
    fixture.at(T0 + MINUTE + 1_000);

    let ticking = tokio::spawn(async move {
        engine::tick_once(&shared, T0 + MINUTE + 1_000).await;
    });
    let started = Instant::now();
    let recorded = |project| {
        store::latest(&fixture.shared.state.store(), project)
            .unwrap()
            .remove(&name("job"))
    };
    while recorded(healthy).is_none() {
        assert!(
            started.elapsed() < Duration::from_secs(60),
            "the healthy Project never ran"
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    }

    assert!(
        recorded(stuck).is_none(),
        "the healthy Project waited for the stuck one"
    );
    ticking.await.unwrap();
    assert_eq!(
        recorded(stuck).map(|run| run.outcome),
        Some(RunOutcome::FetchFailed)
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn removing_a_project_ends_its_running_job_before_deleting_the_checkout() {
    let fixture = Fixture::new(&one("sleep 30")).await;
    fixture.enable_declared("job").await;
    fixture.tick(T0 + MINUTE + 1_000).await;
    let deadline = Instant::now() + Duration::from_secs(40);
    while !matches!(
        fixture.latest("job").map(|run| run.outcome),
        Some(RunOutcome::Running)
    ) {
        assert!(
            Instant::now() < deadline,
            "the run never started: {:?}",
            fixture.latest("job")
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let run = fixture.latest("job").unwrap().id;
    let job = fixture.shared.automations.job_of(run).unwrap();
    let folder = places::project_dir(&fixture.shared.config.places, fixture.project);

    let removed = ops::handle(
        &fixture.shared,
        Request::RemoveProject {
            project: fixture.project,
        },
    )
    .await;

    assert!(matches!(removed, Ok(Response::Done)), "{removed:?}");
    let state = crate::compute_queue::report(&fixture.shared, job).map(|report| report.view.state);
    assert!(
        !matches!(
            state,
            Some(
                ensemblr_protocol::JobState::Running { .. }
                    | ensemblr_protocol::JobState::Queued { .. }
            )
        ),
        "the job was still going when the checkout went: {state:?}"
    );
    assert!(!folder.exists());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_run_waiting_behind_a_projects_removal_never_recreates_its_checkout() {
    let fixture = Fixture::new(&one("echo hello")).await;
    fixture.enable_declared("job").await;
    let folder = places::project_dir(&fixture.shared.config.places, fixture.project);
    let gate = fixture.shared.automations.gate(fixture.project);
    let held = gate.lock().await;
    let removing = tokio::spawn({
        let shared = Arc::clone(&fixture.shared);
        let project = fixture.project;
        async move { ops::handle(&shared, Request::RemoveProject { project }).await }
    });
    tokio::time::sleep(Duration::from_millis(300)).await;
    let starting = tokio::spawn({
        let shared = Arc::clone(&fixture.shared);
        let project = fixture.project;
        async move {
            crate::automation::run::start(
                &shared,
                project,
                name("job"),
                crate::automation::run::Mode::RunNow,
                T0 + MINUTE,
            )
            .await
        }
    });
    tokio::time::sleep(Duration::from_millis(300)).await;

    drop(held);
    let removed = removing.await.unwrap();
    let started = starting.await.unwrap();

    assert!(matches!(removed, Ok(Response::Done)), "{removed:?}");
    assert!(started.is_err(), "{started:?}");
    assert!(!folder.exists(), "the waiting run recreated the checkout");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_workspace_created_while_the_removal_waits_is_seen_by_its_checks() {
    let fixture = Fixture::new(&one("echo hello")).await;
    fixture.enable_declared("job").await;
    let gate = fixture.shared.automations.gate(fixture.project);
    let held = gate.lock_owned().await;
    let removing = tokio::spawn({
        let shared = Arc::clone(&fixture.shared);
        let project = fixture.project;
        async move { ops::handle(&shared, Request::RemoveProject { project }).await }
    });
    tokio::time::sleep(Duration::from_millis(300)).await;

    let created = ops::handle(
        &fixture.shared,
        Request::CreateWorkspace(ensemblr_protocol::NewWorkspace {
            id: None,
            project: fixture.project,
            source: ensemblr_protocol::SourceRequest::DefaultBranch,
            base: None,
            name: Some("late".to_owned()),
            prompt: None,
        }),
    )
    .await;
    assert!(
        matches!(created, Ok(Response::Workspace { .. })),
        "{created:?}"
    );
    drop(held);
    let removed = removing.await.unwrap();

    assert!(
        matches!(
            removed,
            Err(ensemblr_protocol::Failure::ProjectHasWorkspaces { count: 1 })
        ),
        "{removed:?}"
    );
    assert!(
        fixture
            .shared
            .state
            .records()
            .projects
            .contains_key(&fixture.project)
    );
    let enabled = store::enabled(&fixture.shared.state.store(), fixture.project).unwrap();
    assert!(
        enabled.contains_key(&name("job")),
        "its automation went with the refused removal"
    );
}

/// Asks the daemon, in a task, to create a Workspace called `late` in
/// `project`.
///
/// # Arguments
///
/// * `shared` - the daemon's state.
/// * `project` - the Project the Workspace goes in.
///
/// # Returns
///
/// The task, which ends with the daemon's answer.
fn create_late(
    shared: &Arc<crate::shared::Shared>,
    project: ProjectId,
) -> tokio::task::JoinHandle<Result<Response, ensemblr_protocol::Failure>> {
    let shared = Arc::clone(shared);
    tokio::spawn(async move {
        ops::handle(
            &shared,
            Request::CreateWorkspace(ensemblr_protocol::NewWorkspace {
                id: None,
                project,
                source: ensemblr_protocol::SourceRequest::DefaultBranch,
                base: None,
                name: Some("late".to_owned()),
                prompt: None,
            }),
        )
        .await
    })
}

/// Sets a [`Pause`] at `at` in the next creation and returns it.
///
/// # Arguments
///
/// * `fixture` - the daemon to pause.
/// * `at` - where the creation stops.
///
/// # Returns
///
/// The pause, whose `reached` the creation notifies and whose `resume` the
/// test notifies.
fn pause_creation(fixture: &Fixture, at: PauseAt) -> Pause {
    let pause = Pause {
        at,
        ..Pause::default()
    };
    *fixture.shared.creation_pause.lock().unwrap() = Some(pause.clone());
    pause
}

/// Whether the Project's checkout lists a worktree whose path ends `late`.
///
/// # Arguments
///
/// * `fixture` - the daemon whose Project is asked.
///
/// # Returns
///
/// Whether such a worktree is listed.
fn lists_late_worktree(fixture: &Fixture) -> bool {
    git(
        &fixture.users_checkout(),
        &["worktree", "list", "--porcelain"],
    )
    .lines()
    .any(|line| line.starts_with("worktree ") && line.ends_with("late"))
}

#[tokio::test(flavor = "multi_thread")]
async fn a_workspace_whose_creation_finishes_after_the_projects_removal_leaves_nothing_behind() {
    let fixture = Fixture::new(&one("echo hello")).await;
    let pause = pause_creation(&fixture, PauseAt::AfterMake);
    let creating = create_late(&fixture.shared, fixture.project);
    pause.reached.notified().await;
    assert!(lists_late_worktree(&fixture), "the worktree was made");

    let removed = ops::handle(
        &fixture.shared,
        Request::RemoveProject {
            project: fixture.project,
        },
    )
    .await;
    pause.resume.notify_one();
    let created = creating.await.unwrap();

    assert!(matches!(removed, Ok(Response::Done)), "{removed:?}");
    assert!(
        matches!(
            created,
            Err(ensemblr_protocol::Failure::UnknownProject { .. })
        ),
        "{created:?}"
    );
    assert!(fixture.shared.state.records().workspaces.is_empty());
    assert_eq!(fixture.rows("workspace_places"), 0);
    assert!(!lists_late_worktree(&fixture), "the worktree went");
    assert_eq!(
        git(
            &fixture.users_checkout(),
            &["branch", "--format=%(refname:short)"]
        ),
        "main",
        "the cut branch went"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_creation_planned_for_a_removed_project_does_not_touch_the_same_clone_added_again() {
    let fixture = Fixture::new(&one("echo hello")).await;
    let pause = pause_creation(&fixture, PauseAt::BeforeLock);
    let stale = create_late(&fixture.shared, fixture.project);
    pause.reached.notified().await;

    let removed = ops::handle(
        &fixture.shared,
        Request::RemoveProject {
            project: fixture.project,
        },
    )
    .await;
    assert!(matches!(removed, Ok(Response::Done)), "{removed:?}");
    let added = ops::handle(
        &fixture.shared,
        Request::AddProject {
            path: fixture.users_checkout(),
        },
    )
    .await;
    let Ok(Response::Project { project }) = added else {
        panic!("no Project: {added:?}");
    };
    assert_ne!(project.id, fixture.project, "a new id");
    let fresh = create_late(&fixture.shared, project.id);
    let fresh = fresh.await.unwrap();
    assert!(fresh.is_ok(), "{fresh:?}");

    pause.resume.notify_one();
    let stale = stale.await.unwrap();

    assert!(
        matches!(
            stale,
            Err(ensemblr_protocol::Failure::UnknownProject { .. })
        ),
        "{stale:?}"
    );
    assert!(lists_late_worktree(&fixture), "the new worktree stands");
    assert_eq!(fixture.shared.state.records().workspaces.len(), 1);
}

/// A command, for any shell, that ignores `SIGTERM`, says so by making
/// `ready` in the checkout, and stays.
const IGNORES_TERM: &str = "sh -c 'trap \\\"\\\" TERM; : > ready; sleep 30'";

/// Waits until the run of [`IGNORES_TERM`] says its handler is in place.
///
/// # Arguments
///
/// * `fixture` - the daemon whose checkout the run executes in.
///
/// # Panics
///
/// When the run doesn't get there in 40 seconds.
async fn wait_for_ready(fixture: &Fixture) {
    let ready = fixture.checkout().join("ready");
    let deadline = Instant::now() + Duration::from_secs(40);
    while !ready.exists() {
        assert!(Instant::now() < deadline, "the run never got ready");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_removal_refused_for_a_live_workspace_leaves_the_automations_run_running() {
    let fixture = Fixture::new(&one("sleep 30")).await;
    fixture.enable_declared("job").await;
    fixture.tick(T0 + MINUTE + 1_000).await;
    let deadline = Instant::now() + Duration::from_secs(40);
    while !matches!(
        fixture.latest("job").map(|run| run.outcome),
        Some(RunOutcome::Running)
    ) {
        assert!(Instant::now() < deadline, "the run never started");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let created = ops::handle(
        &fixture.shared,
        Request::CreateWorkspace(ensemblr_protocol::NewWorkspace {
            id: None,
            project: fixture.project,
            source: ensemblr_protocol::SourceRequest::DefaultBranch,
            base: None,
            name: Some("live".to_owned()),
            prompt: None,
        }),
    )
    .await;
    assert!(
        matches!(created, Ok(Response::Workspace { .. })),
        "{created:?}"
    );

    let removed = ops::handle(
        &fixture.shared,
        Request::RemoveProject {
            project: fixture.project,
        },
    )
    .await;

    assert!(
        matches!(
            removed,
            Err(ensemblr_protocol::Failure::ProjectHasWorkspaces { count: 1 })
        ),
        "{removed:?}"
    );
    let run = fixture.latest("job").unwrap();
    let job = fixture.shared.automations.job_of(run.id).unwrap();
    assert!(matches!(
        crate::compute_queue::report(&fixture.shared, job).map(|report| report.view.state),
        Some(ensemblr_protocol::JobState::Running { .. })
    ));
    assert_eq!(run.outcome, RunOutcome::Running);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_removal_whose_run_does_not_end_in_time_is_refused() {
    let fixture = Fixture::new(&one(IGNORES_TERM)).await;
    fixture.enable_declared("job").await;
    fixture.tick(T0 + MINUTE + 1_000).await;
    let deadline = Instant::now() + Duration::from_secs(40);
    while !matches!(
        fixture.latest("job").map(|run| run.outcome),
        Some(RunOutcome::Running)
    ) {
        assert!(Instant::now() < deadline, "the run never started");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }

    wait_for_ready(&fixture).await;
    let refused = crate::automation::removing_within(
        &fixture.shared,
        fixture.project,
        Duration::from_millis(300),
    )
    .await;

    assert!(
        matches!(
            refused,
            Err(ensemblr_protocol::Failure::Automation(
                ensemblr_protocol::AutomationFailure::Busy { .. }
            ))
        ),
        "{:?}",
        refused.map(|_| ())
    );
    assert!(
        fixture
            .shared
            .state
            .records()
            .projects
            .contains_key(&fixture.project)
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_refresh_or_enable_that_waited_behind_a_removal_finds_the_project_gone() {
    let fixture = Fixture::new(&one("echo hello")).await;
    fixture.enable_declared("job").await;
    let folder = places::project_dir(&fixture.shared.config.places, fixture.project);
    let gate = fixture.shared.automations.gate(fixture.project);
    let held = gate.lock_owned().await;
    let removing = tokio::spawn({
        let shared = Arc::clone(&fixture.shared);
        let project = fixture.project;
        async move { ops::handle(&shared, Request::RemoveProject { project }).await }
    });
    tokio::time::sleep(Duration::from_millis(300)).await;
    let project = fixture.project;
    let waiting: Vec<_> = [
        AutomationRequest::Refresh { project },
        AutomationRequest::Enable {
            project,
            automation: name("job"),
            shown: Shown::Command {
                command: "echo hello".to_owned(),
            },
        },
    ]
    .into_iter()
    .map(|request| {
        let shared = Arc::clone(&fixture.shared);
        tokio::spawn(async move { crate::automation::handle(&shared, request).await })
    })
    .collect();
    tokio::time::sleep(Duration::from_millis(300)).await;

    drop(held);
    let removed = removing.await.unwrap();

    assert!(matches!(removed, Ok(Response::Done)), "{removed:?}");
    for answer in waiting {
        let answer = answer.await.unwrap();
        assert!(
            matches!(
                answer,
                Err(ensemblr_protocol::Failure::UnknownProject { .. })
            ),
            "{answer:?}"
        );
    }
    assert!(!folder.exists(), "a waiting request recreated the checkout");
    let enabled = store::enabled(&fixture.shared.state.store(), project).unwrap();
    assert!(enabled.is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_queued_run_that_cannot_be_checked_starts_nothing_and_blames_no_change() {
    let temp = tempfile::tempdir().unwrap();
    let ran = temp.path().join("ran");
    let fixture = Fixture::new(&one(&format!("touch '{}'", ran.display()))).await;
    fixture.enable_declared("job").await;
    let gate = fixture.shared.automations.gate(fixture.project);
    let held = Arc::clone(&gate).lock_owned().await;
    let mut running = pin!(fixture.run_now("job"));
    let mut breaking = pin!(Arc::clone(&gate).lock_owned());
    tokio::select! {
        biased;
        _ = &mut running => panic!("it didn't wait for the gate"),
        _ = &mut breaking => panic!("the gate was held"),
        () = std::future::ready(()) => {}
    }

    drop(held);
    let (started, ()) = tokio::join!(running, async {
        let _between_submit_and_preparation = breaking.await;
        fixture
            .shared
            .state
            .store()
            .local(|sql| {
                sql.execute_batch("ALTER TABLE automation_enabled RENAME TO automation_lost")?;
                Ok(())
            })
            .unwrap();
    });
    started.unwrap();
    let run = fixture.wait_ended("job").await;

    assert_eq!(run.outcome, RunOutcome::Cancelled);
    assert_eq!(
        run.reason.as_deref(),
        Some("couldn't check whether it may still start")
    );
    assert!(!ran.exists(), "no process started");
}
