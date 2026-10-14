//! Grants on a Task: the floors, what `claude` starts with, and what stays
//! across a restart or a lower Access level (ADR 0008, ADR 0022).
//!
//! The sandbox is the stand-in from `tests/support` that records its
//! arguments and runs the fake `claude` unconfined.
#![cfg(target_os = "linux")]
#![expect(
    clippy::unwrap_used,
    reason = "helpers outside #[test] functions fail the test by panicking"
)]

#[allow(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod support;

use concierge_client::{
    ClientError, Entry, EntryKind, FailureKind, GrantAvailability, TaskInfo, TaskSubscription,
    Update,
};
use concierge_core::{AccessLevel, ApprovalMode, Grant, TaskId};
use support::{Fake, HANDSHAKE, Harness, REPLY, turn_finished, updates_until};

fn harness() -> Harness {
    Harness::with(&Fake {
        scenario: &format!("{HANDSHAKE}{REPLY}"),
        sandbox: true,
        ..Fake::default()
    })
}

async fn create(
    harness: &Harness,
    access: AccessLevel,
    grants: Vec<Grant>,
) -> Result<TaskInfo, ClientError> {
    harness
        .client()
        .await
        .create_task_holding(
            Some(access),
            Some(ApprovalMode::Ask),
            None,
            Vec::new(),
            Some(grants),
        )
        .await
}

fn refused_for_access(error: &ClientError) -> bool {
    matches!(error, ClientError::Daemon(failure)
        if failure.kind == FailureKind::GrantNeedsHigherAccess)
}

/// The Grants each Grant entry in `history` says were switched on and off.
fn grant_switches(history: &[Entry]) -> Vec<(Vec<Grant>, Vec<Grant>)> {
    history
        .iter()
        .filter_map(|entry| match &entry.kind {
            EntryKind::GrantsChanged {
                switched_on,
                switched_off,
            } => Some((switched_on.clone(), switched_off.clone())),
            _ => None,
        })
        .collect()
}

/// Whether `entry` says the Access level changed.
fn changes_level(entry: &Entry) -> bool {
    matches!(entry.kind, EntryKind::AccessChanged { .. })
}

/// Whether `entry` says the Access level or a Grant changed.
fn changes_access(entry: &Entry) -> bool {
    changes_level(entry) || matches!(entry.kind, EntryKind::GrantsChanged { .. })
}

/// Sends a message and waits for the turn to end, so `claude` has started.
async fn run_a_turn(harness: &Harness, task: TaskId) -> Vec<String> {
    let client = harness.client().await;
    let mut subscription: TaskSubscription = client.subscribe_task(task).await.unwrap();
    client.send_message(task, "go", Vec::new()).await.unwrap();
    updates_until(&mut subscription, turn_finished).await;
    harness.arguments()
}

#[tokio::test(flavor = "multi_thread")]
async fn computer_use_cannot_be_held_from_the_start_below_full_access() {
    let harness = harness();

    let error = create(&harness, AccessLevel::HomeAccess, vec![Grant::ComputerUse])
        .await
        .unwrap_err();

    assert!(refused_for_access(&error), "{error:?}");
    assert!(
        error.to_string().contains("Computer use needs Full access"),
        "{error}"
    );
    let tasks = harness.client().await.list_tasks(true).await.unwrap();
    assert!(tasks.is_empty(), "{tasks:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_grant_cannot_be_switched_on_below_its_floor() {
    let harness = harness();
    let task = create(&harness, AccessLevel::Sandboxed, Vec::new())
        .await
        .unwrap();
    let client = harness.client().await;

    for grant in Grant::ALL {
        let error = client.set_grant(task.id, grant, true).await.unwrap_err();
        assert!(refused_for_access(&error), "{grant}: {error:?}");
    }

    let history = client.history(task.id, None, 100).await.unwrap().entries;
    assert!(!history.iter().any(changes_access), "{history:?}");
    assert_eq!(
        client.list_tasks(false).await.unwrap()[0].grants,
        Vec::<Grant>::new()
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn browser_control_starts_claude_with_chrome_and_without_it_claude_is_told_not_to() {
    let harness = harness();
    let plain = create(&harness, AccessLevel::FolderAccess, Vec::new())
        .await
        .unwrap();
    let granted = create(
        &harness,
        AccessLevel::FolderAccess,
        vec![Grant::BrowserControl],
    )
    .await
    .unwrap();
    assert_eq!(granted.grants, [Grant::BrowserControl]);

    let without = run_a_turn(&harness, plain.id).await;
    assert!(without.contains(&"--no-chrome".to_owned()), "{without:?}");
    assert!(!without.contains(&"--chrome".to_owned()), "{without:?}");
    let with = run_a_turn(&harness, granted.id).await;
    assert!(with.contains(&"--chrome".to_owned()), "{with:?}");
    assert!(!with.contains(&"--no-chrome".to_owned()), "{with:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn switching_a_grant_is_recorded_and_takes_effect_at_the_next_message() {
    let harness = harness();
    let task = create(&harness, AccessLevel::FolderAccess, Vec::new())
        .await
        .unwrap();
    let client = harness.client().await;
    run_a_turn(&harness, task.id).await;

    client
        .set_grant(task.id, Grant::BrowserControl, true)
        .await
        .unwrap();
    let on = run_a_turn(&harness, task.id).await;
    client
        .set_grant(task.id, Grant::BrowserControl, false)
        .await
        .unwrap();
    let off = run_a_turn(&harness, task.id).await;

    assert!(on.contains(&"--chrome".to_owned()), "{on:?}");
    assert!(off.contains(&"--no-chrome".to_owned()), "{off:?}");
    let (history, _) = client.attach(task.id).await.unwrap();
    assert_eq!(
        grant_switches(&history),
        [
            (vec![Grant::BrowserControl], Vec::new()),
            (Vec::new(), vec![Grant::BrowserControl]),
        ]
    );
    assert!(!history.iter().any(changes_level), "{history:?}");
    assert_eq!(
        client.list_tasks(false).await.unwrap()[0].grants,
        Vec::<Grant>::new()
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_subscriber_sees_a_grant_switched_on_not_a_change_of_level() {
    let harness = harness();
    let task = create(&harness, AccessLevel::FullAccess, Vec::new())
        .await
        .unwrap();
    let client = harness.client().await;
    let mut subscription = client.subscribe_task(task.id).await.unwrap();

    client
        .set_grant(task.id, Grant::BrowserControl, true)
        .await
        .unwrap();

    let updates = updates_until(
        &mut subscription,
        |update| matches!(update, Update::Entry { entry } if changes_access(entry)),
    )
    .await;
    let Some(Update::Entry { entry }) = updates.last() else {
        panic!("{updates:?}");
    };
    assert_eq!(
        grant_switches(std::slice::from_ref(entry)),
        [(vec![Grant::BrowserControl], Vec::new())]
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn switching_a_grant_it_already_has_in_that_state_changes_nothing() {
    let harness = harness();
    let task = create(
        &harness,
        AccessLevel::FolderAccess,
        vec![Grant::BrowserControl],
    )
    .await
    .unwrap();
    let client = harness.client().await;

    client
        .set_grant(task.id, Grant::BrowserControl, true)
        .await
        .unwrap();
    client
        .set_grant(task.id, Grant::ComputerUse, false)
        .await
        .unwrap();

    let history = client.history(task.id, None, 100).await.unwrap().entries;
    assert!(!history.iter().any(changes_access), "{history:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn lowering_the_level_switches_a_grant_off_and_says_so() {
    let harness = harness();
    let task = create(
        &harness,
        AccessLevel::FolderAccess,
        vec![Grant::BrowserControl],
    )
    .await
    .unwrap();
    let client = harness.client().await;

    client
        .set_access_level(task.id, AccessLevel::Sandboxed)
        .await
        .unwrap();

    let listed = client.list_tasks(false).await.unwrap();
    assert_eq!(listed[0].access, AccessLevel::Sandboxed);
    assert_eq!(listed[0].grants, Vec::<Grant>::new());
    let history = client.history(task.id, None, 100).await.unwrap().entries;
    assert!(history.iter().any(|entry| matches!(&entry.kind,
        EntryKind::AccessChanged { access: AccessLevel::Sandboxed, grants } if grants.is_empty())));
    let notices: Vec<&str> = history
        .iter()
        .filter_map(|entry| match &entry.kind {
            EntryKind::Notice { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(notices.len(), 1, "{notices:?}");
    assert!(
        notices[0].contains("Browser control switched off"),
        "{notices:?}"
    );
    assert!(notices[0].contains("Sandboxed"), "{notices:?}");
    // Raising the level again doesn't bring it back.
    client
        .set_access_level(task.id, AccessLevel::FolderAccess)
        .await
        .unwrap();
    assert_eq!(
        client.list_tasks(false).await.unwrap()[0].grants,
        Vec::<Grant>::new()
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn lowering_the_level_keeps_the_grants_it_still_permits() {
    let harness = harness();
    let task = create(
        &harness,
        AccessLevel::HomeAccess,
        vec![Grant::BrowserControl],
    )
    .await
    .unwrap();
    let client = harness.client().await;

    client
        .set_access_level(task.id, AccessLevel::FolderAccess)
        .await
        .unwrap();

    let listed = client.list_tasks(false).await.unwrap();
    assert_eq!(listed[0].grants, [Grant::BrowserControl]);
    let history = client.history(task.id, None, 100).await.unwrap().entries;
    assert!(
        !history
            .iter()
            .any(|entry| matches!(entry.kind, EntryKind::Notice { .. })),
        "{history:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_grant_survives_a_daemon_restart() {
    let mut harness = harness();
    let task = create(
        &harness,
        AccessLevel::FolderAccess,
        vec![Grant::BrowserControl],
    )
    .await
    .unwrap();
    run_a_turn(&harness, task.id).await;

    harness.stop().await;
    harness.restart();

    let listed = harness.client().await.list_tasks(false).await.unwrap();
    assert_eq!(listed[0].grants, [Grant::BrowserControl]);
    let again = run_a_turn(&harness, task.id).await;
    assert!(again.contains(&"--chrome".to_owned()), "{again:?}");
    assert!(
        again
            .iter()
            .any(|argument| argument.starts_with("--resume=")),
        "{again:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn the_daemon_says_which_grants_this_machine_can_provide() {
    let harness = harness();

    let statuses = harness.client().await.check_grants().await.unwrap();

    let availability = |grant| {
        statuses
            .iter()
            .find(|status| status.grant == grant)
            .map(|status| status.availability.clone())
    };
    assert_eq!(
        availability(Grant::BrowserControl),
        Some(GrantAvailability::Available)
    );
    assert!(matches!(
        availability(Grant::ComputerUse),
        Some(GrantAvailability::Unavailable { .. })
    ));
}
