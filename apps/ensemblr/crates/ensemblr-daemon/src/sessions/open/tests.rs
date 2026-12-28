use ensemblr_core::{HarnessId, SessionRecord};

use super::harness_model;

/// Sending orders the actor command before Restart, then releases the lock
/// even while the send is waiting for the actor's reply.
#[tokio::test]
async fn send_holds_the_start_lock_until_its_command_is_enqueued() {
    use std::future::pending;
    use std::pin::pin;
    use std::task::{Context, Waker};

    use super::*;
    use crate::control::ops::workspace::tests::fixture::Fixture;
    use crate::sessions::Running;
    use crate::state::lock;
    use ensemblr_core::control::Lineage;

    let fixture = Fixture::new().await;
    let shared = &fixture.shared;
    let session = fixture.session(Lineage::ROOT, SessionModes::OFF);
    let (commands, mut inbox) = mpsc::channel(1);
    commands.try_send(Command::Drain).unwrap();
    let worker = tokio::spawn(pending::<()>());
    lock(&shared.sessions.running).insert(
        session,
        Running {
            commands,
            task: worker.abort_handle(),
        },
    );

    let mut send = pin!(send_message(
        shared,
        session,
        Message::text("go"),
        Delivery::Prompt(SendHow::Auto, None, None),
        None,
    ));
    let mut restart = pin!(shared.sessions.reopening(session));
    let cx = &mut Context::from_waker(Waker::noop());
    assert!(send.as_mut().poll(cx).is_pending());
    assert!(restart.as_mut().poll(cx).is_pending());

    assert!(matches!(inbox.try_recv(), Ok(Command::Drain)));
    assert!(send.as_mut().poll(cx).is_pending());
    assert!(restart.as_mut().poll(cx).is_ready());
    let Command::Send { done, .. } = inbox.try_recv().unwrap() else {
        panic!("the send did not enqueue its command");
    };
    done.send(Ok(Disposition::Start)).unwrap();
    assert!(matches!(
        send.await,
        Ok(Response::Sent {
            disposition: Disposition::Start
        })
    ));
}

/// A manual send waiting for its Session to reopen keeps its row through update shutdown.
#[tokio::test]
async fn a_manual_send_waiting_for_reopen_keeps_its_prompt_during_an_update() {
    use std::pin::pin;
    use std::task::{Context, Waker};

    use super::*;
    use crate::control::ops::workspace::tests::fixture::Fixture;
    use crate::sessions::followup;
    use ensemblr_core::control::Lineage;

    let fixture = Fixture::new().await;
    let shared = &fixture.shared;
    let session = fixture.session(Lineage::ROOT, SessionModes::OFF);
    let prompt = PromptId::from_uuid(uuid::Uuid::now_v7());
    let message = Message::text("queued");
    let (_, record) = crate::sessions::recorded(shared, session).unwrap();
    crate::sessions::register(shared, session, &record);
    followup::push(shared, session, &message, Some(prompt)).unwrap();
    let reopening = shared.sessions.reopening(session).await;
    let mut send = pin!(followup::send_now(shared, session, prompt));
    let cx = &mut Context::from_waker(Waker::noop());
    assert!(send.as_mut().poll(cx).is_pending());

    shared.updates.set_installing_for_test(true);
    assert_eq!(
        followup::queued_message(shared, session, prompt, false).unwrap(),
        Some(message)
    );
    drop(reopening);
}

/// A send queued during actor retirement reaches the replacement after teardown.
#[tokio::test]
async fn send_retries_after_the_retiring_actor_drops_its_inbox() {
    use std::future::pending;
    use std::pin::pin;
    use std::task::{Context, Waker};

    use super::*;
    use crate::control::ops::workspace::tests::fixture::Fixture;
    use crate::sessions::Running;
    use crate::state::lock;
    use ensemblr_core::control::Lineage;

    let fixture = Fixture::new().await;
    let shared = &fixture.shared;
    let session = fixture.session(Lineage::ROOT, SessionModes::OFF);
    let worker = tokio::spawn(pending::<()>());
    let (commands, retiring) = mpsc::channel(1);
    lock(&shared.sessions.running).insert(
        session,
        Running {
            commands: commands.clone(),
            task: worker.abort_handle(),
        },
    );

    let mut send = pin!(send(
        shared,
        session,
        Message::text("try again"),
        (SendHow::Auto, None),
    ));
    let cx = &mut Context::from_waker(Waker::noop());
    assert!(send.as_mut().poll(cx).is_pending());
    assert_eq!(commands.capacity(), 0);

    let (commands, mut replacement) = mpsc::channel(1);
    lock(&shared.sessions.running).insert(
        session,
        Running {
            commands,
            task: worker.abort_handle(),
        },
    );
    drop(retiring);

    assert!(send.as_mut().poll(cx).is_pending());
    let Command::Send { message, done, .. } = replacement.try_recv().unwrap() else {
        panic!("the replacement did not receive the prompt");
    };
    assert_eq!(message.own_words(), "try again");
    done.send(Ok(Disposition::Start)).unwrap();
    assert!(matches!(
        send.await,
        Ok(Response::Sent {
            disposition: Disposition::Start
        })
    ));
    worker.abort();
}

#[test]
fn a_harness_is_told_its_model_without_its_prefix() {
    let record = |model: &str| SessionRecord::opened(HarnessId::Fake, Some(model.to_owned()));

    assert_eq!(harness_model(&record("fake/e2e")).as_deref(), Some("e2e"));
    assert_eq!(harness_model(&record("opus")).as_deref(), Some("opus"));
    assert_eq!(
        harness_model(&record("pi/mistral/large")).as_deref(),
        Some("pi/mistral/large"),
        "another Harness's prefix stays"
    );
    assert_eq!(
        harness_model(&SessionRecord::opened(HarnessId::Fake, None)),
        None
    );
}

#[tokio::test]
async fn an_agent_cannot_send_the_factory_explore_command() {
    use super::*;
    use crate::control::ops::workspace::tests::fixture::Fixture;
    use ensemblr_core::control::Lineage;
    let fixture = Fixture::new().await;
    let session = fixture.session(Lineage::ROOT, SessionModes::OFF);
    for text in [
        "/factory:maintain explore",
        "  /factory:maintain explore ENG-1",
    ] {
        let message = Message::text(text);
        assert!(check_agent_message(&message).is_ok());
        assert!(matches!(
            send_agent(&fixture.shared, session, message, SendHow::Steer, None).await,
            Err(Failure::CommandUnavailable { command }) if command == USERS_EXPLORE
        ));
    }
}
