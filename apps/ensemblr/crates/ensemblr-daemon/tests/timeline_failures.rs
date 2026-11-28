//! How a turn ends, through the daemon (phase 6 plan §5.1 #11): the fake's
//! rate limit and crash fail with their codes, a limit after the turn
//! called a tool reads as an answer, and an interrupt leaves the answer
//! being written cut off, then `Interrupted`. Billing, refusals, a dropped
//! connection and a missing sign-in come only from real Harnesses: the
//! normalizer's tests read them from each driver's recordings.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

#[allow(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod support;

use std::time::Duration;

use ensemblr_client::{SessionChange, SessionEvent, SessionState, SessionView};
use ensemblr_core::SessionId;
use ensemblr_core::timeline::{EntryKind, TimelineEntry, TurnFailure};
use support::timeline::{PATIENCE, World, ended, until, world};
use tokio::time::timeout;

/// One long answer, streamed a token at a time.
const LONG: &str = r#"{"step":"script","name":"long","version":1}
{"step":"text","tokens":2000}
"#;

/// A tool call, then the provider's limit.
const WORKED: &str = r#"{"step":"script","name":"worked","version":1}
{"step":"tool","name":"Read","input":{"file_path":"src/lib.rs"},"result":"pub fn parse() {}"}
{"step":"rate_limit"}
"#;

/// Plays `script` in `world` until its turn ends: the state it ended in
/// and its whole timeline.
async fn play(world: &World, script: &str) -> (SessionState, Vec<TimelineEntry>) {
    let client = &world.client;
    let mut summaries = client.subscribe_workspaces().await.unwrap();
    let session = client
        .start_session(world.workspace, format!("fake/{script}"), "go")
        .await
        .unwrap()
        .id;
    let (summary, _) = until(&mut summaries, session, |summary| ended(summary.state)).await;
    (summary.state, timeline(world, session).await)
}

async fn timeline(world: &World, session: SessionId) -> Vec<TimelineEntry> {
    world
        .client
        .read_timeline(session, None, 500)
        .await
        .unwrap()
        .entries
}

fn last(entries: &[TimelineEntry]) -> Option<&EntryKind> {
    entries.last().map(|entry| &entry.kind)
}

#[tokio::test(flavor = "multi_thread")]
async fn turn_failures_become_codes() {
    let world = world(50.0, &[("worked", WORKED)]).await;

    let (limited, limited_entries) = play(&world, "rate-limit").await;
    let (crashed, crashed_entries) = play(&world, "crash").await;
    let (answered, answered_entries) = play(&world, "worked").await;

    let Some(EntryKind::Failure {
        failure: failure @ TurnFailure::RateLimit { .. },
        ..
    }) = last(&limited_entries)
    else {
        panic!("{limited_entries:#?}");
    };
    assert_eq!(limited, SessionState::Failed { failure: *failure });
    let failure = TurnFailure::Crash { exit: Some(101) };
    assert_eq!(crashed, SessionState::Failed { failure });
    assert_eq!(
        last(&crashed_entries),
        Some(&EntryKind::Failure {
            failure,
            detail: None
        })
    );
    // The limit came after the turn read a file: it reads as the answer.
    assert_eq!(answered, SessionState::Idle);
    assert!(
        matches!(last(&answered_entries), Some(EntryKind::Text { text, incomplete: false })
            if text.starts_with("API Error")),
        "{answered_entries:#?}"
    );
    drop(world.client);
    world.daemon.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn an_interrupt_leaves_the_answer_cut_off_then_interrupted() {
    let world = world(5.0, &[("long", LONG)]).await;
    let client = &world.client;
    let mut summaries = client.subscribe_workspaces().await.unwrap();
    let session = client
        .start_session(world.workspace, "fake/long", "go")
        .await
        .unwrap()
        .id;
    let mut subscription = client.subscribe_session(session).await.unwrap();
    let live = |view: &SessionView| view.live.first().map(|live| live.text.clone());
    let mut written = live(subscription.view()).unwrap_or_default();
    while written.split_whitespace().count() < 5 {
        let event = timeout(PATIENCE, subscription.next())
            .await
            .unwrap()
            .unwrap();
        match event {
            SessionEvent::Changes(changes) => {
                for change in changes {
                    if let SessionChange::Append { text, .. } = change {
                        written.push_str(&text);
                    }
                }
            }
            SessionEvent::Resync(view) => written = live(&view).unwrap_or_default(),
            other => panic!("{other:?}"),
        }
    }

    client.interrupt_session(session).await.unwrap();
    let (summary, _) = until(&mut summaries, session, |summary| ended(summary.state)).await;
    // The answer stops: nothing more is streamed after the interrupt.
    tokio::time::sleep(Duration::from_millis(100)).await;
    let entries = timeline(&world, session).await;

    assert_eq!(summary.state, SessionState::Idle);
    let [.., cut, interrupted] = &entries[..] else {
        panic!("{entries:#?}");
    };
    assert!(
        matches!(&cut.kind, EntryKind::Text { text, incomplete: true } if text.starts_with(&written)),
        "{cut:?} after {written:?}"
    );
    let failure = TurnFailure::Interrupted;
    assert_eq!(
        interrupted.kind,
        EntryKind::Failure {
            failure,
            detail: None,
        }
    );
    drop((subscription, summaries, world.client));
    world.daemon.shutdown().await;
}
