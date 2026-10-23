//! Two Machines of one Account agree on the Harness a Task ended up on
//! (ADR 0088): a change made on one before the first message reaches the
//! other with the first message, which fixes it on both (ADR 0097).
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

#[allow(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod support;

use std::future::Future;
use std::time::Duration;

use concierge_client::{Client, TaskInfo, TurnOutcome, Update};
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

#[tokio::test(flavor = "multi_thread")]
async fn a_task_moved_to_codex_on_one_machine_is_on_codex_on_the_other() {
    let server = Server::start(open()).await;
    let a = with_codex();
    let b = with_codex();
    let ac = a.client().await;
    let bc = b.client().await;
    server.sign_in(&ac, ADA).await;
    server.sign_in(&bc, ADA).await;
    let task = ac.create_task(ApprovalMode::Ask).await.unwrap();

    // The Harness changes until the first message, which the Task reaches
    // the other Machine with (ADR 0088, 0097): two Machines can't act on
    // one empty Task any more.
    ac.set_harness(task.id, TaskHarness::Codex).await.unwrap();
    let mut first = ac.subscribe_task(task.id).await.unwrap();
    ac.send_message(task.id, "first", Vec::new()).await.unwrap();
    let updates = updates_until(&mut first, turn_finished).await;
    assert!(
        matches!(
            updates.last(),
            Some(Update::TurnFinished {
                outcome: TurnOutcome::Completed
            })
        ),
        "{updates:?}"
    );
    assert_eq!(a.codex_threads().len(), 1);
    assert_eq!(a.started(), Vec::<u32>::new());

    let on_b = listed_with(&bc, task.id, |info| !info.can_change_harness).await;
    assert_eq!(on_b.harness, TaskHarness::Codex);
}
