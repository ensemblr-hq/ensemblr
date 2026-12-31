//! Regression checks at the running Session boundary.

use super::*;
use tokio::io::AsyncWriteExt as _;

#[tokio::test]
async fn manual_compaction_settles_once_and_preserves_the_next_branch_point() {
    let mut session = fake().await;
    session
        .translator
        .set_previous_turn(Some("previous".into()));
    session
        .send_user_message("/compact\n<daemon>context</daemon>")
        .await
        .unwrap();
    session.stop().await.unwrap();
    let mut results = 0;
    let mut kept = 0;
    while let Some(event) = session.next_event().await {
        if matches!(event, Event::Result(_)) {
            results += 1;
        }
        if let Event::User(ref user) = event
            && user.is_replay()
            && user.was_kept()
        {
            assert_eq!(user.branch_point(), Some("previous"));
            kept += 1;
        }
    }
    assert_eq!(results, 1);
    assert_eq!(kept, 1);
    assert!(session.turn.is_none());
}

#[tokio::test]
async fn compact_outcomes_and_refusals_do_not_leave_pending_work() {
    for outcome in ["compacted", "failed", "cancelled", "noop", "refuse", "die"] {
        let mut session = fake().await;
        session
            .call(
                "compact-outcome",
                json!({"outcome":outcome}),
                REQUEST_TIMEOUT,
            )
            .await
            .unwrap();
        let sent = session.send_user_message("/compact").await;
        if matches!(outcome, "refuse" | "die") {
            assert!(sent.is_err());
        } else {
            assert!(sent.is_ok());
        }
        session.stop().await.unwrap();
        let mut results = 0;
        while let Some(event) = session.next_event().await {
            if let Event::Result(result) = event {
                assert_eq!(result.is_error, outcome == "failed", "{outcome}");
                results += 1;
            }
        }
        assert_eq!(
            results,
            u32::from(!matches!(outcome, "refuse" | "die")),
            "{outcome}"
        );
        assert!(session.compact.is_none());
    }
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
async fn accepted_compaction_settles_on_process_death_once() {
    let mut session = fake().await;
    session
        .call(
            "compact-outcome",
            json!({"outcome":"hold"}),
            REQUEST_TIMEOUT,
        )
        .await
        .unwrap();
    session.send_user_message("/compact").await.unwrap();
    session.send_user_message("after").await.unwrap();
    session.stop().await.unwrap();
    let mut results = 0;
    while let Some(event) = session.next_event().await {
        if matches!(event, Event::Result(_)) {
            results += 1;
        }
    }
    assert_eq!(results, 1);
    assert!(session.compact.is_none());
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
async fn manual_items_confirm_an_unanswered_compact_without_retiring_it() {
    for outcome in ["started-only", "completed-no-reply"] {
        let mut session = fake().await;
        session
            .call(
                "compact-outcome",
                json!({"outcome":outcome}),
                REQUEST_TIMEOUT,
            )
            .await
            .unwrap();
        session.begin_queued_compact("/compact");
        session
            .call("barrier", json!({}), REQUEST_TIMEOUT)
            .await
            .unwrap();
        session.ready.clear();
        tokio::time::pause();
        assert!(
            tokio::time::timeout(Duration::from_millis(10), session.next_event())
                .await
                .is_err()
        );
        tokio::time::advance(Duration::from_secs(121)).await;
        let event = tokio::time::timeout(Duration::from_secs(2), session.next_event()).await;
        if outcome == "completed-no-reply" {
            assert!(matches!(event,Ok(Some(Event::User(user))) if user.was_kept()));
            assert!(session.compact.is_none());
        } else {
            assert!(event.is_err());
            assert!(session.compact.as_ref().unwrap().accepted);
            assert!(session.start_deadline.is_none());
            session.receive(json!({"method":"item/completed","params":{"item":{"itemId":"compact-held","kind":"compaction","trigger":"manual","outcome":"compacted"}}})).unwrap();
            assert!(session.compact.is_none());
        }
        assert!(!session.retired());
        tokio::time::resume();
        session.stop().await.unwrap();
    }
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
async fn eof_preserves_a_completed_compact_whose_reply_never_arrived() {
    let mut session = fake().await;
    session
        .call(
            "compact-outcome",
            json!({"outcome":"completed-no-reply"}),
            REQUEST_TIMEOUT,
        )
        .await
        .unwrap();
    session.begin_queued_compact("/compact");
    session
        .call("barrier", json!({}), REQUEST_TIMEOUT)
        .await
        .unwrap();
    session.stop().await.unwrap();
    let mut results = 0;
    while let Some(event) = session.next_event().await {
        if let Event::Result(result) = event {
            assert!(!result.is_error);
            results += 1;
        }
    }
    assert_eq!(results, 1);
}
