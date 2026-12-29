//! The mailbox on paused time: listening and its grace, the
//! acknowledgements and their timeout, the capacity, the order and size of
//! a take, a newer poll, a poll that hangs up.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use ensemblr_bridge::ops::{
    ACK_TIMEOUT_MS, Ack, ConciergeMessage, GRACE_MS, PENDING_MAX, Sender, TAKE_MAX, Taken,
};
use tokio::task::JoinHandle;

use super::{Mailbox, Outcome, Posted, Refused};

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

/// An acknowledgement of `id`, taken or not, with Concierge's `reason`.
fn ack(id: &str, delivered: bool, reason: Option<&str>) -> Ack {
    Ack {
        id: id.to_owned(),
        delivered,
        reason: reason.map(str::to_owned),
    }
}

/// A message saying `text` for the Concierge Task `task`, with an id of its
/// own.
fn message(task: Option<String>, text: &str) -> ConciergeMessage {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    ConciergeMessage {
        id: format!("message-{}", NEXT.fetch_add(1, Ordering::Relaxed)),
        task,
        task_only: false,
        automatic: false,
        reason: "blocked".to_owned(),
        message: text.to_owned(),
        sender: sender(),
    }
}

/// Posts `text` to `mailbox`.
fn post<'a>(mailbox: &'a Mailbox, text: &str) -> Posted<'a> {
    mailbox.post(message(None, text)).unwrap()
}

/// Applies `acks` to `mailbox`, then polls it for `wait_ms`.
async fn take(mailbox: &Mailbox, wait_ms: u32, acks: &[Ack]) -> Taken {
    for ack in acks {
        mailbox.acknowledge(ack);
    }
    mailbox
        .take(Duration::from_millis(u64::from(wait_ms)))
        .await
}

/// A poll running on its own task.
fn polling(mailbox: &Arc<Mailbox>, wait_ms: u32, acks: Vec<Ack>) -> JoinHandle<Taken> {
    let mailbox = Arc::clone(mailbox);
    tokio::spawn(async move { take(&mailbox, wait_ms, &acks).await })
}

/// Posts `text` to `mailbox` and waits for what became of it, as a sender
/// that stays does: `None` when nothing was said in time.
async fn deliver(mailbox: &Mailbox, text: &str) -> Result<Option<Outcome>, Refused> {
    let mut posted = mailbox.post(message(None, text))?;
    let answer = posted.answer().await;
    Ok(answer.or_else(|| posted.withdraw()))
}

/// [`deliver`] on its own task.
fn sending(mailbox: &Arc<Mailbox>, text: &str) -> JoinHandle<Result<Option<Outcome>, Refused>> {
    let mailbox = Arc::clone(mailbox);
    let text = text.to_owned();
    tokio::spawn(async move { deliver(&mailbox, &text).await })
}

/// Lets every spawned task run until it waits.
async fn settle() {
    for _ in 0..8 {
        tokio::task::yield_now().await;
    }
}

/// Lets a poll end on its wait, so the grace starts.
async fn polled_once(mailbox: &Arc<Mailbox>) {
    let taken = take(mailbox, 1_000, &[]).await;
    assert_eq!(taken, Taken::default());
}

#[tokio::test(start_paused = true)]
async fn not_connected_is_not_found_and_free() {
    let mailbox = Mailbox::default();
    let refused = deliver(&mailbox, "x").await;
    assert_eq!(refused, Err(Refused::NotListening));
    assert_eq!(mailbox.pending(), 0);
}

#[tokio::test(start_paused = true)]
async fn a_concierge_listens_for_the_grace_after_a_poll_ends() {
    let mailbox = Arc::new(Mailbox::default());
    polled_once(&mailbox).await;
    tokio::time::advance(Duration::from_millis(GRACE_MS - 1)).await;
    let kept = sending(&mailbox, "still heard");
    settle().await;
    assert_eq!(mailbox.pending(), 1);
    tokio::time::advance(Duration::from_millis(2)).await;
    let refused = deliver(&mailbox, "too late").await;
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
    assert_eq!(first.await.unwrap(), Ok(Some(Outcome::Delivered)));
    let taken = next.await.unwrap();
    let id = taken.messages[0].id.clone();
    polling(&mailbox, 1_000, vec![ack(&id, false, Some("Archived"))]);
    assert_eq!(
        second.await.unwrap(),
        Ok(Some(Outcome::Failed("Archived".to_owned())))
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
    let taken = take(&mailbox, 1_000, &[]).await;
    assert_eq!(taken.messages.len(), 1, "handed over but not acknowledged");
    assert_eq!(mailbox.pending(), 1, "in-flight still occupies capacity");
    tokio::time::advance(Duration::from_millis(ACK_TIMEOUT_MS)).await;
    assert_eq!(sent.await.unwrap(), Ok(None));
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

    let taken = take(&mailbox, 1_000, &[]).await;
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

    let posted = mailbox.post(message(None, "after"));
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
    let refused = deliver(&mailbox, "one more").await;
    assert_eq!(refused, Err(Refused::Full));
    let taken = take(&mailbox, 1_000, &[]).await;
    assert_eq!(taken.messages.len(), TAKE_MAX);
    assert_eq!(mailbox.pending(), PENDING_MAX);
    let refused = deliver(&mailbox, "still full").await;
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
    let first = take(&mailbox, 1_000, &[]).await;
    let texts: Vec<_> = first.messages.iter().map(|m| m.message.as_str()).collect();
    assert_eq!(texts.len(), TAKE_MAX);
    assert_eq!(texts, ["m0", "m1", "m2", "m3", "m4", "m5", "m6", "m7"]);
    let acks: Vec<Ack> = first
        .messages
        .iter()
        .map(|message| ack(&message.id, true, None))
        .collect();
    let rest = take(&mailbox, 1_000, &acks).await;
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
    let mut first_posted = post(&mailbox, "first");
    let mut second_posted = post(&mailbox, "second");
    let first = open.await.unwrap();
    let later_posted = post(&mailbox, "later");

    let redelivered = take(&mailbox, 1_000, &[]).await;
    assert_eq!(redelivered.messages, first.messages);
    let first_id = first.messages[0].id.clone();
    let partial = take(&mailbox, 1_000, &[ack(&first_id, true, None)]).await;
    assert_eq!(partial.messages.len(), 1);
    assert_eq!(partial.messages[0].message, "second");
    let remaining_id = partial.messages[0].id.clone();
    let pending = take(&mailbox, 1_000, &[ack(&remaining_id, true, None)]).await;
    assert_eq!(pending.messages[0].message, "later");

    assert_eq!(first_posted.answer().await, Some(Outcome::Delivered));
    assert_eq!(second_posted.answer().await, Some(Outcome::Delivered));
    drop(later_posted);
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
    let posted = post(&mailbox, "kept");
    assert_eq!(mailbox.pending(), 1);
    open.abort();
    settle().await;
    assert_eq!(mailbox.pending(), 1, "the cancelled poll took nothing");
    let taken = take(&mailbox, 1_000, &[]).await;
    assert_eq!(taken.messages[0].message, "kept");
    drop(posted);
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
    let _posted = mailbox.post(message(task.clone(), "shipped")).unwrap();
    let _other = post(&mailbox, "elsewhere");
    let taken = open.await.unwrap();
    let tasks: Vec<_> = taken
        .messages
        .iter()
        .map(|message| message.task.clone())
        .collect();
    assert_eq!(tasks, [task, None]);
}

#[tokio::test(start_paused = true)]
async fn an_answer_that_came_at_the_last_moment_is_taken_by_the_withdrawal() {
    let mailbox = Mailbox::default();
    let _open = mailbox.open();
    let mut posted = post(&mailbox, "just in time");
    let id = take(&mailbox, 1_000, &[]).await.messages[0].id.clone();
    assert_eq!(posted.answer().await, None, "the wait ran out");

    assert!(mailbox.acknowledge(&ack(&id, true, None)));

    assert_eq!(posted.withdraw(), Some(Outcome::Delivered));
}

#[tokio::test(start_paused = true)]
async fn a_withdrawn_message_is_forgotten_and_its_ack_unknown() {
    let mailbox = Mailbox::default();
    let _open = mailbox.open();
    let mut posted = post(&mailbox, "nobody said");
    let id = take(&mailbox, 1_000, &[]).await.messages[0].id.clone();
    assert_eq!(posted.answer().await, None);

    assert_eq!(posted.withdraw(), None);

    assert_eq!(mailbox.pending(), 0);
    assert!(!mailbox.acknowledge(&ack(&id, true, None)));
}

#[tokio::test(start_paused = true)]
async fn a_live_sender_keeps_its_message_past_the_deadline() {
    let mailbox = Mailbox::default();
    let _open = mailbox.open();
    let posted = post(&mailbox, "mine to withdraw");

    tokio::time::advance(Duration::from_millis(ACK_TIMEOUT_MS)).await;

    assert_eq!(mailbox.pending(), 1);
    assert_eq!(posted.withdraw(), None);
    assert_eq!(mailbox.pending(), 0);
}

#[tokio::test(start_paused = true)]
async fn a_message_nobody_waits_for_stays_until_its_deadline() {
    let mailbox = Mailbox::default();
    let _open = mailbox.open();
    drop(post(&mailbox, "fired and forgotten"));
    assert_eq!(mailbox.pending(), 1);
    let id = take(&mailbox, 1_000, &[]).await.messages[0].id.clone();

    assert!(
        mailbox.acknowledge(&ack(&id, true, None)),
        "the mailbox still knows it"
    );
    drop(post(&mailbox, "never taken"));
    tokio::time::advance(Duration::from_millis(ACK_TIMEOUT_MS)).await;

    assert_eq!(mailbox.pending(), 0);
}

#[tokio::test(start_paused = true)]
async fn a_change_of_the_confirming_tasks_ends_the_open_poll_once() {
    let mailbox = Arc::new(Mailbox::default());
    let open = polling(&mailbox, 25_000, Vec::new());
    settle().await;

    mailbox.confirming_changed();
    settle().await;

    assert!(open.is_finished(), "the change ended the poll");
    assert_eq!(open.await.unwrap(), Taken::default());
    let next = polling(&mailbox, 25_000, Vec::new());
    settle().await;
    assert!(!next.is_finished(), "one change answers one poll");
    next.abort();
}

#[tokio::test(start_paused = true)]
async fn a_change_between_polls_answers_the_next_one_at_once() {
    let mailbox = Arc::new(Mailbox::default());
    mailbox.confirming_changed();

    let open = polling(&mailbox, 25_000, Vec::new());
    settle().await;

    assert!(open.is_finished());
}

#[tokio::test(start_paused = true)]
async fn a_change_while_no_poll_waits_survives_a_superseded_one() {
    let mailbox = Arc::new(Mailbox::default());
    let older = polling(&mailbox, 25_000, Vec::new());
    settle().await;
    let poll = mailbox.open();
    mailbox.confirming_changed();
    settle().await;
    assert_eq!(older.await.unwrap(), Taken::default());
    drop(super::Open {
        mailbox: &mailbox,
        poll,
    });

    let next = polling(&mailbox, 25_000, Vec::new());
    settle().await;

    assert!(next.is_finished(), "the superseded poll didn't use it up");
}

#[tokio::test(start_paused = true)]
async fn an_answer_given_without_a_wait_counts_as_listening_and_carries_the_change() {
    let mailbox = Arc::new(Mailbox::default());
    mailbox.confirming_changed();

    mailbox.heard();

    let next = polling(&mailbox, 25_000, Vec::new());
    settle().await;
    assert!(!next.is_finished(), "the answer already carried the change");
    next.abort();
    settle().await;
    drop(post(&mailbox, "somebody listens"));
    assert_eq!(mailbox.pending(), 1);
}
