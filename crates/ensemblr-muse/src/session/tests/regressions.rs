//! Regression checks at the running Session boundary.

use super::*;
use tokio::io::AsyncWriteExt as _;

/// Sets the `outcome` of `session`'s next compactions on the fake peer.
async fn compact_outcome(session: &mut MuseSession, outcome: &str) {
    session
        .call(
            "compact-outcome",
            json!({"outcome":outcome}),
            REQUEST_TIMEOUT,
        )
        .await
        .unwrap();
}

/// Completes the compaction the fake peer of `session` holds.
async fn finish_held_compaction(session: &mut MuseSession) {
    session
        .call(
            "compact-done",
            json!({"sessionId":session.id.to_string()}),
            REQUEST_TIMEOUT,
        )
        .await
        .unwrap();
}

/// Returns the events of `session` up to its next Result, that one included.
async fn until_result(session: &mut MuseSession) -> Vec<Event> {
    let mut events = Vec::new();
    while !matches!(events.last(), Some(Event::Result(_))) {
        let event = tokio::time::timeout(PATIENCE, session.next_event())
            .await
            .unwrap_or_else(|_| panic!("no Result after {events:?}"))
            .expect("the session goes on");
        events.push(event);
    }
    events
}

/// Returns the events of `session` up to its end, which must come.
async fn until_end(session: &mut MuseSession) -> Vec<Event> {
    let mut events = Vec::new();
    while let Some(event) = tokio::time::timeout(PATIENCE, session.next_event())
        .await
        .unwrap_or_else(|_| panic!("no end after {events:?}"))
    {
        events.push(event);
    }
    events
}

/// Reads `session` until its peer has started the held compaction.
async fn until_compacting(session: &mut MuseSession) {
    let started =
        async { while !matches!(session.next_event().await.unwrap(), Event::Compaction(_)) {} };
    tokio::time::timeout(PATIENCE, started).await.unwrap();
}

/// Polls `session` once more and asserts that it has nothing to say.
async fn assert_silent(session: &mut MuseSession) {
    let event = tokio::time::timeout(Duration::from_millis(50), session.next_event()).await;
    assert!(event.is_err(), "{event:?}");
}

/// Returns whether `event` replays `text`, and as kept when `kept`.
fn replays(event: &Event, text: &str, kept: bool) -> bool {
    matches!(event, Event::User(user) if user.is_replay() && user.was_kept() == kept
        && user.message.content.iter().any(|block| matches!(block, ensemblr_harness::ContentBlock::Text { text: said, .. } if said == text)))
}

#[tokio::test]
async fn manual_compaction_settles_once_and_preserves_the_next_branch_point() {
    let mut session = fake().await;
    session
        .translator
        .set_previous_turn(Some("previous".into()));
    let text = "/compact\n<daemon>context</daemon>";
    session.send_user_message(text).await.unwrap();
    let events = until_result(&mut session).await;
    let replay = events.iter().find(|event| replays(event, text, true));
    assert!(
        matches!(replay, Some(Event::User(user)) if user.branch_point() == Some("previous")),
        "{events:?}"
    );
    assert!(session.turn.is_none());
    assert_silent(&mut session).await;
    session.stop().await.unwrap();
}

#[tokio::test]
async fn every_compact_outcome_ends_in_one_result_and_lets_the_next_message_out() {
    for outcome in ["compacted", "failed", "cancelled", "noop", "refuse"] {
        for queued in [false, true] {
            let mut session = fake().await;
            compact_outcome(&mut session, outcome).await;
            if queued {
                session.send_user_message("first").await.unwrap();
            }
            session.send_user_message("/compact").await.unwrap();
            if queued {
                session
                    .call("finish", json!({}), REQUEST_TIMEOUT)
                    .await
                    .unwrap();
                until_result(&mut session).await;
            }
            let events = until_result(&mut session).await;
            let failed = matches!(outcome, "failed" | "refuse");
            assert!(
                matches!(events.last(), Some(Event::Result(result)) if result.is_error == failed),
                "{outcome}: {events:?}"
            );
            assert!(
                events
                    .iter()
                    .any(|event| replays(event, "/compact", outcome != "refuse")),
                "{outcome}: {events:?}"
            );
            assert_eq!(
                events.contains(&Event::Compaction(
                    ensemblr_harness::CompactionPhase::Cancelled
                )),
                matches!(outcome, "cancelled" | "noop"),
                "{outcome}: {events:?}"
            );
            assert_silent(&mut session).await;
            session.send_user_message("next").await.unwrap();
            let next = until_result(&mut session).await;
            assert!(
                matches!(next.last(), Some(Event::Result(result)) if !result.is_error),
                "{outcome}: {next:?}"
            );
            session.stop().await.unwrap();
        }
    }
}

#[tokio::test]
async fn a_failed_compaction_says_why() {
    let mut session = fake().await;
    compact_outcome(&mut session, "failed").await;
    session.send_user_message("/compact").await.unwrap();
    let events = until_result(&mut session).await;
    assert!(
        events.contains(&Event::Compaction(
            ensemblr_harness::CompactionPhase::Failed {
                text: Some("summarizer_failed".into())
            }
        )),
        "{events:?}"
    );
    assert!(
        format!("{:?}", events.last()).contains("summarizer_failed"),
        "{events:?}"
    );
    session.stop().await.unwrap();
}

#[tokio::test]
async fn stop_ends_a_compaction_for_the_user_and_the_next_message_waits_for_muse() {
    let mut session = fake().await;
    compact_outcome(&mut session, "hold").await;
    session.send_user_message("/compact").await.unwrap();
    until_compacting(&mut session).await;
    session.send_user_message("before").await.unwrap();
    session.interrupt().await.unwrap();
    let events = until_result(&mut session).await;
    assert!(replays(&events[0], "before", false), "{events:?}");
    assert!(replays(&events[1], "/compact", true), "{events:?}");
    assert_eq!(events.len(), 3, "{events:?}");
    session.interrupt().await.unwrap();
    session.send_user_message("after").await.unwrap();
    assert_silent(&mut session).await;
    assert!(!session.retired() && !session.has_exited());
    finish_held_compaction(&mut session).await;
    let events = until_result(&mut session).await;
    assert!(
        matches!(events.last(), Some(Event::Result(result)) if !result.is_error),
        "{events:?}"
    );
    assert!(
        events
            .iter()
            .any(|event| matches!(event, Event::Assistant(_))),
        "{events:?}"
    );
    assert_silent(&mut session).await;
    session.stop().await.unwrap();
}

#[tokio::test]
async fn stop_gives_back_a_message_that_waits_for_a_stopped_compaction() {
    let mut session = fake().await;
    compact_outcome(&mut session, "hold").await;
    session.send_user_message("/compact").await.unwrap();
    session.interrupt().await.unwrap();
    until_result(&mut session).await;
    session.send_user_message("after").await.unwrap();
    session.interrupt().await.unwrap();
    let events = until_result(&mut session).await;
    assert!(
        events.iter().any(|event| replays(event, "after", false)),
        "{events:?}"
    );
    finish_held_compaction(&mut session).await;
    while let Ok(event) =
        tokio::time::timeout(Duration::from_millis(50), session.next_event()).await
    {
        assert!(!matches!(
            event,
            None | Some(Event::Result(_) | Event::Init(_))
        ));
    }
    session.stop().await.unwrap();
}

#[tokio::test]
async fn a_compaction_whose_reply_is_lost_still_settles_on_its_item() {
    let mut session = fake().await;
    compact_outcome(&mut session, "hold").await;
    session.send_user_message("/compact").await.unwrap();
    until_compacting(&mut session).await;
    session.compact.as_mut().unwrap().reply =
        Some(Box::pin(std::future::ready(Err(SessionError::Exited))));
    assert_silent(&mut session).await;
    finish_held_compaction(&mut session).await;
    let events = until_result(&mut session).await;
    assert!(matches!(events.last(), Some(Event::Result(result)) if !result.is_error));
    session.stop().await.unwrap();
}

#[tokio::test]
async fn compact_is_refused_as_steer_and_stays_separate_in_the_busy_queue() {
    let mut session = fake().await;
    session.send_user_message("first").await.unwrap();
    assert!(matches!(
        session.steer("/compact\ncontext").await,
        Err(SessionError::Refused(_))
    ));
    session
        .send_user_message("/compact\ncontext")
        .await
        .unwrap();
    session.send_user_message("after").await.unwrap();
    session
        .call("finish", json!({}), REQUEST_TIMEOUT)
        .await
        .unwrap();
    let mut results = 0;
    while results < 3 {
        let event = tokio::time::timeout(Duration::from_secs(5), session.next_event())
            .await
            .unwrap()
            .unwrap();
        if matches!(event, Event::Result(_)) {
            results += 1;
        }
    }
    assert!(session.compact.is_none());
    assert!(session.queued.is_empty());
    session.stop().await.unwrap();
}

#[tokio::test]
async fn process_death_settles_a_compaction_once_with_the_result_last() {
    for outcome in ["hold", "die"] {
        let mut session = fake().await;
        compact_outcome(&mut session, outcome).await;
        session.send_user_message("/compact").await.unwrap();
        session.send_user_message("after").await.unwrap();
        if outcome == "hold" {
            until_compacting(&mut session).await;
        }
        session.stop().await.unwrap();
        let events = until_end(&mut session).await;
        assert!(replays(&events[0], "after", false), "{outcome}: {events:?}");
        assert!(
            replays(&events[1], "/compact", outcome == "hold"),
            "{outcome}: {events:?}"
        );
        assert!(
            matches!(&events[2..], [Event::Result(result)] if result.is_error),
            "{outcome}: {events:?}"
        );
        assert!(session.compact.is_none());
    }
}

#[tokio::test]
async fn queued_compact_acceptance_survives_cancelled_event_polls() {
    let mut session = fake().await;
    session.send_user_message("first").await.unwrap();
    session
        .call(
            "compact-outcome",
            json!({"outcome":"late"}),
            REQUEST_TIMEOUT,
        )
        .await
        .unwrap();
    session.send_user_message("/compact").await.unwrap();
    session
        .call("finish", json!({}), REQUEST_TIMEOUT)
        .await
        .unwrap();
    while !matches!(session.next_event().await, Some(Event::Result(_))) {}
    assert!(
        tokio::time::timeout(Duration::from_millis(10), session.next_event())
            .await
            .is_err()
    );
    let mut results = 0;
    while results < 1 {
        if matches!(
            tokio::time::timeout(Duration::from_secs(5), session.next_event())
                .await
                .unwrap(),
            Some(Event::Result(_))
        ) {
            results += 1;
        }
    }
    assert!(session.compact.is_none());
    session.stop().await.unwrap();
}

#[tokio::test]
async fn automatic_compaction_does_not_settle_the_model_turn() {
    let mut session = fake().await;
    session.send_user_message("first").await.unwrap();
    let turn = session.turn.clone();
    session.receive(json!({"method":"item/completed","params":{"item":{"itemId":"auto","kind":"compaction","trigger":"automatic","outcome":"compacted"}}})).unwrap();
    assert_eq!(session.turn, turn);
    assert!(
        !session
            .ready
            .iter()
            .any(|event| matches!(event, Event::Result(_)))
    );
    session.stop().await.unwrap();
}

#[tokio::test]
async fn the_prompt_after_manual_compaction_keeps_the_previous_model_branch_point() {
    let mut session = fake().await;
    session
        .translator
        .set_previous_turn(Some("previous".into()));
    session.send_user_message("/compact").await.unwrap();
    while !matches!(session.next_event().await, Some(Event::Result(_))) {}
    session.send_user_message("after").await.unwrap();
    let mut kept = false;
    loop {
        let event = session.next_event().await.unwrap();
        if let Event::User(user) = &event
            && user.is_replay()
        {
            assert_eq!(user.branch_point(), Some("previous"));
            assert!(user.was_kept());
            kept = true;
        }
        if matches!(event, Event::Result(_)) {
            break;
        }
    }
    assert!(kept);
    session.stop().await.unwrap();
}

#[tokio::test]
async fn a_refused_queued_compact_replays_as_untaken() {
    let mut session = fake().await;
    session.send_user_message("first").await.unwrap();
    session
        .call(
            "compact-outcome",
            json!({"outcome":"refuse"}),
            REQUEST_TIMEOUT,
        )
        .await
        .unwrap();
    session.send_user_message("/compact").await.unwrap();
    session
        .call("finish", json!({}), REQUEST_TIMEOUT)
        .await
        .unwrap();
    let mut results = 0;
    let mut untaken = false;
    while results < 2 {
        match session.next_event().await.unwrap() {
            Event::User(user) if user.is_replay() && user.message.content.iter().any(|block| matches!(block, ensemblr_harness::ContentBlock::Text{text,..} if text=="/compact")) => { assert!(!user.was_kept()); untaken = true; }
            Event::Result(_) => results += 1,
            _ => {}
        }
    }
    assert!(untaken);
    session.stop().await.unwrap();
}
#[tokio::test]
async fn missing_open_identity_is_refused_instead_of_reusing_the_callers_id() {
    for method in ["session/start", "session/resume", "session/fork"] {
        for identity in [Value::Null, json!("invalid")] {
            let mut session = fake().await;
            let result = session
                .open_session(
                    &SpawnSettings::new("/work/notes"),
                    method,
                    json!({"sessionId":session.id.to_string(),"fakeIdentity":identity}),
                )
                .await;
            assert!(
                matches!(result, Err(StartError::Handshake(SessionError::Refused(_)))),
                "{method}"
            );
            session.stop().await.unwrap();
        }
    }
}

#[tokio::test]
async fn interrupt_refusal_restores_the_same_active_turn_only() {
    let mut session = fake().await;
    let directory = tempfile::tempdir().unwrap();
    let relay = ensemblr_harness::HookRelay::open(Some(directory.path()), "muse-test").unwrap();
    session.gate = Gate::new(relay, &SpawnSettings::new("/work/notes"), None);
    session.gate.set_session_id(&session.id.to_string());
    session.send_user_message("first").await.unwrap();
    let turn = session.turn.clone().unwrap();
    assert!(matches!(
        session.interrupt().await,
        Err(SessionError::Refused(_))
    ));
    assert_eq!(session.turn.as_deref(), Some(turn.as_str()));
    let mut caller = Command::new("/bin/sh")
        .arg("-c")
        .arg(session.gate.command())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .unwrap();
    caller.stdin.take().unwrap().write_all(json!({"session_id":session.id.to_string(),"turn_id":turn,"tool_use_id":"after-refusal","hook_event_name":"PreToolUse","tool_name":"bash","tool_input":{"command":"true"}}).to_string().as_bytes()).await.unwrap();
    assert!(matches!(
        tokio::time::timeout(Duration::from_secs(5), session.gate.next_event()).await,
        Ok(Event::PermissionRequest(_))
    ));
    session
        .receive(json!({"method":"turn/completed","params":{"turnId":turn,"terminal":"cancelled"}}))
        .unwrap();
    assert!(session.ready.iter().any(|event| matches!(event,Event::Failure(failure) if matches!(failure.kind,ensemblr_harness::FailureKind::Cancelled{..}))));
    session.stop().await.unwrap();
}

#[tokio::test]
async fn an_unconfirmed_silent_start_retires_the_peer_and_settles_once() {
    let mut session = fake().await;
    tokio::time::pause();
    let mut sending = Box::pin(session.send_user_message("silent-start"));
    tokio::select! { biased; result = &mut sending => panic!("unexpected early result: {result:?}"), () = tokio::task::yield_now() => {} }
    tokio::time::advance(Duration::from_secs(31)).await;
    assert!(matches!(sending.await, Err(SessionError::Timeout(_))));
    tokio::time::resume();
    session.send_user_message("after").await.unwrap();
    let mut results = 0;
    loop {
        let event = tokio::time::timeout(Duration::from_secs(5), session.next_event())
            .await
            .expect("silent start must retire");
        match event {
            Some(Event::Result(_)) => results += 1,
            None => break,
            _ => {}
        }
    }
    assert_eq!(results, 1);
    assert!(session.retired());
}

#[tokio::test]
async fn queued_silent_start_retires_without_retrying_the_following_message() {
    let mut session = fake().await;
    session.begin_queued_turn("silent-start");
    session
        .call("barrier", json!({}), REQUEST_TIMEOUT)
        .await
        .unwrap();
    session.send_user_message("after").await.unwrap();
    tokio::time::pause();
    assert!(
        tokio::time::timeout(Duration::from_millis(10), session.next_event())
            .await
            .is_err()
    );
    tokio::time::advance(Duration::from_secs(31)).await;
    tokio::time::resume();
    let mut results = 0;
    loop {
        match tokio::time::timeout(Duration::from_secs(5), session.next_event())
            .await
            .unwrap()
        {
            Some(Event::Result(_)) => results += 1,
            None => break,
            _ => {}
        }
    }
    assert_eq!(results, 1);
    assert!(session.retired());
}

#[tokio::test]
async fn a_started_item_confirms_an_unanswered_compact_without_retiring_it() {
    let mut session = fake().await;
    compact_outcome(&mut session, "started-only").await;
    session.send_user_message("/compact").await.unwrap();
    until_compacting(&mut session).await;
    tokio::time::pause();
    tokio::time::advance(Duration::from_secs(121)).await;
    assert!(
        tokio::time::timeout(Duration::from_secs(2), session.next_event())
            .await
            .is_err()
    );
    tokio::time::resume();
    assert!(!session.retired());
    finish_held_compaction(&mut session).await;
    until_result(&mut session).await;
    session.stop().await.unwrap();
}

#[tokio::test]
async fn a_late_start_cannot_revive_a_session_whose_retirement_was_cancelled() {
    let mut session = fake().await;
    session.begin_queued_turn("silent-start");
    session.start_deadline = Some(tokio::time::Instant::now() - Duration::from_secs(1));
    tokio::select! {
        biased;
        event = session.next_event() => panic!("the peer is still ending: {event:?}"),
        () = tokio::task::yield_now() => {}
    }
    session
        .receive(json!({"method":"turn/started","params":{"turnId":"late"}}))
        .unwrap();
    let events = until_end(&mut session).await;
    assert!(
        !events.iter().any(|event| matches!(event, Event::Init(_))),
        "{events:?}"
    );
    assert_eq!(
        events
            .iter()
            .filter(|event| matches!(event, Event::Result(_)))
            .count(),
        1
    );
    session.stop().await.unwrap();
}

#[tokio::test]
async fn interrupt_refusal_after_completion_does_not_restore_the_ended_turn() {
    let mut session = fake().await;
    session
        .send_user_message("complete-on-interrupt")
        .await
        .unwrap();
    assert!(matches!(
        session.interrupt().await,
        Err(SessionError::Refused(_))
    ));
    assert!(session.turn.is_none());
    assert!(session.translator.turn_id().is_none());
    session.stop().await.unwrap();
}

#[tokio::test]
async fn top_level_turn_identity_matches_the_translator() {
    let mut session = fake().await;
    session.receive(json!({"method":"turn/started","params":{"turnId":"actual","turn":{"turnId":"different"}}})).unwrap();
    assert_eq!(session.turn.as_deref(), Some("actual"));
    assert_eq!(session.translator.turn_id(), Some("actual"));
    session.stop().await.unwrap();
}

#[tokio::test]
async fn a_completed_item_settles_an_unanswered_compact_at_once() {
    let mut session = fake().await;
    compact_outcome(&mut session, "completed-no-reply").await;
    session.send_user_message("/compact").await.unwrap();
    let events = until_result(&mut session).await;
    assert!(matches!(events.last(), Some(Event::Result(result)) if !result.is_error));
    assert!(session.compact.is_none());
    session.stop().await.unwrap();
}
