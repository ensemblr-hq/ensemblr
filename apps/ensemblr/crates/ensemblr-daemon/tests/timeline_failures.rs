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

use std::collections::BTreeMap;
use std::path::Path;
use std::time::Duration;

use ensemblr_client::{Client, SessionChange, SessionEvent, SessionState, SessionView};
use ensemblr_core::SessionId;
use ensemblr_core::failure::{ContinueBy, DetailSource};
use ensemblr_core::followup::SendHow;
use ensemblr_core::message::Message;
use ensemblr_core::modes::ModeChange;
use ensemblr_core::permission::RefuseReason;
use ensemblr_core::timeline::{EntryKind, TimelineEntry, TurnFailure};
use ensemblr_fake_harness::{FakeConfig, Script};
use support::sessions::World as SessionWorld;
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

/// A rejected window with a known reset, then an answer to the next prompt.
const RESET: &str = include_str!("../../../bench/scripts/errors/continue-at-reset.jsonl");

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
    assert!(matches!(
        last(&crashed_entries),
        Some(EntryKind::Failure { failure: actual, detail: Some(detail) })
            if *actual == failure
                && detail.source == DetailSource::Stderr
                && detail.text == "thread 'main' panicked: fake crash"
    ));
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
    stop_a_stream(false).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn restart_during_a_turn_seals_its_partial_answer_and_parks_the_queue() {
    stop_a_stream(true).await;
}

/// Checks the persisted cut from stopping a stream, and, on Restart,
/// the held queue and the next prompt's ability to resume the Session.
async fn stop_a_stream(restart: bool) {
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

    if restart {
        client
            .send(session, Message::text("queued"), SendHow::Queue)
            .await
            .unwrap();
        let restarted = client.restart_harness(session).await.unwrap();
        assert_eq!(restarted.state, SessionState::Idle);
        let snapshot = client.subscribe_session(session).await.unwrap();
        let [held] = snapshot.view().detail.queue.as_slice() else {
            panic!("the queue did not survive Restart");
        };
        assert!(held.parked);
    } else {
        client.interrupt_session(session).await.unwrap();
    }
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
    if restart {
        let next = client.send_message(session, "after Restart").await.unwrap();
        assert_eq!(next, ensemblr_core::followup::Disposition::Start);
    }
    drop((subscription, summaries, world.client));
    world.daemon.shutdown().await;
}

#[tokio::test]
async fn afk_and_the_switch_yield_to_a_message_that_reaches_the_session_first() {
    let world = world(1.0, &[("reset", RESET)]).await;
    let client = &world.client;
    let session = failed_at_reset(&world).await;

    client
        .set_session_modes(session, ModeChange::Afk(true))
        .await
        .unwrap();
    assert_eq!(reset_owner(client, session).await, Some(ContinueBy::Afk));
    client
        .set_session_modes(session, ModeChange::Afk(false))
        .await
        .unwrap();
    assert_eq!(reset_owner(client, session).await, None);

    client
        .set_session_modes(session, ModeChange::Afk(true))
        .await
        .unwrap();
    client.continue_at_reset(session, true).await.unwrap();
    client
        .set_session_modes(session, ModeChange::Afk(false))
        .await
        .unwrap();
    assert_eq!(reset_owner(client, session).await, Some(ContinueBy::User));
    client.continue_at_reset(session, false).await.unwrap();
    assert_eq!(reset_owner(client, session).await, None);

    client.continue_at_reset(session, true).await.unwrap();
    client
        .send_message(session, "Manual Continue")
        .await
        .unwrap();
    assert_eq!(reset_owner(client, session).await, None);
    assert_eq!(
        manual_prompts(&world, session).await,
        ["go", "Manual Continue"]
    );
    drop(world.client);
    world.daemon.shutdown().await;
}

#[tokio::test]
async fn daemon_restart_drops_the_timer_but_the_user_can_arm_the_failure_again() {
    let world = world(1.0, &[("reset", RESET)]).await;
    let session = failed_at_reset(&world).await;
    world
        .client
        .set_session_modes(session, ModeChange::Afk(true))
        .await
        .unwrap();
    assert_eq!(
        reset_owner(&world.client, session).await,
        Some(ContinueBy::Afk)
    );

    let World {
        fixture,
        daemon,
        client,
        ..
    } = world;
    drop(client);
    daemon.shutdown().await;
    let daemon = ensemblr_daemon::Daemon::start(fixture.config())
        .await
        .unwrap();
    let client = Client::connect(daemon.socket(), "reset after restart")
        .await
        .unwrap();

    assert_eq!(reset_owner(&client, session).await, None);
    client.continue_at_reset(session, true).await.unwrap();
    assert_eq!(reset_owner(&client, session).await, Some(ContinueBy::User));
    client.restart_harness(session).await.unwrap();
    assert_eq!(reset_owner(&client, session).await, None);
    drop(client);
    daemon.shutdown().await;
}

/// Returns the id of a fresh Session after its first turn has a reported reset.
async fn failed_at_reset(world: &World) -> SessionId {
    let mut summaries = world.client.subscribe_workspaces().await.unwrap();
    let session = world
        .client
        .start_session(world.workspace, "fake/reset", "go")
        .await
        .unwrap()
        .id;
    until(&mut summaries, session, |summary| {
        matches!(
            summary.state,
            SessionState::Failed {
                failure: TurnFailure::RateLimit { resets_at: Some(_) }
            }
        )
    })
    .await;
    session
}

/// Returns who, if anyone, has armed the current reset on `session` for `client`.
async fn reset_owner(client: &Client, session: SessionId) -> Option<ContinueBy> {
    client
        .subscribe_session(session)
        .await
        .unwrap()
        .view()
        .summary
        .continue_at
        .map(|armed| armed.by)
}

/// Lists typed prompts from `session` in `world`, asserting no automatic send occurred.
async fn manual_prompts(world: &World, session: SessionId) -> Vec<String> {
    timeline(world, session)
        .await
        .into_iter()
        .filter_map(|entry| {
            if let EntryKind::UserPrompt {
                text, continued_by, ..
            } = entry.kind
            {
                assert_eq!(continued_by, None);
                Some(text)
            } else {
                None
            }
        })
        .collect()
}

/// One failed turn with a reset close enough for the socket tests.
const RESET_FAILURE: &str = r#"{"step":"rate_window","status":"rejected","window":"five_hour","resets_in_s":2}
{"step":"failure","kind":"rate_limit"}
{"step":"end"}"#;

#[tokio::test]
async fn a_second_rate_limit_rearms_while_afk_but_not_after_a_user_armed_continue() {
    let second_failure = RESET_FAILURE.replace(r#""resets_in_s":2"#, r#""resets_in_s":180"#);
    let after = format!("{second_failure}\n{{\"step\":\"text\",\"literal\":\"Done.\"}}");
    let world = scripted_reset(&after).await;
    for by in [ContinueBy::Afk, ContinueBy::User] {
        let session = arm_after_failure(&world, by, ModeChange::Afk(by == ContinueBy::Afk)).await;
        let mut follow = world.follow(session).await;
        follow
            .until(|view| {
                let failures = view
                    .entries
                    .iter()
                    .filter(|entry| {
                        matches!(
                            entry.kind,
                            EntryKind::Failure {
                                failure: TurnFailure::RateLimit { .. },
                                ..
                            }
                        )
                    })
                    .count();
                failures == 2 && (by == ContinueBy::User || view.summary.continue_at.is_some())
            })
            .await;
        assert_eq!(
            follow.view.summary.continue_at.map(|armed| armed.by),
            (by == ContinueBy::Afk).then_some(ContinueBy::Afk)
        );
        world.client.close_session(session).await.unwrap();
        assert_eq!(reset_owner(&world.client, session).await, None);
    }
    world.shutdown().await;
}

#[tokio::test]
async fn an_automatic_continue_obeys_plan_modes_tool_gate() {
    let world = scripted_reset(r#"{"step":"tool","name":"Write","input":{"file_path":"notes.md","content":"text"},"result":"wrote"}"#).await;
    let session = arm_after_failure(&world, ContinueBy::User, ModeChange::Plan(true)).await;
    world
        .follow(session)
        .await
        .until(|view| {
            view.entries.iter().any(|entry| matches!(
        &entry.kind,
        EntryKind::ToolRefused { tool, reason: RefuseReason::PlanMode, .. } if tool == "Write",
    ))
        })
        .await;
    world.shutdown().await;
}

/// Starts a daemon that plays one reset failure, followed by `after` on Continue.
async fn scripted_reset(after: &str) -> SessionWorld {
    let script = Script::parse(
        Path::new("reset.jsonl"),
        &format!("{RESET_FAILURE}\n{after}"),
    )
    .unwrap();
    SessionWorld::tweaked(
        FakeConfig::new(BTreeMap::from([("reset".to_owned(), script)])),
        None,
        |config| {
            config.continue_margin = Duration::from_millis(25);
        },
    )
    .await
}

/// Opens a Session in `world`, applies `mode` and arms Continue for `by` after the first failure.
async fn arm_after_failure(world: &SessionWorld, by: ContinueBy, mode: ModeChange) -> SessionId {
    let mut summaries = world.client.subscribe_workspaces().await.unwrap();
    let session = world
        .client
        .start_session(world.workspace, "fake/reset", "go")
        .await
        .unwrap()
        .id;
    until(&mut summaries, session, |summary| {
        matches!(
            summary.state,
            SessionState::Failed {
                failure: TurnFailure::RateLimit { resets_at: Some(_) }
            }
        )
    })
    .await;
    world.client.set_session_modes(session, mode).await.unwrap();
    if by == ContinueBy::User {
        world.client.continue_at_reset(session, true).await.unwrap();
    }
    session
}
