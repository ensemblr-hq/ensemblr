//! A Session's record (spec 2; plan §5.1 #17): closing drops its queue and
//! says how many messages went; a rename, a model on the same Harness and
//! a thinking level stick across a restart, a model on another Harness is
//! refused, and the read marker clears the unread count.

#[allow(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod support;

use ensemblr_client::{ClientError, Failure, SessionState};
use ensemblr_core::{HarnessId, ThinkingLevel};
use support::sessions::{World, fake, follow_up, session_in};

#[tokio::test(flavor = "multi_thread")]
async fn closing_a_session_drops_its_queue_and_says_how_many() {
    let world = World::new(fake(2.0), Some(&follow_up("queue"))).await;
    let session = world.open("long", "go").await.id;
    let mut follow = world.follow(session).await;
    follow
        .until(|view| view.summary.state == SessionState::Running)
        .await;
    world.client.send_message(session, "one").await.unwrap();
    world.client.send_message(session, "two").await.unwrap();

    let dropped = world.client.close_session(session).await.unwrap();
    let again = world.client.close_session(session).await.unwrap();
    let refused = world.client.send_message(session, "three").await;

    assert_eq!((dropped, again), (2, 0));
    // The daemon shows the Session closed before it publishes the emptied
    // queue, so no message slips in between: wait for both.
    follow
        .until(|view| view.summary.state == SessionState::Closed && view.detail.queue.is_empty())
        .await;
    assert_eq!(
        (follow.view.summary.queued, follow.view.detail.queue.len()),
        (0, 0)
    );
    assert!(
        matches!(
            refused,
            Err(ClientError::Daemon(Failure::SessionClosed { session: closed })) if closed == session
        ),
        "{refused:?}"
    );
    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_sessions_name_model_and_level_stick_and_another_harness_is_refused() {
    let mut world = World::new(fake(50.0), None).await;
    let session = world.open("hello", "go").await.id;
    world.follow(session).await.until_idle().await;

    let renamed = world
        .client
        .rename_session(session, "  Parser  ")
        .await
        .unwrap();
    let moved = world
        .client
        .set_session_model(session, Some("fake/mix-a".to_owned()))
        .await
        .unwrap();
    let level = world
        .client
        .set_session_thinking(session, Some(ThinkingLevel::High))
        .await
        .unwrap();
    let other = world
        .client
        .set_session_model(session, Some("claude-code/opus".to_owned()))
        .await;
    let empty = world.client.rename_session(session, " ").await;

    assert_eq!(renamed.name.as_deref(), Some("Parser"));
    assert_eq!(moved.model.as_deref(), Some("fake/mix-a"));
    assert_eq!(level.thinking, Some(ThinkingLevel::High));
    assert!(
        matches!(
            other,
            Err(ClientError::Daemon(Failure::ModelOnOtherHarness {
                harness: HarnessId::ClaudeCode,
                ..
            }))
        ),
        "{other:?}"
    );
    assert!(
        matches!(
            empty,
            Err(ClientError::Daemon(Failure::InvalidRequest { .. }))
        ),
        "{empty:?}"
    );
    world.restart(None).await;
    let summaries = world.client.subscribe_workspaces().await.unwrap();
    let summary = session_in(summaries.sessions(), session).unwrap();
    assert_eq!(
        (
            summary.name.as_deref(),
            summary.model.as_deref(),
            summary.thinking
        ),
        (
            Some("Parser"),
            Some("fake/mix-a"),
            Some(ThinkingLevel::High)
        )
    );
    drop(summaries);
    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_read_marker_clears_the_unread_count_and_outlives_a_restart() {
    let mut world = World::new(fake(50.0), None).await;
    let session = world.open("hello", "go").await.id;
    let mut follow = world.follow(session).await;
    follow.until_idle().await;
    assert!(follow.view.summary.unread > 0);

    world.client.mark_read(session).await.unwrap();
    follow.until(|view| view.summary.unread == 0).await;
    world.restart(None).await;
    let summaries = world.client.subscribe_workspaces().await.unwrap();
    let after = session_in(summaries.sessions(), session).map(|summary| summary.unread);
    assert_eq!(after, Some(0));
    let mut follow = world.follow(session).await;
    world.client.send_message(session, "again").await.unwrap();
    follow.until(|view| view.summary.unread == 1).await;
    drop(summaries);
    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_session_takes_the_id_its_opener_names_once() {
    let world = World::new(fake(50.0), None).await;
    let named = ensemblr_core::SessionId::from_uuid(uuid::Uuid::from_u128(0x0195_1234));
    let new = ensemblr_client::NewSession {
        prompt_id: None,
        id: Some(named),
        workspace: world.workspace,
        model: Some("fake/hello".to_owned()),
        thinking: None,
        prompt: Some(ensemblr_core::message::Message::text("go")),
        modes: None,
        linked: Vec::new(),
        worktree: None,
    };

    let opened = world.client.open_session(new.clone()).await.unwrap();
    let again = world.client.open_session(new).await;

    assert_eq!(opened.id, named);
    assert!(
        matches!(
            &again,
            Err(ClientError::Daemon(Failure::InvalidRequest { field })) if field == "id"
        ),
        "{again:?}"
    );
    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_closed_session_keeps_its_close_time_across_a_restart_and_reopens_last() {
    let mut world = World::new(fake(50.0), None).await;
    let first = world.open("hello", "go").await.id;
    let second = world.open("hello", "go").await.id;
    world.follow(first).await.until_idle().await;
    world.follow(second).await.until_idle().await;
    world.client.close_session(first).await.unwrap();

    world.restart(None).await;
    let summaries = world.client.subscribe_workspaces().await.unwrap();
    let closed = session_in(summaries.sessions(), first).unwrap();
    assert_eq!(closed.state, SessionState::Closed);
    assert!(closed.closed_at.is_some(), "{closed:?}");
    drop(summaries);

    let reopened = world.client.reopen_session(first).await.unwrap();
    let summaries = world.client.subscribe_workspaces().await.unwrap();
    let open = session_in(summaries.sessions(), second).unwrap();
    assert_eq!(
        (reopened.state, reopened.closed_at),
        (SessionState::Idle, None)
    );
    assert!(reopened.rank > open.rank, "its tab comes back last");
    drop(summaries);
    // A closed Session refuses a message; a reopened one resumes on it.
    world.client.send_message(first, "again").await.unwrap();
    world.follow(first).await.until_idle().await;

    world.restart(None).await;
    let summaries = world.client.subscribe_workspaces().await.unwrap();
    let after = session_in(summaries.sessions(), first).unwrap();
    assert_eq!((after.state, after.closed_at), (SessionState::Idle, None));
    drop(summaries);
    world.shutdown().await;
}
