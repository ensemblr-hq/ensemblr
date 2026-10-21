//! Two Machines of one Account agree on the Harness a Task ended up on
//! (ADR 0088): a change made on one before the first message reaches the
//! other, and the first message fixes it on both.
#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

#[allow(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod support;

use std::future::Future;
use std::time::Duration;

use concierge_client::{Client, TaskEvent, TaskInfo, TaskSubscription, TurnOutcome, Update};
use concierge_core::{ApprovalMode, Harness as TaskHarness, TaskId};
use support::server::{Server, open};
use support::{Fake, HANDSHAKE, Harness, PATIENCE, turn_finished, updates_until};
use tokio::time::{sleep, timeout};

const ADA: &str = "ada@example.com";

fn with_codex() -> Harness {
    Harness::with(&Fake {
        scenario: HANDSHAKE,
        codex: true,
        ..Fake::default()
    })
}

/// Calls `check` until it answers, failing the test if it doesn't in time.
async fn until<T, F, Fut>(what: &str, mut check: F) -> T
where
    F: FnMut() -> Fut,
    Fut: Future<Output = Option<T>>,
{
    timeout(PATIENCE, async {
        loop {
            if let Some(found) = check().await {
                return found;
            }
            sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .unwrap_or_else(|_| panic!("timed out waiting for {what}"))
}

/// Waits until `client` lists `task` and `check` likes it.
async fn listed_with(client: &Client, task: TaskId, check: impl Fn(&TaskInfo) -> bool) -> TaskInfo {
    until("the Task in the Task list", || async {
        client
            .list_tasks(false)
            .await
            .unwrap()
            .into_iter()
            .find(|info| info.id == task && check(info))
    })
    .await
}

/// Waits for an update that says the Task runs on `harness`.
async fn moved_to(subscription: &mut TaskSubscription, harness: TaskHarness) {
    loop {
        match timeout(PATIENCE, subscription.next())
            .await
            .expect("an event in time")
            .expect("a working subscription")
        {
            TaskEvent::Update(Update::TaskChanged { task }) if task.harness == harness => return,
            TaskEvent::Update(_) => {}
            other => panic!("expected an update, got {other:?}"),
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_task_moved_to_codex_on_one_machine_runs_on_codex_on_the_other() {
    let server = Server::start(open()).await;
    let a = with_codex();
    let b = with_codex();
    let ac = a.client().await;
    let bc = b.client().await;
    server.sign_in(&ac, ADA).await;
    server.sign_in(&bc, ADA).await;
    let task = ac.create_task(ApprovalMode::Ask).await.unwrap();
    // B has the Task open, so it follows the change as it arrives.
    listed_with(&bc, task.id, |_| true).await;
    let mut watching = bc.subscribe_task(task.id).await.unwrap();

    ac.set_harness(task.id, TaskHarness::Codex).await.unwrap();

    moved_to(&mut watching, TaskHarness::Codex).await;
    let mut subscription = bc.subscribe_task(task.id).await.unwrap();
    bc.send_message(task.id, "hello", Vec::new()).await.unwrap();
    let updates = updates_until(&mut subscription, turn_finished).await;
    assert!(matches!(
        updates.last(),
        Some(Update::TurnFinished {
            outcome: TurnOutcome::Completed
        })
    ));
    assert_eq!(b.codex_threads().len(), 1);
    assert_eq!(b.started(), Vec::<u32>::new());
    // The first message, written on B, fixes the Harness on A too.
    let on_a = listed_with(&ac, task.id, |info| !info.can_change_harness).await;
    assert_eq!(on_a.harness, TaskHarness::Codex);
}
