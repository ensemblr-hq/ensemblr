//! Following the Base branch: it takes the tip that is fetched already, asks no
//! remote, waits once, and leaves the checkout alone when it can't tell whether
//! a run is open.

use std::sync::Arc;
use std::task::{Context, Waker};
use std::time::Duration;

use ensemblr_core::automation::declaration::Action;
use ensemblr_protocol::{AutomationRequest, AutomationResponse};

use super::fixture::{Fixture, name, one, settings};
use crate::PATIENCE;
use crate::automation::{FOLLOWS_AT_ONCE, fetch};
use crate::git::read::tests::git;
use crate::state::lock;

/// Merges `settings` into the remote of `fixture`, which the user then fetches
/// in their own shell, after which the remote is gone.
fn fetched_by_hand(fixture: &Fixture, settings: &str) {
    fixture.merge(settings);
    git(&fixture.users_checkout(), &["fetch", "--quiet", "origin"]);
    std::fs::rename(fixture.remote(), fixture.temp.path().join("gone.git")).unwrap();
}

/// The command `fixture`'s checkout declares for `job`.
fn declared(fixture: &Fixture) -> Option<String> {
    let cached = fixture
        .shared
        .automations
        .cached(&fixture.shared, fixture.project);
    match &cached.declared?.get(&name("job"))?.action {
        Action::Command { command, .. } => Some(command.clone()),
        Action::Pickup { .. } => None,
    }
}

/// Waits until `done`.
///
/// # Panics
///
/// When it isn't after [`PATIENCE`].
async fn until(done: impl Fn() -> bool) {
    tokio::time::timeout(PATIENCE, async {
        while !done() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
}

/// How many Projects of `fixture` wait to be followed.
fn waiting(fixture: &Fixture) -> usize {
    lock(&fixture.shared.automations.following).len()
}

/// Has `fixture`'s Project followed and waits until that is over.
async fn follow(fixture: &Fixture) {
    let gate = fixture.shared.automations.gate(fixture.project);
    let held = gate.lock().await;
    fetch::follow_base(&fixture.shared, fixture.project, false);
    until(|| waiting(fixture) == 1).await;
    drop(held);
    until(|| waiting(fixture) == 0).await;
    let _over = gate.lock().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_tip_somebody_fetched_is_read_without_the_remote() {
    let fixture = Fixture::new(&one("true")).await;
    fixture.refresh().await;
    fetched_by_hand(&fixture, &one("false"));

    follow(&fixture).await;

    assert_eq!(declared(&fixture).as_deref(), Some("false"));
    assert_eq!(fixture.list().await.fetch_error, None);
}

/// Moves the remote-tracking Base branch of `fixture` to `revision`, as a fetch
/// after a forced push does.
fn moved_to(fixture: &Fixture, revision: &str) {
    let branch = "refs/remotes/origin/main";
    git(
        &fixture.users_checkout(),
        &["update-ref", branch, revision.trim()],
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_base_that_goes_back_to_what_was_read_clears_the_later_error() {
    let fixture = Fixture::new(&one("true")).await;
    fixture.refresh().await;
    let good = git(
        &fixture.users_checkout(),
        &["rev-parse", "refs/remotes/origin/main"],
    );
    fetched_by_hand(&fixture, "this is not = = toml");
    follow(&fixture).await;
    assert_ne!(fixture.list().await.fetch_error, None);

    moved_to(&fixture, &good);
    follow(&fixture).await;

    assert_eq!(fixture.list().await.fetch_error, None);
    assert_eq!(declared(&fixture).as_deref(), Some("true"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_remote_that_cant_be_reached_stays_said_when_the_base_did_not_move() {
    let fixture = Fixture::new(&one("true")).await;
    fixture.refresh().await;
    std::fs::rename(fixture.remote(), fixture.temp.path().join("gone.git")).unwrap();
    let failed = fetch::refresh(&fixture.shared, fixture.project).await;
    assert!(failed.is_err());

    follow(&fixture).await;

    assert_ne!(fixture.list().await.fetch_error, None);
}

#[tokio::test]
async fn a_base_waits_for_a_place_before_it_takes_its_projects_gate() {
    let fixture = Fixture::new(&one("true")).await;
    let automations = &fixture.shared.automations;
    let places = u32::try_from(FOLLOWS_AT_ONCE).unwrap();
    let others = automations.follows.acquire_many(places).await.unwrap();
    let mut followed = Box::pin(fetch::follow_when_idle(&fixture.shared, fixture.project));

    let polled = followed
        .as_mut()
        .poll(&mut Context::from_waker(Waker::noop()));

    assert!(polled.is_pending());
    assert!(automations.gate(fixture.project).try_lock().is_ok());
    drop(others);
    assert!(followed.await);
    let free = automations.follows.available_permits();
    assert_eq!(free, FOLLOWS_AT_ONCE);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_store_that_cant_say_whether_a_run_is_open_leaves_the_checkout_alone() {
    let fixture = Fixture::new(&one("true")).await;
    fixture.refresh().await;
    fetched_by_hand(&fixture, &one("false"));
    let project = fixture.project.to_string();
    fixture
        .shared
        .state
        .store()
        .read(|connection| {
            connection.execute(
                "INSERT INTO automation_runs (id, project, automation, cause, outcome, queued_at)
                 VALUES ('not an id', ?1, 'job', 'schedule', 'running', 0)",
                [&project],
            )?;
            Ok(())
        })
        .unwrap();

    follow(&fixture).await;

    assert_eq!(declared(&fixture).as_deref(), Some("true"));
}

/// On one thread every task that is ready has run by the time a sleep ends, so
/// each one that waits holds the gate by then.
#[tokio::test]
async fn a_base_that_moves_again_while_it_is_waited_for_adds_no_wait() {
    let fixture = Fixture::new(&one("true")).await;
    let gate = fixture.shared.automations.gate(fixture.project);
    let held = gate.lock().await;
    let before = Arc::strong_count(&gate);

    for _ in 0..3 {
        fetch::follow_base(&fixture.shared, fixture.project, false);
    }
    until(|| waiting(&fixture) == 1).await;

    assert_eq!(Arc::strong_count(&gate), before + 1);
    drop(held);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_run_that_is_open_is_waited_for() {
    let fixture = Fixture::new(&one("sleep 60")).await;
    fixture.enable_declared("job").await;
    fixture.run_now("job").await.unwrap();
    fixture.wait_running("job").await;
    fetched_by_hand(&fixture, &one("false"));

    let gate = fixture.shared.automations.gate(fixture.project);
    let held = gate.lock().await;
    fetch::follow_base(&fixture.shared, fixture.project, false);
    until(|| waiting(&fixture) == 1).await;
    drop(held);
    let _looked = gate.lock().await;

    assert_eq!(waiting(&fixture), 1);
    assert_eq!(declared(&fixture).as_deref(), Some("sleep 60"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_project_that_declares_nothing_is_listed_once_read_and_gets_no_checkout() {
    let fixture = Fixture::new(&settings(&[])).await;
    let listed = async || match fixture.request(AutomationRequest::Overview).await {
        Ok(AutomationResponse::Overview { projects }) => projects.len(),
        other => panic!("no overview: {other:?}"),
    };
    assert_eq!(listed().await, 0);

    fixture.refresh().await;

    assert_eq!(listed().await, 1);
    assert!(!fixture.checkout().exists());
}
