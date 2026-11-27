//! `MoveSession` through the daemon (phase 8, Builder A): a tab moved
//! before another takes a rank between its new neighbours', every
//! summaries subscriber sees it, a restart keeps the order, and the moves
//! the daemon refuses.

#[allow(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod support;

use ensemblr_client::{ClientError, Failure, SessionSummary, WorkspacesEvent};
use ensemblr_core::SessionId;
use support::sessions::{PATIENCE, World, fake};
use tokio::time::timeout;

/// The open tabs among `summaries`, in the strip's order: by rank, then id.
fn order(summaries: &[SessionSummary], of: &[SessionId]) -> Vec<SessionId> {
    let mut tabs: Vec<&SessionSummary> = summaries
        .iter()
        .filter(|summary| of.contains(&summary.id))
        .collect();
    tabs.sort_by(|one, two| (&one.rank, one.id).cmp(&(&two.rank, two.id)));
    tabs.into_iter().map(|summary| summary.id).collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn moving_a_session_reorders_the_tabs() {
    let mut world = World::new(fake(50.0), None).await;
    let mut tabs = Vec::new();
    for _ in 0..3 {
        tabs.push(world.open("hello", "go").await.id);
    }
    let (first, second, third) = (tabs[0], tabs[1], tabs[2]);
    let mut summaries = world.client.subscribe_workspaces().await.unwrap();
    assert_eq!(order(summaries.sessions(), &tabs), [first, second, third]);

    let moved = world.client.move_session(third, Some(first)).await.unwrap();
    assert_eq!(moved.id, third);
    assert_ne!(moved.rank, "");
    let seen = timeout(PATIENCE, async {
        loop {
            if let WorkspacesEvent::SessionsChanged(changed) = summaries.next().await.unwrap()
                && changed
                    .iter()
                    .any(|summary| summary.id == third && summary.rank == moved.rank)
            {
                return;
            }
        }
    })
    .await;
    assert!(seen.is_ok(), "the summaries never told of the move");
    world.client.move_session(first, None).await.unwrap();
    let now = world.client.subscribe_workspaces().await.unwrap();
    assert_eq!(order(now.sessions(), &tabs), [third, second, first]);
    drop((summaries, now));

    world.restart(None).await;
    let again = world.client.subscribe_workspaces().await.unwrap();
    assert_eq!(
        order(again.sessions(), &tabs),
        [third, second, first],
        "a restart keeps the order"
    );
    drop(again);
    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn new_tabs_take_a_rank_only_after_the_workspace_has_ranked_tabs() {
    let mut world = World::new(fake(50.0), None).await;
    let first = world.open("hello", "go").await;
    let second = world.open("hello", "go").await;
    assert!(first.rank.is_empty() && second.rank.is_empty());

    let moved = world.client.move_session(first.id, None).await.unwrap();
    let third = world.open("hello", "go").await;
    assert!(third.rank > moved.rank);

    world.restart(None).await;
    let summaries = world.client.subscribe_workspaces().await.unwrap();
    let tabs = [first.id, second.id, third.id];
    assert_eq!(
        order(summaries.sessions(), &tabs),
        [second.id, first.id, third.id]
    );
    drop(summaries);
    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_move_before_itself_or_a_closed_tab_is_refused() {
    let world = World::new(fake(50.0), None).await;
    let one = world.open("hello", "go").await.id;
    let two = world.open("hello", "go").await.id;
    let itself = world.client.move_session(one, Some(one)).await;
    assert!(
        matches!(
            &itself,
            Err(ClientError::Daemon(Failure::InvalidRequest { field })) if field == "before"
        ),
        "{itself:?}"
    );
    world.client.close_session(two).await.unwrap();
    let closed = world.client.move_session(two, Some(one)).await;
    assert!(
        matches!(
            closed,
            Err(ClientError::Daemon(Failure::SessionClosed { .. }))
        ),
        "{closed:?}"
    );
    let before_closed = world.client.move_session(one, Some(two)).await;
    assert!(
        matches!(
            &before_closed,
            Err(ClientError::Daemon(Failure::InvalidRequest { field })) if field == "before"
        ),
        "{before_closed:?}"
    );
    world.shutdown().await;
}
