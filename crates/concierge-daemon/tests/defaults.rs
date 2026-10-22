//! The defaults a new Task starts with, set in Settings or with
//! `concierge defaults` (ADR 0040), driven through `concierge-client` with
//! the fake `claude` from phase 2. Nothing here starts a `claude` below
//! Full access, so the sandbox is a stand-in that never runs.

#[allow(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod support;

use concierge_client::{AutomationSpec, ClientError, FailureKind, NewTaskDefaults, TriggerSpec};
use concierge_core::{AccessLevel, ApprovalMode, Grant};
use support::{Fake, HANDSHAKE, Harness, REPLY};

/// A daemon with a sandbox, so every level can be chosen.
fn harness() -> Harness {
    Harness::with(&Fake {
        scenario: HANDSHAKE,
        sandbox: true,
        ..Fake::default()
    })
}

fn defaults(
    access: AccessLevel,
    approval_mode: ApprovalMode,
    grants: &[Grant],
    follow_last_choice: bool,
) -> NewTaskDefaults {
    NewTaskDefaults {
        access,
        approval_mode,
        grants: grants.to_vec(),
        follow_last_choice,
        model: None,
        thinking_level: None,
        harness: None,
        account: Some(concierge_core::AccountChoice::ThisMachineOnly),
    }
}

fn refused_as(error: &ClientError, kind: FailureKind) -> bool {
    matches!(error, ClientError::Daemon(failure) if failure.kind == kind)
}

#[tokio::test(flavor = "multi_thread")]
async fn with_nothing_stored_the_defaults_are_full_access_ask_no_grants_and_following() {
    let harness = harness();
    let client = harness.client().await;

    let stored = client.new_task_defaults().await.unwrap().defaults;

    assert_eq!(
        stored,
        defaults(AccessLevel::FullAccess, ApprovalMode::Ask, &[], true)
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn the_defaults_set_are_read_back_in_grant_order_without_repeats() {
    let harness = harness();
    let client = harness.client().await;

    let answered = client
        .set_new_task_defaults(defaults(
            AccessLevel::FullAccess,
            ApprovalMode::Auto,
            &[
                Grant::ComputerUse,
                Grant::BrowserControl,
                Grant::ComputerUse,
            ],
            false,
        ))
        .await
        .unwrap()
        .defaults;
    let read = client.new_task_defaults().await.unwrap().defaults;

    let expected = defaults(
        AccessLevel::FullAccess,
        ApprovalMode::Auto,
        &[Grant::BrowserControl, Grant::ComputerUse],
        false,
    );
    assert_eq!(answered, expected);
    assert_eq!(read, expected);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_defaults_survive_a_daemon_restart() {
    let mut harness = harness();
    let client = harness.client().await;
    let set = defaults(
        AccessLevel::FolderAccess,
        ApprovalMode::Auto,
        &[Grant::BrowserControl],
        false,
    );
    client.set_new_task_defaults(set.clone()).await.unwrap();
    drop(client);

    harness.stop().await;
    harness.restart();
    let client = harness.client().await;

    assert_eq!(client.new_task_defaults().await.unwrap().defaults, set);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_new_task_starts_with_the_defaults_including_their_grants() {
    let harness = harness();
    let client = harness.client().await;
    client
        .set_new_task_defaults(defaults(
            AccessLevel::HomeAccess,
            ApprovalMode::Auto,
            &[Grant::BrowserControl],
            true,
        ))
        .await
        .unwrap();

    let task = client
        .create_task_with_defaults(None, Vec::new())
        .await
        .unwrap();

    assert_eq!(task.access, AccessLevel::HomeAccess);
    assert_eq!(task.approval_mode, ApprovalMode::Auto);
    assert_eq!(task.grants, [Grant::BrowserControl]);
}

#[tokio::test(flavor = "multi_thread")]
async fn default_grants_the_requested_level_does_not_permit_are_left_off() {
    let harness = harness();
    let client = harness.client().await;
    client
        .set_new_task_defaults(defaults(
            AccessLevel::FullAccess,
            ApprovalMode::Ask,
            &[Grant::BrowserControl, Grant::ComputerUse],
            true,
        ))
        .await
        .unwrap();

    let home = client
        .create_task_holding(Some(AccessLevel::HomeAccess), None, None, Vec::new(), None)
        .await
        .unwrap();
    let sandboxed = client
        .create_task_holding(Some(AccessLevel::Sandboxed), None, None, Vec::new(), None)
        .await
        .unwrap();

    assert_eq!(home.grants, [Grant::BrowserControl]);
    assert_eq!(sandboxed.grants, Vec::<Grant>::new());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_request_that_names_no_grants_starts_with_none_whatever_the_defaults_hold() {
    let harness = harness();
    let client = harness.client().await;
    client
        .set_new_task_defaults(defaults(
            AccessLevel::FullAccess,
            ApprovalMode::Ask,
            &[Grant::BrowserControl],
            true,
        ))
        .await
        .unwrap();

    let at = client
        .create_task_at(AccessLevel::FullAccess, ApprovalMode::Ask, None, Vec::new())
        .await
        .unwrap();
    let empty = client
        .create_task_holding(None, None, None, Vec::new(), Some(Vec::new()))
        .await
        .unwrap();

    assert_eq!(at.grants, Vec::<Grant>::new());
    assert_eq!(empty.grants, Vec::<Grant>::new());
    assert_eq!(empty.access, AccessLevel::FullAccess);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_request_that_names_grants_gets_exactly_those() {
    let harness = harness();
    let client = harness.client().await;
    client
        .set_new_task_defaults(defaults(
            AccessLevel::FullAccess,
            ApprovalMode::Ask,
            &[Grant::BrowserControl],
            true,
        ))
        .await
        .unwrap();

    let task = client
        .create_task_holding(None, None, None, Vec::new(), Some(vec![Grant::ComputerUse]))
        .await
        .unwrap();
    let refused = client
        .create_task_holding(
            Some(AccessLevel::Sandboxed),
            None,
            None,
            Vec::new(),
            Some(vec![Grant::BrowserControl]),
        )
        .await
        .unwrap_err();

    assert_eq!(task.grants, [Grant::ComputerUse]);
    assert!(
        refused_as(&refused, FailureKind::GrantNeedsHigherAccess),
        "{refused:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn switching_a_task_changes_the_defaults_while_they_follow_the_last_choice() {
    let harness = harness();
    let client = harness.client().await;
    client
        .set_new_task_defaults(defaults(
            AccessLevel::FullAccess,
            ApprovalMode::Ask,
            &[Grant::BrowserControl],
            true,
        ))
        .await
        .unwrap();
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();

    client
        .set_access_level(task.id, AccessLevel::HomeAccess)
        .await
        .unwrap();
    client
        .set_approval_mode(task.id, ApprovalMode::Auto)
        .await
        .unwrap();

    // The level and mode follow; the Grants stay where Settings put them.
    assert_eq!(
        client.new_task_defaults().await.unwrap().defaults,
        defaults(
            AccessLevel::HomeAccess,
            ApprovalMode::Auto,
            &[Grant::BrowserControl],
            true
        )
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn switching_a_task_changes_nothing_once_following_is_off() {
    let harness = harness();
    let client = harness.client().await;
    let set = defaults(
        AccessLevel::FolderAccess,
        ApprovalMode::Ask,
        &[Grant::BrowserControl],
        false,
    );
    client.set_new_task_defaults(set.clone()).await.unwrap();
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();

    client
        .set_access_level(task.id, AccessLevel::HomeAccess)
        .await
        .unwrap();
    client
        .set_approval_mode(task.id, ApprovalMode::Auto)
        .await
        .unwrap();
    let next = client
        .create_task_with_defaults(None, Vec::new())
        .await
        .unwrap();

    assert_eq!(client.new_task_defaults().await.unwrap().defaults, set);
    assert_eq!(next.access, AccessLevel::FolderAccess);
    assert_eq!(next.approval_mode, ApprovalMode::Ask);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_level_lowered_by_following_leaves_grants_it_cannot_hold_off_new_tasks() {
    let harness = harness();
    let client = harness.client().await;
    client
        .set_new_task_defaults(defaults(
            AccessLevel::FullAccess,
            ApprovalMode::Ask,
            &[Grant::BrowserControl, Grant::ComputerUse],
            true,
        ))
        .await
        .unwrap();
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    client
        .set_access_level(task.id, AccessLevel::FolderAccess)
        .await
        .unwrap();

    let read = client.new_task_defaults().await.unwrap().defaults;
    let next = client
        .create_task_with_defaults(None, Vec::new())
        .await
        .unwrap();

    assert_eq!(read.access, AccessLevel::FolderAccess);
    assert_eq!(read.grants, [Grant::BrowserControl]);
    assert_eq!(next.access, AccessLevel::FolderAccess);
    assert_eq!(next.grants, [Grant::BrowserControl]);
}

#[tokio::test(flavor = "multi_thread")]
async fn grants_a_lowered_level_could_not_hold_stay_off_when_a_later_switch_raises_it_again() {
    let harness = harness();
    let client = harness.client().await;
    client
        .set_new_task_defaults(defaults(
            AccessLevel::FullAccess,
            ApprovalMode::Ask,
            &[Grant::BrowserControl, Grant::ComputerUse],
            true,
        ))
        .await
        .unwrap();
    let lowered = client.create_task(ApprovalMode::Ask).await.unwrap();
    client
        .set_access_level(lowered.id, AccessLevel::Sandboxed)
        .await
        .unwrap();
    let raised = client.create_task(ApprovalMode::Ask).await.unwrap();
    client
        .set_access_level(raised.id, AccessLevel::FullAccess)
        .await
        .unwrap();

    let read = client.new_task_defaults().await.unwrap().defaults;
    let next = client
        .create_task_with_defaults(None, Vec::new())
        .await
        .unwrap();

    assert_eq!(read.access, AccessLevel::FullAccess);
    assert_eq!(read.grants, Vec::<Grant>::new());
    assert_eq!(next.access, AccessLevel::FullAccess);
    assert_eq!(next.grants, Vec::<Grant>::new());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_grant_below_its_floor_is_refused_and_nothing_is_stored() {
    let harness = harness();
    let client = harness.client().await;
    let before = client.new_task_defaults().await.unwrap().defaults;

    let refused = client
        .set_new_task_defaults(defaults(
            AccessLevel::HomeAccess,
            ApprovalMode::Auto,
            &[Grant::ComputerUse],
            false,
        ))
        .await
        .unwrap_err();

    assert!(
        refused_as(&refused, FailureKind::GrantNeedsHigherAccess),
        "{refused:?}"
    );
    assert_eq!(client.new_task_defaults().await.unwrap().defaults, before);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_level_this_machine_cannot_sandbox_is_refused_when_set() {
    let harness = Harness::start(HANDSHAKE);
    let client = harness.client().await;
    let before = client.new_task_defaults().await.unwrap().defaults;

    let refused = client
        .set_new_task_defaults(defaults(
            AccessLevel::HomeAccess,
            ApprovalMode::Ask,
            &[],
            true,
        ))
        .await
        .unwrap_err();
    let full = client
        .set_new_task_defaults(defaults(
            AccessLevel::FullAccess,
            ApprovalMode::Auto,
            &[],
            true,
        ))
        .await
        .unwrap()
        .defaults;

    assert!(
        refused_as(&refused, FailureKind::SandboxUnavailable),
        "{refused:?}"
    );
    assert_eq!(before.access, AccessLevel::FullAccess);
    assert_eq!(full.approval_mode, ApprovalMode::Auto);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_automations_run_keeps_its_own_settings_whatever_the_defaults() {
    let harness = Harness::with(&Fake {
        scenario: &format!("{HANDSHAKE}{REPLY}"),
        sandbox: true,
        ..Fake::default()
    });
    let client = harness.client().await;
    client
        .set_new_task_defaults(defaults(
            AccessLevel::HomeAccess,
            ApprovalMode::Auto,
            &[Grant::BrowserControl],
            true,
        ))
        .await
        .unwrap();
    let automation = client
        .create_automation(AutomationSpec {
            name: "Receipts".to_owned(),
            prompt: "Sort the new receipts".to_owned(),
            project: None,
            folders: Vec::new(),
            read_only: Vec::new(),
            access: AccessLevel::FolderAccess,
            grants: Vec::new(),
            approval_mode: ApprovalMode::Ask,
            trigger: TriggerSpec::LoginOrWake,
            machines: None,
        })
        .await
        .unwrap();

    let run = client
        .run_automation_now(automation.id)
        .await
        .unwrap()
        .started()
        .unwrap();

    let tasks = client.list_tasks(false).await.unwrap();
    let task = tasks.iter().find(|task| task.id == run.task).unwrap();
    assert_eq!(task.access, AccessLevel::FolderAccess);
    assert_eq!(task.approval_mode, ApprovalMode::Ask);
    assert_eq!(task.grants, Vec::<Grant>::new());
}
