//! Prompt delivery and admission during updates and plan review.

use std::collections::BTreeMap;
use std::path::Path;
use std::time::Duration;

use ensemblr_core::control::Lineage;
use ensemblr_core::message::{Message, PromptId};
use ensemblr_core::modes::SessionModes;
use ensemblr_fake_harness::{FakeCall, FakeConfig, FakeJournal, Script};
use tokio::sync::oneshot;
use tokio::time::{sleep, timeout};

use crate::control::ops::workspace::tests::fixture::Fixture;
use crate::sessions::actor::Command;
use crate::sessions::{Opened, followup, open};

/// Returns how many prompts `journal` saw sent to the Harness.
fn sends(journal: &FakeJournal) -> usize {
    journal
        .calls()
        .iter()
        .filter(|call| matches!(call, FakeCall::Send { .. }))
        .count()
}

/// A plan submitted after the request check still gates delivery at the
/// actor: the message waits in the queue behind the review, whatever its
/// follow-up, and goes once the plan is answered.
#[tokio::test]
async fn a_plan_submitted_between_the_request_check_and_the_actor_holds_prompts() {
    use std::pin::pin;
    use std::task::{Context, Waker};

    use ensemblr_core::followup::{Disposition, SendHow};
    use ensemblr_protocol::{AgentFailure, Failure, PlanAnswer, Response};

    for how in [Some(SendHow::Auto), Some(SendHow::Queue), None] {
        let (fixture, feed, journal) = session_with_script(
            r#"{"step":"text","literal":"Hello."}"#,
            SessionModes {
                plan: true,
                ..SessionModes::OFF
            },
        )
        .await;
        let shared = &fixture.shared;
        let session = feed.id();
        let prompt = PromptId::from_uuid(uuid::Uuid::now_v7());
        let message = Message::text("wait for the plan");
        if how.is_none() {
            followup::push(shared, session, &message, Some(prompt)).unwrap();
            followup::publish(shared, &feed);
        }
        let commands = shared.sessions.commands(session).unwrap();
        let before = commands.capacity();
        let mut send = pin!(async {
            match how {
                Some(how) => {
                    open::send(shared, session, message.clone(), (how, Some(prompt))).await
                }
                None => followup::send_now(shared, session, prompt).await,
            }
        });
        assert!(
            send.as_mut()
                .poll(&mut Context::from_waker(Waker::noop()))
                .is_pending()
        );
        assert_eq!(
            commands.capacity() + 1,
            before,
            "the request already passed its guard"
        );
        crate::plans::submit(shared, session, "test", None, "Review this plan").unwrap();

        let result = send.await;
        if how.is_some() {
            assert!(
                matches!(
                    result,
                    Ok(Response::Sent {
                        disposition: Disposition::Queue
                    })
                ),
                "{result:?}"
            );
        } else {
            assert!(
                matches!(result, Err(Failure::Agent(AgentFailure::PlanReviewPending { session: blocked })) if blocked == session),
                "{result:?}"
            );
        }
        assert_eq!(
            feed.detail().queue.first().and_then(|row| row.prompt_id),
            Some(prompt)
        );
        assert!(!followup::recorded(shared, session, prompt).unwrap());
        assert!(
            !journal
                .calls()
                .iter()
                .any(|call| matches!(call, FakeCall::Send { .. }))
        );

        followup::resume(shared, session).await.unwrap();
        wait_for_actor(&commands).await;
        assert_eq!(feed.detail().queue[0].prompt_id, Some(prompt));
        assert!(!followup::recorded(shared, session, prompt).unwrap());
        crate::plans::answer(shared, (session, None), PlanAnswer::Refine)
            .await
            .unwrap();
        wait_for_actor(&commands).await;
        assert_eq!(
            feed.detail().queue,
            [] as [ensemblr_protocol::QueuedMessage; 0]
        );
        assert!(followup::recorded(shared, session, prompt).unwrap());
        assert_eq!(sends(&journal), 1);
        shared.close();
    }
}

/// A plan that arrives after a turn is reserved still prevents delivery.
#[tokio::test]
async fn a_plan_submitted_during_turn_preparation_holds_the_prompt() {
    use ensemblr_core::followup::SendHow;
    use ensemblr_protocol::{AgentFailure, Failure};

    for queued in [false, true] {
        let (fixture, feed, journal) = session_with_script(
            r#"{"step":"text","literal":"Hello."}"#,
            SessionModes {
                plan: true,
                ..SessionModes::OFF
            },
        )
        .await;
        let shared = &fixture.shared;
        let session = feed.id();
        let id = PromptId::from_uuid(uuid::Uuid::now_v7());
        let message = Message::text("prepare me");
        if queued {
            followup::push(shared, session, &message, Some(id)).unwrap();
            followup::publish(shared, &feed);
        }
        let send = async {
            if queued {
                followup::send_now(shared, session, id).await
            } else {
                open::send(shared, session, message, (SendHow::Auto, Some(id))).await
            }
        };
        let submit = async {
            while shared.agent.modes.running_turns() == 0 {
                tokio::task::yield_now().await;
            }
            crate::plans::submit(shared, session, "late", None, "Review this plan").unwrap();
        };
        let (result, ()) = timeout(crate::PATIENCE, async { tokio::join!(send, submit) })
            .await
            .unwrap();
        assert!(
            matches!(
                result,
                Err(Failure::Agent(AgentFailure::PlanReviewPending { .. }))
            ),
            "{result:?}"
        );
        assert_eq!(shared.agent.modes.running_turns(), 0);
        assert!(!followup::recorded(shared, session, id).unwrap());
        assert_eq!(
            feed.detail().queue.first().and_then(|row| row.prompt_id),
            queued.then_some(id)
        );
        assert!(
            !journal
                .calls()
                .iter()
                .any(|call| matches!(call, FakeCall::Send { .. }))
        );
        shared.close();
    }
}

/// Waits for the actor to handle the messages already in `commands`.
async fn wait_for_actor(commands: &tokio::sync::mpsc::Sender<Command>) {
    let (done, answered) = oneshot::channel();
    commands.send(Command::MarkRead { done }).await.unwrap();
    answered.await.unwrap().unwrap();
}

/// After restart, the committed prompt is visible only in the timeline and cannot be edited.
#[tokio::test]
async fn recovering_a_prepared_prompt_removes_its_queue_row_before_edits() {
    use ensemblr_core::timeline::{TimelineEntry, TimelineSeq};

    let (fixture, feed, journal) = session().await;
    let session = feed.id();
    let id = PromptId::from_uuid(uuid::Uuid::now_v7());
    let next = PromptId::from_uuid(uuid::Uuid::now_v7());
    let text = Message::text("recorded before the crash");
    followup::push(&fixture.shared, session, &text, Some(id)).unwrap();
    followup::push(&fixture.shared, session, &Message::text("next"), Some(next)).unwrap();
    let entry = TimelineEntry {
        seq: TimelineSeq(1),
        turn: 1,
        at: 0,
        parent_call: None,
        kind: super::user_prompt(
            text,
            false,
            super::Started {
                linked: Vec::new(),
                checkpoint: None,
                prompt_id: Some(id),
                continued_by: None,
            },
        ),
    };
    let row = crate::store::TimelineRow::new(session, &entry).unwrap();
    fixture.shared.state.store().append_prompt(&row).unwrap();
    assert!(
        followup::edit(
            &fixture.shared,
            session,
            (&[Message::text("edit")], &[Some(id)]),
            &[id],
        )
        .is_err()
    );
    let config = fixture.shared.config.clone();
    fixture.shared.close();
    drop(feed);
    let shared = crate::shared::Shared::open(config).unwrap();
    let feed = shared.live.hub.session(session).unwrap();
    let queue = feed.detail().queue;
    assert_eq!(
        queue.iter().map(|row| row.prompt_id).collect::<Vec<_>>(),
        [Some(next)]
    );
    assert!(followup::recorded(&shared, session, id).unwrap());
    assert!(
        followup::queued_message(&shared, session, id, false)
            .unwrap()
            .is_none()
    );
    followup::edit(
        &shared,
        session,
        (&[Message::text("edit")], &[Some(id)]),
        &[id],
    )
    .unwrap();
    assert_eq!(feed.detail().queue, queue);
    followup::resume(&shared, session).await.unwrap();
    wait_for_actor(&shared.sessions.commands(session).unwrap()).await;
    assert!(followup::recorded(&shared, session, next).unwrap());
    let sent: Vec<_> = journal
        .calls()
        .into_iter()
        .filter_map(|call| match call {
            FakeCall::Send { text, .. } => Some(text),
            _ => None,
        })
        .collect();
    assert_eq!(sent.len(), 1);
    assert!(sent[0].ends_with("next"));
    shared.close();
}

/// A stale edit can change, reorder or remove B after normally sending A.
///
/// The edits wait for the sender to release its claim on the queue: A is
/// recorded while the actor still holds it, and an edit then is refused.
/// A's turn stays open, so its end can't send B under the edits.
#[tokio::test]
async fn a_stale_edit_applies_to_the_remaining_queue() {
    let (fixture, feed, _) =
        session_with_script(r#"{"step":"pause","ms":60000}"#, SessionModes::OFF).await;
    let shared = &fixture.shared;
    let session = feed.id();
    let [a, b, c] = std::array::from_fn(|_| PromptId::from_uuid(uuid::Uuid::now_v7()));
    let base = [a, b, c];
    let [first, second, third] = ["A", "B", "C"].map(Message::text);
    for (id, message) in base.into_iter().zip([&first, &second, &third]) {
        followup::push(shared, session, message, Some(id)).unwrap();
    }
    followup::publish(shared, &feed);
    followup::send_now(shared, session, a).await.unwrap();
    assert!(followup::recorded(shared, session, a).unwrap());
    timeout(crate::PATIENCE, async {
        while *feed.queue_claimed.lock().unwrap() {
            sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();

    let changed = Message::text("edited B");
    let queue = || {
        feed.detail()
            .queue
            .into_iter()
            .map(|row| (row.prompt_id.unwrap(), row.message.text))
            .collect::<Vec<_>>()
    };
    followup::edit(
        shared,
        session,
        (
            &[first.clone(), changed.clone(), third.clone()],
            &base.map(Some),
        ),
        &base,
    )
    .unwrap();
    assert_eq!(
        queue(),
        [(b, changed.text.clone()), (c, third.text.clone())]
    );

    followup::edit(
        shared,
        session,
        (
            &[first.clone(), third.clone(), changed.clone()],
            &[Some(a), Some(c), Some(b)],
        ),
        &base,
    )
    .unwrap();
    assert_eq!(queue(), [(c, third.text.clone()), (b, changed.text)]);

    followup::edit(
        shared,
        session,
        (&[first, third.clone()], &[Some(a), Some(c)]),
        &base,
    )
    .unwrap();
    assert_eq!(queue(), [(c, third.text)]);
    shared.close();
}

/// A Steer or Send Now already in the actor inbox must recheck the pending
/// plan: neither reaches the turn. A Steer waits in the queue behind the
/// review; a Send Now of a queued message stays queued.
#[tokio::test]
async fn a_plan_submitted_before_a_steer_reaches_the_actor_holds_it_back() {
    use ensemblr_core::followup::{Disposition, SendHow};
    use ensemblr_protocol::{AgentFailure, Failure, Response};
    use std::pin::pin;
    use std::task::{Context, Waker};

    for queued in [false, true] {
        let (fixture, feed, journal) = session_with_script(
            r#"{"step":"pause","ms":60000}"#,
            SessionModes {
                plan: true,
                ..SessionModes::OFF
            },
        )
        .await;
        let shared = &fixture.shared;
        let session = feed.id();
        open::send(
            shared,
            session,
            Message::text("plan first"),
            (SendHow::Auto, None),
        )
        .await
        .unwrap();
        let id = PromptId::from_uuid(uuid::Uuid::now_v7());
        let message = Message::text("steer later");
        if queued {
            followup::push(shared, session, &message, Some(id)).unwrap();
            followup::publish(shared, &feed);
        }
        let commands = shared.sessions.commands(session).unwrap();
        let before = commands.capacity();
        let mut send = pin!(async {
            if queued {
                followup::send_now(shared, session, id).await
            } else {
                open::send(shared, session, message, (SendHow::Steer, Some(id))).await
            }
        });
        assert!(
            send.as_mut()
                .poll(&mut Context::from_waker(Waker::noop()))
                .is_pending()
        );
        assert_eq!(commands.capacity() + 1, before);
        crate::plans::submit(shared, session, "test", None, "Review this plan").unwrap();
        let answered = send.await;
        if queued {
            assert!(
                matches!(
                    answered,
                    Err(Failure::Agent(AgentFailure::PlanReviewPending { .. }))
                ),
                "{answered:?}"
            );
        } else {
            assert!(
                matches!(
                    answered,
                    Ok(Response::Sent {
                        disposition: Disposition::Queue
                    })
                ),
                "{answered:?}"
            );
        }
        assert_eq!(
            feed.detail().queue.first().and_then(|row| row.prompt_id),
            Some(id)
        );
        assert!(!followup::recorded(shared, session, id).unwrap());
        assert!(
            !journal
                .calls()
                .iter()
                .any(|call| matches!(call, FakeCall::Steer { .. }))
        );
        shared.close();
    }
}

/// An insertion failure cannot erase the prepared Steer.
#[tokio::test(flavor = "multi_thread")]
async fn a_failed_steer_queue_insert_keeps_the_prepared_record() {
    let (fixture, feed, _) = session().await;
    let shared = &fixture.shared;
    let session = feed.id();
    let id = PromptId::from_uuid(uuid::Uuid::now_v7());
    let message = Message::text("steer");
    open::send(
        shared,
        session,
        message.clone(),
        (ensemblr_core::followup::SendHow::Queue, Some(id)),
    )
    .await
    .unwrap();
    let seq: i64 = shared
        .state
        .store()
        .read(|sql| {
            Ok(sql.query_row(
                "SELECT seq FROM timeline WHERE session = ?1 AND kind = 'user_prompt'",
                [session.to_string()],
                |row| row.get(0),
            )?)
        })
        .unwrap();
    shared
        .state
        .store()
        .local(|sql| {
            sql.execute_batch(
                "CREATE TRIGGER refuse_queue BEFORE INSERT ON queued_messages
            BEGIN SELECT RAISE(ABORT, 'fixture refuses queue'); END",
            )?;
            Ok(())
        })
        .unwrap();
    assert!(
        followup::queue_refused_steer(
            shared,
            session,
            u64::try_from(seq).unwrap(),
            &message,
            Some(id)
        )
        .is_err()
    );
    assert!(followup::recorded(shared, session, id).unwrap());
    assert!(
        followup::queued_message(shared, session, id, false)
            .unwrap()
            .is_none()
    );
    shared.close();
}

/// A recovered row with a committed record is never replayed and never stalls the queue.
#[tokio::test(flavor = "multi_thread")]
async fn draining_skips_a_prompt_recorded_before_a_restart() {
    use ensemblr_core::followup::SendHow;
    use ensemblr_protocol::SessionState;
    let (fixture, feed, journal) = session().await;
    let shared = &fixture.shared;
    let session = feed.id();
    let id = PromptId::from_uuid(uuid::Uuid::now_v7());
    let first = Message::text("recorded");
    open::send(shared, session, first.clone(), (SendHow::Queue, Some(id)))
        .await
        .unwrap();
    timeout(crate::PATIENCE, async {
        while feed.summary().state != SessionState::Idle {
            sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
    followup::push(shared, session, &first, Some(id)).unwrap();
    followup::push(shared, session, &Message::text("next"), None).unwrap();
    followup::resume(shared, session).await.unwrap();
    timeout(crate::PATIENCE, async {
        while !journal
            .calls()
            .iter()
            .any(|call| matches!(call, FakeCall::Send { text, .. } if text.ends_with("next")))
        {
            sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
    assert_eq!(sends(&journal), 2);
    shared.close();
}

/// A queue edit cannot replace text while a sender is waiting to commit it.
#[tokio::test(flavor = "multi_thread")]
async fn a_claimed_queue_row_refuses_edits_until_delivery_resolves() {
    let (fixture, feed, _) = session().await;
    let shared = &fixture.shared;
    let id = PromptId::from_uuid(uuid::Uuid::now_v7());
    followup::push(shared, feed.id(), &Message::text("old"), Some(id)).unwrap();
    let (text, claim) = followup::claim(shared, &feed, id).unwrap().unwrap();
    let edit = || {
        followup::edit(
            shared,
            feed.id(),
            (&[Message::text("new")], &[Some(id)]),
            &[id],
        )
    };
    assert_eq!(text.text, "old");
    assert!(edit().is_err());
    drop(claim);
    edit().unwrap();
    let (text, _) = followup::claim(shared, &feed, id).unwrap().unwrap();
    assert_eq!(text.text, "new");
}

/// A known process exit keeps the same ID retryable for a start or Steer,
/// and retains a queued row in place until the retry succeeds.
#[tokio::test(flavor = "multi_thread")]
async fn an_exited_delivery_keeps_direct_and_queued_prompts_retryable() {
    use ensemblr_core::followup::SendHow;
    use ensemblr_protocol::Failure;
    for (queued, steer) in [(false, false), (true, false), (false, true), (true, true)] {
        let (fixture, feed, journal) =
            session_with_script(r#"{"step":"pause","ms":60000}"#, SessionModes::OFF).await;
        let shared = &fixture.shared;
        let session = feed.id();
        if steer {
            open::send(
                shared,
                session,
                Message::text("initial"),
                (SendHow::Queue, None),
            )
            .await
            .unwrap();
        }
        let id = PromptId::from_uuid(uuid::Uuid::now_v7());
        let text = Message::text("retry me");
        if queued {
            followup::push(shared, session, &text, Some(id)).unwrap();
            followup::publish(shared, &feed);
        }
        journal.exit_next_delivery();
        let result = if queued {
            followup::send_now(shared, session, id).await
        } else {
            open::send(
                shared,
                session,
                text.clone(),
                (
                    if steer {
                        SendHow::Steer
                    } else {
                        SendHow::Queue
                    },
                    Some(id),
                ),
            )
            .await
        };
        assert!(
            matches!(result, Err(Failure::SessionNotRunning { .. })),
            "{result:?}"
        );
        assert!(!followup::recorded(shared, session, id).unwrap());
        if queued {
            assert_eq!(feed.detail().queue[0].prompt_id, Some(id));
            followup::send_now(shared, session, id).await.unwrap();
        } else {
            open::send(
                shared,
                session,
                text,
                (
                    if steer {
                        SendHow::Steer
                    } else {
                        SendHow::Queue
                    },
                    Some(id),
                ),
            )
            .await
            .unwrap();
        }
        assert!(followup::recorded(shared, session, id).unwrap());
        shared.close();
    }
}

/// Opens a Session on a fake Harness and returns its fixture, feed and send journal.
async fn session() -> (
    Fixture,
    std::sync::Arc<crate::hub::sessions::SessionFeed>,
    FakeJournal,
) {
    session_with_script(r#"{"step":"text","literal":"Hello."}"#, SessionModes::OFF).await
}

/// Retrying the user's held message sends it alone: a Concierge Task's row
/// queued beside it stays, with its claim.
#[tokio::test(flavor = "multi_thread")]
async fn a_retry_of_a_held_message_leaves_a_concierge_tasks_row_and_claim() {
    use ensemblr_control::{LeaseId, Origin, OriginKind};
    use ensemblr_core::{control::Lineage, followup::SendHow};
    let (fixture, feed, journal) = session_with_script(
        r#"{"step":"pause","ms":60000}"#,
        SessionModes {
            plan: true,
            ..SessionModes::OFF
        },
    )
    .await;
    let shared = &fixture.shared;
    let session = feed.id();
    let own = PromptId::from_uuid(uuid::Uuid::now_v7());
    let task = PromptId::from_uuid(uuid::Uuid::now_v7());
    let message = Message::text("mine");
    journal.disconnect_plan_tool(true);
    let refused = open::send(shared, session, message.clone(), (SendHow::Auto, Some(own))).await;
    assert!(refused.is_err());
    followup::push(shared, session, &Message::text("the task's"), Some(task)).unwrap();
    followup::publish(shared, &feed);
    let origin = Origin {
        kind: OriginKind::Concierge {
            task: "task-1".to_owned(),
            title: "Title".to_owned(),
            lease: LeaseId::from_bytes([1; 16]),
            projects: Vec::new(),
        },
        workspace: None,
        lineage: Lineage::ROOT,
        has_chat_tab: false,
        spelling: ensemblr_policy::Spelling::Mcp,
    };
    let claim = crate::control::bridge::claim(&origin, ensemblr_policy::Spelling::Mcp).unwrap();
    shared.control.bridge.started.hold(session, task, claim);
    journal.disconnect_plan_tool(false);

    open::send(shared, session, message, (SendHow::Auto, Some(own)))
        .await
        .unwrap();

    assert_eq!(sends(&journal), 1);
    assert!(
        followup::queued_message(shared, session, own, false)
            .unwrap()
            .is_none()
    );
    assert!(
        followup::queued_message(shared, session, task, false)
            .unwrap()
            .is_some()
    );
    assert!(shared.control.bridge.started.holds(session, task));
    shared.close();
}

/// Opens a fake Session using the supplied Harness script and `modes`.
async fn session_with_script(
    source: &str,
    modes: SessionModes,
) -> (
    Fixture,
    std::sync::Arc<crate::hub::sessions::SessionFeed>,
    FakeJournal,
) {
    let journal = FakeJournal::default();
    let fixture = Fixture::with_config(|config| {
        let script = Script::parse(Path::new("hello.jsonl"), source).unwrap();
        config.fake = Some(FakeConfig {
            journal: Some(journal.clone()),
            ..FakeConfig::new(BTreeMap::from([("hello".to_owned(), script)]))
        });
    })
    .await;
    let shared = &fixture.shared;
    let feed = open(
        shared,
        Opened {
            id: None,
            workspace: fixture.workspace,
            model: Some("fake/hello".to_owned()),
            harness: None,
            thinking: None,
            modes,
            linked: Vec::new(),
            worktree: None,
            lineage: Lineage::ROOT,
            name: None,
            prompt: None,
            prompt_id: None,
            start: true,
            started_by: None,
            brief: None,
        },
    )
    .await
    .unwrap();
    (fixture, feed, journal)
}

#[tokio::test(flavor = "multi_thread")]
async fn a_failed_prompt_commit_does_not_start_the_harness_turn() {
    let (fixture, feed, journal) = session().await;
    let shared = &fixture.shared;
    shared
        .state
        .store()
        .local(|sql| {
            sql.execute_batch(
                "CREATE TEMP TRIGGER reject_prompt BEFORE INSERT ON timeline
             WHEN NEW.kind = 'user_prompt' BEGIN SELECT RAISE(ABORT, 'fixture'); END;",
            )?;
            Ok(())
        })
        .unwrap();
    let id = PromptId::from_uuid(uuid::Uuid::now_v7());
    let result = open::send(
        shared,
        feed.id(),
        Message::text("keep this prompt"),
        (ensemblr_core::followup::SendHow::Queue, Some(id)),
    )
    .await;
    assert_eq!(
        result.unwrap_err(),
        ensemblr_protocol::Failure::PromptNotSaved
    );
    assert!(!followup::recorded(shared, feed.id(), id).unwrap());
    assert!(
        !journal
            .calls()
            .iter()
            .any(|call| matches!(call, FakeCall::Send { .. }))
    );
    shared.close();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_prompt_retries_when_the_store_unlocks_before_the_deadline() {
    let (fixture, feed, journal) = session().await;
    let shared = &fixture.shared;
    let id = PromptId::from_uuid(uuid::Uuid::now_v7());
    let path = shared.config.places.database();
    let (ready, locked) = oneshot::channel();
    let writing = tokio::task::spawn_blocking(move || {
        let other = rusqlite::Connection::open(path).unwrap();
        other.execute_batch("BEGIN IMMEDIATE").unwrap();
        ready.send(()).unwrap();
        std::thread::sleep(Duration::from_millis(200));
        other.execute_batch("COMMIT").unwrap();
    });
    locked.await.unwrap();
    for _ in 0..2 {
        open::send(
            shared,
            feed.id(),
            Message::text("commit before sending"),
            (ensemblr_core::followup::SendHow::Queue, Some(id)),
        )
        .await
        .unwrap();
    }
    writing.await.unwrap();
    assert!(followup::recorded(shared, feed.id(), id).unwrap());
    assert_eq!(sends(&journal), 1);
    shared.close();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_prompt_that_cannot_commit_keeps_its_queue_row() {
    let (fixture, feed, journal) = session().await;
    let shared = &fixture.shared;
    let id = PromptId::from_uuid(uuid::Uuid::now_v7());
    followup::push(shared, feed.id(), &Message::text("still queued"), Some(id)).unwrap();
    followup::publish(shared, &feed);
    let other = rusqlite::Connection::open(shared.config.places.database()).unwrap();
    other.execute_batch("BEGIN IMMEDIATE").unwrap();
    let result = followup::send_now(shared, feed.id(), id).await;
    assert_eq!(
        result.unwrap_err(),
        ensemblr_protocol::Failure::PromptNotSaved
    );
    assert!(!followup::recorded(shared, feed.id(), id).unwrap());
    assert_eq!(feed.detail().queue[0].prompt_id, Some(id));
    assert!(
        !journal
            .calls()
            .iter()
            .any(|call| matches!(call, FakeCall::Send { .. }))
    );
    other.execute_batch("ROLLBACK").unwrap();
    shared.close();
}

/// Verifies durable identity and a single Harness send across a queued prompt retry.
#[tokio::test(flavor = "multi_thread")]
async fn a_legacy_queue_id_survives_a_retry_and_a_committed_prompt_is_never_resent() {
    let (fixture, feed, journal) = session().await;
    let shared = &fixture.shared;
    let session = feed.id();
    shared
        .state
        .store()
        .local(|sql| {
            sql.execute(
                "INSERT INTO queued_messages (session, position, text, parked)
             VALUES (?1, 1, 'legacy queued prompt', 0)",
                [session.to_string()],
            )?;
            Ok(())
        })
        .unwrap();
    followup::name_legacy(shared, session).unwrap();
    followup::publish(shared, &feed);
    let id = feed.detail().queue[0].prompt_id.unwrap();
    followup::name_legacy(shared, session).unwrap();
    followup::publish(shared, &feed);
    assert_eq!(feed.detail().queue[0].prompt_id, Some(id));

    open::send(
        shared,
        session,
        Message::text("legacy queued prompt"),
        (ensemblr_core::followup::SendHow::Queue, Some(id)),
    )
    .await
    .unwrap();
    assert!(followup::recorded(shared, session, id).unwrap());
    followup::send_now(shared, session, id).await.unwrap();
    assert_eq!(
        feed.detail().queue,
        [] as [ensemblr_protocol::QueuedMessage; 0]
    );
    assert_eq!(sends(&journal), 1);
    shared.close();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_queued_prompt_survives_install_and_drains_when_admission_reopens() {
    let (fixture, feed, journal) = session().await;
    let shared = &fixture.shared;
    let session = feed.id();
    let prompt = PromptId::from_uuid(uuid::Uuid::now_v7());
    shared.updates.set_installing_for_test(true);
    followup::push(shared, session, &Message::text("queued"), Some(prompt)).unwrap();
    followup::publish(shared, &feed);
    let commands = shared.sessions.commands(session).unwrap();
    commands.send(Command::Drain).await.unwrap();
    let (done, answered) = oneshot::channel();
    commands.send(Command::MarkRead { done }).await.unwrap();
    answered.await.unwrap().unwrap();

    assert_eq!(feed.detail().queue[0].prompt_id, Some(prompt));
    assert!(!feed.has_prompt(prompt));
    assert!(followup::send_now(shared, session, prompt).await.is_err());
    assert_eq!(feed.detail().queue[0].prompt_id, Some(prompt));

    shared.updates.set_installing_for_test(false);
    timeout(crate::PATIENCE, async {
        while !feed.has_prompt(prompt) || sends(&journal) == 0 || !feed.detail().queue.is_empty() {
            sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();

    assert_eq!(
        feed.detail().queue,
        Vec::<ensemblr_protocol::QueuedMessage>::new()
    );
    assert_eq!(sends(&journal), 1);
    assert!(followup::recorded(shared, session, prompt).unwrap());
    shared.close();
}

/// Two editors cannot both recover a message; the complete message is returned once.
#[tokio::test(flavor = "multi_thread")]
async fn taking_a_queued_message_for_edit_has_one_winner() {
    use ensemblr_protocol::Response;
    let (fixture, feed, _) = session().await;
    let shared = &fixture.shared;
    let id = PromptId::from_uuid(uuid::Uuid::now_v7());
    let message = Message::text("recover this");
    followup::push(shared, feed.id(), &message, Some(id)).unwrap();
    assert_eq!(
        followup::take_for_edit(shared, feed.id(), id).unwrap(),
        Response::TakenQueued {
            message: Some(message)
        }
    );
    assert_eq!(
        followup::take_for_edit(shared, feed.id(), id).unwrap(),
        Response::TakenQueued { message: None }
    );
    assert!(
        followup::queued_message(shared, feed.id(), id, false)
            .unwrap()
            .is_none()
    );
    shared.close();
}

/// An unacknowledged written Steer stays recorded and cannot be sent again.
#[tokio::test(flavor = "multi_thread")]
async fn a_written_steer_with_a_lost_reply_is_never_retried() {
    use ensemblr_core::followup::SendHow;
    for queued in [false, true] {
        let (fixture, feed, journal) =
            session_with_script(r#"{"step":"pause","ms":60000}"#, SessionModes::OFF).await;
        let shared = &fixture.shared;
        let session = feed.id();
        open::send(
            shared,
            session,
            Message::text("initial"),
            (SendHow::Queue, None),
        )
        .await
        .unwrap();
        let id = PromptId::from_uuid(uuid::Uuid::now_v7());
        let message = Message::text("written once");
        if queued {
            followup::push(shared, session, &message, Some(id)).unwrap();
            followup::publish(shared, &feed);
        }
        journal.lose_next_reply();
        let result = if queued {
            followup::send_now(shared, session, id).await
        } else {
            open::send(shared, session, message.clone(), (SendHow::Steer, Some(id))).await
        };
        assert!(result.is_err());
        assert!(followup::recorded(shared, session, id).unwrap());
        assert!(
            followup::queued_message(shared, session, id, false)
                .unwrap()
                .is_none()
        );
        let page = crate::sessions::timeline::read(
            shared,
            session,
            crate::sessions::timeline::Page::Latest,
            100,
        )
        .await
        .unwrap();
        let ensemblr_protocol::Response::Timeline { page } = page else {
            panic!("expected timeline");
        };
        assert_eq!(page.entries.iter().filter(|entry| matches!(&entry.kind, ensemblr_core::timeline::EntryKind::UserPrompt { text, .. } if text == "written once")).count(), 1);
        assert!(page.entries.iter().any(|entry| matches!(
            entry.kind,
            ensemblr_core::timeline::EntryKind::Failure { .. }
        )));
        let before = journal.calls().len();
        let _retry = open::send(shared, session, message, (SendHow::Steer, Some(id))).await;
        assert_eq!(journal.calls().len(), before);
        followup::resume(shared, session).await.unwrap();
        assert_eq!(journal.calls().len(), before);
        shared.close();
    }
}

/// A disconnected plan server blocks mode changes and planning turns until it reconnects.
#[tokio::test(flavor = "multi_thread")]
async fn planning_requires_a_connected_tool_and_recovers_in_the_same_session() {
    use ensemblr_core::{followup::SendHow, modes::ModeChange};
    use ensemblr_protocol::{AgentFailure, Failure};
    let (fixture, feed, journal) = session().await;
    let shared = &fixture.shared;
    let session = feed.id();
    journal.disconnect_plan_tool(true);
    assert!(matches!(
        crate::sessions::modes::set(shared, session, ModeChange::Plan(true)).await,
        Err(Failure::Agent(AgentFailure::PlanToolDisconnected { .. }))
    ));
    journal.disconnect_plan_tool(false);
    crate::sessions::modes::set(shared, session, ModeChange::Plan(true))
        .await
        .unwrap();
    journal.disconnect_plan_tool(true);
    let before = sends(&journal);
    assert!(matches!(
        open::send(
            shared,
            session,
            Message::text("plan this"),
            (SendHow::Queue, None)
        )
        .await,
        Err(Failure::Agent(AgentFailure::PlanToolDisconnected { .. }))
    ));
    assert_eq!(sends(&journal), before);
    journal.disconnect_plan_tool(false);
    open::send(
        shared,
        session,
        Message::text("plan this"),
        (SendHow::Queue, None),
    )
    .await
    .unwrap();
    assert_eq!(sends(&journal), before + 1);
    shared.close();
}

/// A refused first planning message is durable, held, and retryable once in its Session.
#[tokio::test(flavor = "multi_thread")]
async fn a_refused_first_plan_message_is_kept_in_the_held_queue() {
    use ensemblr_core::followup::SendHow;
    use ensemblr_protocol::SessionState;
    for stop_first in [false, true] {
        let (fixture, feed, journal) = session_with_script(
            r#"{"step":"pause","ms":60000}"#,
            SessionModes {
                plan: true,
                ..SessionModes::OFF
            },
        )
        .await;
        let shared = &fixture.shared;
        let id = PromptId::from_uuid(uuid::Uuid::now_v7());
        let message = Message::text("keep the first plan prompt");
        if stop_first {
            crate::sessions::edit::interrupt(shared, feed.id())
                .await
                .unwrap();
        }
        journal.disconnect_plan_tool(true);
        let result = open::send(
            shared,
            feed.id(),
            message.clone(),
            (SendHow::Auto, Some(id)),
        )
        .await;
        assert!(result.is_err());
        assert_eq!(
            followup::queued_message(shared, feed.id(), id, false).unwrap(),
            Some(message.clone())
        );
        assert!(feed.detail().queue[0].parked);
        assert_eq!(feed.summary().state, SessionState::Idle);
        assert_eq!(sends(&journal), 0);
        journal.disconnect_plan_tool(false);
        open::send(shared, feed.id(), message, (SendHow::Auto, Some(id)))
            .await
            .unwrap();
        assert!(
            followup::queued_message(shared, feed.id(), id, false)
                .unwrap()
                .is_none()
        );
        assert_eq!(sends(&journal), 1);
        shared.close();
    }
}

/// Refusing a queued planning turn keeps it held so future drains do not retry it.
#[tokio::test(flavor = "multi_thread")]
async fn a_refused_queued_plan_message_is_parked_without_an_automatic_retry() {
    let (fixture, feed, journal) = session_with_script(
        r#"{"step":"pause","ms":60000}"#,
        SessionModes {
            plan: true,
            ..SessionModes::OFF
        },
    )
    .await;
    let shared = &fixture.shared;
    let id = PromptId::from_uuid(uuid::Uuid::now_v7());
    let message = Message::text("keep the queued planning prompt");
    followup::push(shared, feed.id(), &message, Some(id)).unwrap();
    followup::publish(shared, &feed);
    journal.disconnect_plan_tool(true);
    assert!(followup::send_now(shared, feed.id(), id).await.is_err());
    assert_eq!(
        followup::queued_message(shared, feed.id(), id, false).unwrap(),
        Some(message)
    );
    assert!(feed.detail().queue[0].parked);
    let queries = journal.plan_queries();
    let commands = shared.sessions.commands(feed.id()).unwrap();
    commands.send(Command::Drain).await.unwrap();
    let (done, marked) = oneshot::channel();
    commands.send(Command::MarkRead { done }).await.unwrap();
    marked.await.unwrap().unwrap();
    assert_eq!(journal.plan_queries(), queries);
    assert_eq!(sends(&journal), 0);
    shared.close();
}

/// Stop waits behind an unanswered readiness check, then finishes at its ten-second bound.
#[tokio::test(start_paused = true)]
async fn stop_after_an_unanswered_plan_check_finishes_at_the_readiness_deadline() {
    let (fixture, feed, journal) = session().await;
    let shared = &fixture.shared;
    let session = feed.id();
    let commands = shared.sessions.commands(session).unwrap();
    let capacity = commands.capacity();
    let queries = journal.plan_queries();
    journal.silence_plan_tool(true);
    let (done, checked) = oneshot::channel();
    commands
        .send(Command::CheckPlanTool { done })
        .await
        .unwrap();
    while journal.plan_queries() == queries || commands.capacity() != capacity {
        tokio::task::yield_now().await;
    }
    let stop = tokio::spawn({
        let shared = std::sync::Arc::clone(shared);
        async move { crate::sessions::edit::interrupt(&shared, session).await }
    });
    while commands.capacity() == capacity {
        tokio::task::yield_now().await;
    }
    assert!(!stop.is_finished());
    tokio::time::advance(Duration::from_secs(9)).await;
    assert!(!stop.is_finished());
    tokio::time::advance(Duration::from_secs(1)).await;
    assert!(checked.await.unwrap().is_err());
    stop.await.unwrap().unwrap();
    shared.close();
}
