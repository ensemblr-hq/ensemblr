//! The mailbox on paused time: listening and its grace, the
//! acknowledgements and their timeout, the capacity, the order and size of
//! a take, a newer poll, a poll that hangs up.

use std::sync::Arc;
use std::time::Duration;

use ensemblr_bridge::ops::{
    ACK_TIMEOUT_MS, Ack, GRACE_MS, PENDING_MAX, Sender, TAKE_MAX, TakeConciergeMessages, Taken,
};
use tokio::task::JoinHandle;

use super::{Mailbox, NOT_CONFIRMED, Outcome, Refused};

fn sender() -> Sender {
    Sender {
        workspace_id: "w".to_owned(),
        workspace_name: "Rate limits".to_owned(),
        project_id: "p".to_owned(),
        project_name: "api".to_owned(),
        session_id: Some("s".to_owned()),
        session_title: Some("Retry budget".to_owned()),
    }
}

fn poll(wait_ms: u32, acks: Vec<Ack>) -> TakeConciergeMessages {
    TakeConciergeMessages {
        wait_ms: Some(wait_ms),
        acks,
    }
}

fn ack(id: &str, delivered: bool, reason: Option<&str>) -> Ack {
    Ack {
        id: id.to_owned(),
        delivered,
        reason: reason.map(str::to_owned),
    }
}

/// A poll running on its own task.
fn polling(mailbox: &Arc<Mailbox>, wait_ms: u32, acks: Vec<Ack>) -> JoinHandle<Taken> {
    let mailbox = Arc::clone(mailbox);
    tokio::spawn(async move { mailbox.take(&poll(wait_ms, acks)).await })
}

/// A message being delivered on its own task.
fn sending(mailbox: &Arc<Mailbox>, text: &str) -> JoinHandle<Result<Outcome, Refused>> {
    let mailbox = Arc::clone(mailbox);
    let text = text.to_owned();
    tokio::spawn(async move {
        mailbox
            .deliver(None, "blocked".to_owned(), text, sender())
            .await
    })
}

/// Lets every spawned task run until it waits.
async fn settle() {
    for _ in 0..8 {
        tokio::task::yield_now().await;
    }
}

/// Lets a poll end on its wait, so the grace starts.
async fn polled_once(mailbox: &Arc<Mailbox>) {
    let taken = mailbox.take(&poll(1_000, Vec::new())).await;
    assert_eq!(taken, Taken::default());
}

#[tokio::test(start_paused = true)]
async fn not_connected_is_not_found_and_free() {
    let mailbox = Mailbox::default();
    assert!(!mailbox.listening());
    let refused = mailbox
        .deliver(None, "done".to_owned(), "x".to_owned(), sender())
        .await;
    assert_eq!(refused, Err(Refused::NotListening));
    assert_eq!(mailbox.pending(), 0);
}

#[tokio::test(start_paused = true)]
async fn a_concierge_listens_for_the_grace_after_a_poll_ends() {
    let mailbox = Arc::new(Mailbox::default());
    polled_once(&mailbox).await;
    assert!(mailbox.listening());
    tokio::time::advance(Duration::from_millis(GRACE_MS - 1)).await;
    let kept = sending(&mailbox, "still heard");
    settle().await;
    assert_eq!(mailbox.pending(), 1);
    tokio::time::advance(Duration::from_millis(2)).await;
    assert!(!mailbox.listening());
    let refused = mailbox
        .deliver(None, "done".to_owned(), "too late".to_owned(), sender())
        .await;
    assert_eq!(refused, Err(Refused::NotListening));
    kept.abort();
}

#[tokio::test(start_paused = true)]
async fn an_ack_tells_the_sender_delivered_or_failed() {
    let mailbox = Arc::new(Mailbox::default());
    let open = polling(&mailbox, 25_000, Vec::new());
    settle().await;
    let first = sending(&mailbox, "first");
    let taken = open.await.unwrap();
    assert_eq!(taken.messages.len(), 1);
    let id = taken.messages[0].id.clone();
    assert_eq!(taken.messages[0].sender, sender());

    let second = sending(&mailbox, "second");
    let next = polling(&mailbox, 25_000, vec![ack(&id, true, None)]);
    assert_eq!(first.await.unwrap(), Ok(Outcome::Delivered));
    let taken = next.await.unwrap();
    let id = taken.messages[0].id.clone();
    polling(&mailbox, 1_000, vec![ack(&id, false, Some("Archived"))]);
    assert_eq!(
        second.await.unwrap(),
        Ok(Outcome::Failed("Archived".to_owned()))
    );
}

#[tokio::test(start_paused = true)]
async fn no_ack_in_time_fails_the_message_and_drops_it() {
    let mailbox = Arc::new(Mailbox::default());
    let open = polling(&mailbox, 60_000, Vec::new());
    settle().await;
    open.abort();
    settle().await;
    let sent = sending(&mailbox, "nobody takes me");
    settle().await;
    assert_eq!(mailbox.pending(), 1);
    let taken = mailbox.take(&poll(1_000, Vec::new())).await;
    assert_eq!(taken.messages.len(), 1, "handed over but not acknowledged");
    assert_eq!(mailbox.pending(), 1, "in-flight still occupies capacity");
    tokio::time::advance(Duration::from_millis(ACK_TIMEOUT_MS)).await;
    assert_eq!(
        sent.await.unwrap(),
        Ok(Outcome::Failed(NOT_CONFIRMED.to_owned()))
    );
    assert_eq!(mailbox.pending(), 0, "dropped, never handed over late");
}

#[tokio::test(start_paused = true)]
async fn a_message_whose_sender_hung_up_still_expires_on_its_timeout() {
    let mailbox = Arc::new(Mailbox::default());
    let open = polling(&mailbox, 60_000, Vec::new());
    settle().await;
    let sent = sending(&mailbox, "my sender leaves");
    let taken = open.await.unwrap();
    assert_eq!(taken.messages.len(), 1);
    let queued = sending(&mailbox, "not taken yet");
    settle().await;
    sent.abort();
    queued.abort();
    settle().await;
    assert_eq!(mailbox.pending(), 2);

    tokio::time::advance(Duration::from_millis(ACK_TIMEOUT_MS)).await;

    let taken = mailbox.take(&poll(1_000, Vec::new())).await;
    assert_eq!(taken, Taken::default(), "never handed over late");
    assert_eq!(mailbox.pending(), 0, "gone from in flight and pending");
}

#[tokio::test(start_paused = true)]
async fn expired_messages_free_a_full_mailbox_for_the_next_post() {
    let mailbox = Arc::new(Mailbox::default());
    let _open = mailbox.open();
    let senders: Vec<_> = (0..PENDING_MAX)
        .map(|n| sending(&mailbox, &format!("m{n}")))
        .collect();
    settle().await;
    for sent in senders {
        sent.abort();
    }
    settle().await;

    tokio::time::advance(Duration::from_millis(ACK_TIMEOUT_MS)).await;

    let posted = mailbox.post(None, "progress".to_owned(), "after".to_owned(), sender());
    assert!(posted.is_ok(), "the expired messages left their places");
}

#[tokio::test(start_paused = true)]
async fn sixteen_wait_at_most() {
    let mailbox = Arc::new(Mailbox::default());
    let open = polling(&mailbox, 60_000, Vec::new());
    settle().await;
    open.abort();
    settle().await;
    let senders: Vec<_> = (0..PENDING_MAX)
        .map(|n| sending(&mailbox, &format!("m{n}")))
        .collect();
    settle().await;
    assert_eq!(mailbox.pending(), PENDING_MAX);
    let refused = mailbox
        .deliver(None, "progress".to_owned(), "one more".to_owned(), sender())
        .await;
    assert_eq!(refused, Err(Refused::Full));
    let taken = mailbox.take(&poll(1_000, Vec::new())).await;
    assert_eq!(taken.messages.len(), TAKE_MAX);
    assert_eq!(mailbox.pending(), PENDING_MAX);
    let refused = mailbox
        .deliver(
            None,
            "progress".to_owned(),
            "still full".to_owned(),
            sender(),
        )
        .await;
    assert_eq!(refused, Err(Refused::Full), "in-flight messages count");
    for sent in senders {
        sent.abort();
    }
}

#[tokio::test(start_paused = true)]
async fn a_take_hands_over_eight_at_most_oldest_first() {
    let mailbox = Arc::new(Mailbox::default());
    let open = polling(&mailbox, 60_000, Vec::new());
    settle().await;
    open.abort();
    settle().await;
    let senders: Vec<_> = (0..10)
        .map(|n| sending(&mailbox, &format!("m{n}")))
        .collect();
    settle().await;
    let first = mailbox.take(&poll(1_000, Vec::new())).await;
    let texts: Vec<_> = first.messages.iter().map(|m| m.message.as_str()).collect();
    assert_eq!(texts.len(), TAKE_MAX);
    assert_eq!(texts, ["m0", "m1", "m2", "m3", "m4", "m5", "m6", "m7"]);
    let acks = first
        .messages
        .iter()
        .map(|message| ack(&message.id, true, None))
        .collect();
    let rest = mailbox.take(&poll(1_000, acks)).await;
    let texts: Vec<_> = rest.messages.iter().map(|m| m.message.as_str()).collect();
    assert_eq!(texts, ["m8", "m9"]);
    for sent in senders {
        sent.abort();
    }
}

#[tokio::test(start_paused = true)]
async fn unacknowledged_messages_are_redelivered_before_pending_ones() {
    let mailbox = Arc::new(Mailbox::default());
    let open = polling(&mailbox, 60_000, Vec::new());
    settle().await;
    let (_first_id, first_answered) = mailbox
        .post(None, "blocked".to_owned(), "first".to_owned(), sender())
        .unwrap();
    let (_second_id, second_answered) = mailbox
        .post(None, "blocked".to_owned(), "second".to_owned(), sender())
        .unwrap();
    let first = open.await.unwrap();
    let (_later_id, later_answered) = mailbox
        .post(None, "blocked".to_owned(), "later".to_owned(), sender())
        .unwrap();

    let redelivered = mailbox.take(&poll(1_000, Vec::new())).await;
    assert_eq!(redelivered.messages, first.messages);
    let first_id = first.messages[0].id.clone();
    let partial = mailbox
        .take(&poll(1_000, vec![ack(&first_id, true, None)]))
        .await;
    assert_eq!(partial.messages.len(), 1);
    assert_eq!(partial.messages[0].message, "second");
    let remaining_id = partial.messages[0].id.clone();
    let pending = mailbox
        .take(&poll(1_000, vec![ack(&remaining_id, true, None)]))
        .await;
    assert_eq!(pending.messages[0].message, "later");

    assert_eq!(first_answered.await.unwrap(), Outcome::Delivered);
    assert_eq!(second_answered.await.unwrap(), Outcome::Delivered);
    drop(later_answered);
}

#[tokio::test(start_paused = true)]
async fn a_newer_poll_ends_the_open_one_with_nothing() {
    let mailbox = Arc::new(Mailbox::default());
    let older = polling(&mailbox, 60_000, Vec::new());
    settle().await;
    let newer = polling(&mailbox, 60_000, Vec::new());
    settle().await;
    assert!(older.is_finished(), "the older poll answered at once");
    assert_eq!(older.await.unwrap(), Taken::default());
    let sent = sending(&mailbox, "to the newer");
    let taken = newer.await.unwrap();
    assert_eq!(taken.messages[0].message, "to the newer");
    sent.abort();
}

#[tokio::test(start_paused = true)]
async fn a_poll_that_hangs_up_leaves_the_messages_pending() {
    let mailbox = Arc::new(Mailbox::default());
    let open = polling(&mailbox, 60_000, Vec::new());
    settle().await;
    // Post without yielding back to the poll: cancellation wins the race,
    // so this proves its drop path does not drain what was waiting.
    let (_id, answered) = mailbox
        .post(None, "blocked".to_owned(), "kept".to_owned(), sender())
        .unwrap();
    assert_eq!(mailbox.pending(), 1);
    open.abort();
    settle().await;
    assert_eq!(mailbox.pending(), 1, "the cancelled poll took nothing");
    let taken = mailbox.take(&poll(1_000, Vec::new())).await;
    assert_eq!(taken.messages[0].message, "kept");
    drop(answered);
}

#[tokio::test(start_paused = true)]
async fn an_idle_poll_is_never_woken() {
    let mailbox = Arc::new(Mailbox::default());
    let open = polling(&mailbox, 25_000, Vec::new());
    settle().await;
    tokio::time::advance(Duration::from_secs(25)).await;
    assert_eq!(open.await.unwrap(), Taken::default());
    assert_eq!(mailbox.wakeups(), 0);
}

#[tokio::test(start_paused = true)]
async fn a_message_names_the_concierge_task_whose_tree_wrote_it() {
    let mailbox = Arc::new(Mailbox::default());
    let open = polling(&mailbox, 60_000, Vec::new());
    settle().await;
    let task = Some("task-1".to_owned());
    let _posted = mailbox
        .post(
            task.clone(),
            "done".to_owned(),
            "shipped".to_owned(),
            sender(),
        )
        .unwrap();
    let _other = mailbox
        .post(None, "done".to_owned(), "elsewhere".to_owned(), sender())
        .unwrap();
    let taken = open.await.unwrap();
    let tasks: Vec<_> = taken
        .messages
        .iter()
        .map(|message| message.task.clone())
        .collect();
    assert_eq!(tasks, [task, None]);
}
