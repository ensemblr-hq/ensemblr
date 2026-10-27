//! What a client hears of a streaming Session (phase 6 plan §5.1 #2 and
//! #4, ADR 0108): a followed Session's deltas at most once a frame and
//! adding up to what was sealed, and a hidden one only as its summary, no
//! more than four times a second while only its last line moves.

#[allow(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod support;

use std::time::{Duration, Instant};

use ensemblr_client::{SessionChange, SessionEvent, SessionView, WorkspacesEvent};
use ensemblr_core::timeline::EntryKind;
use support::timeline::{PATIENCE, ended, until, world};
use tokio::time::timeout;

/// The daemon's shortest time between two frames of one feed.
const FRAME: Duration = Duration::from_millis(8);

/// One long answer, streamed a token at a time.
const LONG: &str = r#"{"step":"script","name":"long","version":1}
{"step":"text","tokens":1500}
"#;

#[tokio::test(flavor = "multi_thread")]
async fn deltas_reach_a_subscriber_at_most_once_a_frame() {
    let world = world(50.0, &[("long", LONG)]).await;
    let client = &world.client;
    let session = client
        .start_session(world.workspace, "fake/long", "go")
        .await
        .unwrap()
        .id;
    let mut subscription = client.subscribe_session(session).await.unwrap();
    let live = |view: &SessionView| view.live.first().map(|live| live.text.clone());

    let mut appended = live(subscription.view()).unwrap_or_default();
    let (mut frames, mut sealed) = (0_u32, None);
    let mut first: Option<Instant> = None;
    while sealed.is_none() {
        let event = timeout(PATIENCE, subscription.next())
            .await
            .unwrap()
            .unwrap();
        first.get_or_insert_with(Instant::now);
        let changes = match event {
            SessionEvent::Changes(changes) => changes,
            // Behind on a busy machine: the view holds everything missed.
            SessionEvent::Resync(view) => {
                appended = live(&view).unwrap_or_default();
                Vec::new()
            }
            other => panic!("{other:?}"),
        };
        frames += 1;
        for change in changes {
            match change {
                SessionChange::Append { text, .. } => appended.push_str(&text),
                SessionChange::Entry { entry, .. } => {
                    if let EntryKind::Text { text, .. } = entry.kind {
                        sealed = Some(text);
                    }
                }
                _ => {}
            }
        }
    }
    let elapsed = first.unwrap().elapsed();

    let most = u32::try_from(elapsed.as_millis() / FRAME.as_millis()).unwrap() + 2;
    assert!(frames <= most, "{frames} frames in {elapsed:?}");
    let deltas = client.metrics().await.unwrap().deltas_in;
    assert!(
        u64::from(frames) < deltas,
        "{frames} frames for {deltas} deltas"
    );
    assert_eq!(Some(appended), sealed);
    drop((subscription, world.client));
    world.daemon.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_hidden_session_sends_only_its_summary() {
    let world = world(5.0, &[("long", LONG)]).await;
    let client = &world.client;
    let mut summaries = client.subscribe_workspaces().await.unwrap();
    let session = client
        .start_session(world.workspace, "fake/long", "go")
        .await
        .unwrap()
        .id;
    let started = Instant::now();

    // Long enough for several quiet flushes, well before the answer ends.
    let (_, mut streaming) = until(&mut summaries, session, |summary| {
        summary.last_line.split_whitespace().count() > 1
    })
    .await;
    while started.elapsed() < Duration::from_millis(1500) {
        if let Ok(event) = timeout(Duration::from_millis(50), summaries.next()).await {
            streaming.push(event.unwrap());
        }
    }
    let elapsed = started.elapsed();
    client.interrupt_session(session).await.unwrap();
    let (_, mut heard) = until(&mut summaries, session, |summary| ended(summary.state)).await;
    // Whatever was on its way when it ended.
    while let Ok(event) = timeout(Duration::from_millis(400), summaries.next()).await {
        heard.push(event.unwrap());
    }
    let frames = client.metrics().await.unwrap().frames_out;

    let ours = streaming
        .iter()
        .filter(|event| {
            matches!(event, WorkspacesEvent::SessionsChanged(changed)
                if changed.iter().any(|summary| summary.id == session))
        })
        .count();
    // A quiet flush every 250 ms, the first at once, and the states it
    // went through: starting, running.
    let most = usize::try_from(elapsed.as_millis() / 250).unwrap() + 3;
    assert!(ours <= most, "{ours} summaries in {elapsed:?}");
    // The client follows no Session: every frame the daemon wrote it was
    // its summaries subscription's.
    let updates = streaming.len() + heard.len();
    assert_eq!(frames, u64::try_from(updates).unwrap());
    drop((summaries, world.client));
    world.daemon.shutdown().await;
}
