//! The Concierge Bridge's mailbox (phase 13, Builder A; ADR 0124): where
//! an agent's `message_concierge` waits for the Concierge daemon's long
//! poll, `takeConciergeMessages`, and the poll's acknowledgement comes back
//! to it. Pure but for tokio's clock and a [`Notify`]: the daemon holds one
//! for its run, and the tests run it on paused time.
//!
//! A Concierge is *listening* while a poll is open, and for
//! [`GRACE_MS`] after one ends, since its next poll is on its way. A
//! message posted while nobody listens is refused by this mailbox; the daemon
//! persists a notification instead (ADR 0252). Once
//! posted it waits, [`PENDING_MAX`] at most including handed-over but
//! unacknowledged messages. A poll receives at most [`TAKE_MAX`], oldest
//! first; an unacknowledged batch is redelivered before new pending messages.
//! Its sender learns what became of it from a later poll's acknowledgement, or that it failed after
//! [`ACK_TIMEOUT_MS`]. A newer poll ends an open one, which answers no
//! messages. Nothing here polls: a waiting poll sleeps on the [`Notify`]
//! until a message or a newer poll wakes it, or its wait runs out.

use std::collections::{HashMap, VecDeque};
use std::pin::pin;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use ensemblr_bridge::ops::{
    ACK_TIMEOUT_MS, Ack, ConciergeMessage, GRACE_MS, PENDING_MAX, Sender, TAKE_MAX,
    TakeConciergeMessages, Taken,
};
use tokio::sync::{Notify, oneshot};
use tokio::time::Instant;

/// What a sender is told when no acknowledgement came in time.
pub const NOT_CONFIRMED: &str = "Concierge didn't confirm it got the message";

/// What a sender is told when Concierge said it couldn't deliver a message
/// and gave no reason.
const NOT_DELIVERED: &str = "Concierge couldn't deliver the message";

/// What became of a posted message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// Its Concierge Task took it: sent it, or holds it until it is free.
    Delivered,
    /// It didn't reach the Task, and why, as the sender is told.
    Failed(String),
}

/// Why a message wasn't posted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refused {
    /// No Concierge is listening; the daemon persists a fallback notification (ADR 0252).
    NotListening,
    /// [`PENDING_MAX`] messages wait already: `denied-rate`.
    Full,
}

/// The mailbox of one daemon run.
#[derive(Debug)]
pub struct Mailbox {
    inner: Mutex<Inner>,
    /// Wakes the open poll: a message came, or a newer poll took over.
    wake: Notify,
    /// How often a waiting poll was woken, for the bench: an idle poll is
    /// never woken.
    wakeups: AtomicU64,
    /// What every message id of this run starts with, so an
    /// acknowledgement meant for another run matches nothing.
    run: u32,
}

#[derive(Debug, Default)]
struct Inner {
    /// The last message id handed out.
    last: u64,
    /// The messages no poll has taken yet, oldest first.
    pending: VecDeque<ConciergeMessage>,
    /// The last batch handed over but not yet acknowledged, oldest first.
    in_flight: VecDeque<ConciergeMessage>,
    /// Each message's acknowledgement deadline and its sender, who may
    /// have stopped waiting.
    waiting: HashMap<String, (Instant, oneshot::Sender<Outcome>)>,
    /// The polls opened so far; the open one's number, if one is.
    polls: u64,
    open: Option<u64>,
    /// When the last poll ended.
    ended: Option<Instant>,
}

impl Default for Mailbox {
    fn default() -> Self {
        let mut bytes = [0; 4];
        // A run without randomness still works; its ids are just guessable.
        let _random = getrandom::fill(&mut bytes);
        Self {
            inner: Mutex::default(),
            wake: Notify::new(),
            wakeups: AtomicU64::new(0),
            run: u32::from_le_bytes(bytes),
        }
    }
}

impl Mailbox {
    /// Whether a Concierge is listening now.
    #[must_use]
    pub fn listening(&self) -> bool {
        self.lock().listening(Instant::now())
    }

    /// Posts `message` from `sender` for `reason`, for the Concierge Task
    /// `task` names when its tree is one a Task started, and waits for what
    /// became of it: delivered, failed with Concierge's reason, or failed
    /// once [`ACK_TIMEOUT_MS`] passes. Dropping the future leaves a posted
    /// message in place until that timeout: a poll still takes it.
    ///
    /// # Errors
    ///
    /// [`Refused::NotListening`] or [`Refused::Full`]; nothing is kept.
    pub async fn deliver(
        &self,
        task: Option<String>,
        reason: String,
        message: String,
        sender: Sender,
    ) -> Result<Outcome, Refused> {
        let (id, answered) = self.post(task, reason, message, sender)?;
        let timeout = Duration::from_millis(ACK_TIMEOUT_MS);
        if let Ok(Ok(outcome)) = tokio::time::timeout(timeout, answered).await {
            return Ok(outcome);
        }
        // No answer in time, or the mailbox went: it failed, and goes.
        self.forget(&id);
        Ok(Outcome::Failed(NOT_CONFIRMED.to_owned()))
    }

    /// Applies `args`' acknowledgements, then waits up to its `waitMs` for
    /// messages and takes at most [`TAKE_MAX`]; an unacknowledged prior
    /// batch is returned first. None when the wait runs out or a newer poll
    /// takes over. Dropping the future (Concierge hung up) ends the poll and
    /// leaves every message outstanding.
    pub async fn take(&self, args: &TakeConciergeMessages) -> Taken {
        self.acknowledge(&args.acks);
        let deadline = Instant::now() + Duration::from_millis(u64::from(args.wait_ms()));
        let poll = self.open();
        let _open = Open {
            mailbox: self,
            poll,
        };
        loop {
            let mut woken = pin!(self.wake.notified());
            woken.as_mut().enable();
            {
                let mut inner = self.lock();
                inner.expire(Instant::now());
                if inner.open != Some(poll) {
                    return Taken::default();
                }
                if !inner.in_flight.is_empty() {
                    return Taken {
                        messages: inner.in_flight.iter().cloned().collect(),
                    };
                }
                if !inner.pending.is_empty() {
                    let count = inner.pending.len().min(TAKE_MAX);
                    let taken: Vec<_> = inner.pending.drain(..count).collect();
                    inner.in_flight.extend(taken);
                    return Taken {
                        messages: inner.in_flight.iter().cloned().collect(),
                    };
                }
            }
            tokio::select! {
                () = woken => {
                    self.wakeups.fetch_add(1, Ordering::Relaxed);
                }
                () = tokio::time::sleep_until(deadline) => return Taken::default(),
            }
        }
    }

    /// How often a waiting poll was woken in this run.
    #[must_use]
    pub fn wakeups(&self) -> u64 {
        self.wakeups.load(Ordering::Relaxed)
    }

    /// How many messages are pending or handed over but unacknowledged.
    #[must_use]
    pub fn pending(&self) -> usize {
        let mut inner = self.lock();
        inner.expire(Instant::now());
        inner.pending.len() + inner.in_flight.len()
    }

    /// Queues a message and wakes the open poll.
    fn post(
        &self,
        task: Option<String>,
        reason: String,
        message: String,
        sender: Sender,
    ) -> Result<(String, oneshot::Receiver<Outcome>), Refused> {
        let mut inner = self.lock();
        let now = Instant::now();
        if !inner.listening(now) {
            return Err(Refused::NotListening);
        }
        inner.expire(now);
        if inner.pending.len() + inner.in_flight.len() >= PENDING_MAX {
            return Err(Refused::Full);
        }
        inner.last += 1;
        let id = format!("{:08x}-{}", self.run, inner.last);
        let (answer, answered) = oneshot::channel();
        let deadline = now + Duration::from_millis(ACK_TIMEOUT_MS);
        inner.waiting.insert(id.clone(), (deadline, answer));
        inner.pending.push_back(ConciergeMessage {
            id: id.clone(),
            task,
            reason,
            message,
            sender,
        });
        drop(inner);
        self.wake.notify_waiters();
        Ok((id, answered))
    }

    /// `id` timed out: it goes, taken or not.
    fn forget(&self, id: &str) {
        let mut inner = self.lock();
        inner.pending.retain(|message| message.id != id);
        inner.in_flight.retain(|message| message.id != id);
        inner.waiting.remove(id);
    }

    /// Tells each acknowledged message's sender what became of it; an id
    /// this run doesn't know is passed over.
    fn acknowledge(&self, acks: &[Ack]) {
        let mut inner = self.lock();
        for ack in acks {
            let Some(at) = inner
                .in_flight
                .iter()
                .position(|message| message.id == ack.id)
            else {
                continue;
            };
            inner.in_flight.remove(at);
            let Some((_, answer)) = inner.waiting.remove(&ack.id) else {
                continue;
            };
            let outcome = if ack.delivered {
                Outcome::Delivered
            } else {
                Outcome::Failed(
                    ack.reason
                        .clone()
                        .unwrap_or_else(|| NOT_DELIVERED.to_owned()),
                )
            };
            // Its sender may have hung up; then nobody is told.
            let _told = answer.send(outcome);
        }
    }

    /// Opens a poll, which ends any open one.
    fn open(&self) -> u64 {
        let mut inner = self.lock();
        inner.polls += 1;
        let poll = inner.polls;
        let ended = inner.open.replace(poll).is_some();
        drop(inner);
        if ended {
            self.wake.notify_waiters();
        }
        poll
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Inner {
    /// Drops every message whose acknowledgement timeout passed, taken or
    /// not, though its sender stopped waiting (ADR 0126): it is never
    /// handed over late, and frees its place.
    fn expire(&mut self, now: Instant) {
        let Self {
            pending,
            in_flight,
            waiting,
            ..
        } = self;
        waiting.retain(|_, (deadline, _)| *deadline > now);
        pending.retain(|message| waiting.contains_key(&message.id));
        in_flight.retain(|message| waiting.contains_key(&message.id));
    }

    fn listening(&self, now: Instant) -> bool {
        let grace = Duration::from_millis(GRACE_MS);
        self.open.is_some()
            || self
                .ended
                .is_some_and(|ended| now.saturating_duration_since(ended) < grace)
    }
}

/// An open poll: when it ends, however it ends, the mailbox notes when.
struct Open<'a> {
    mailbox: &'a Mailbox,
    poll: u64,
}

impl Drop for Open<'_> {
    fn drop(&mut self) {
        let mut inner = self.mailbox.lock();
        if inner.open == Some(self.poll) {
            inner.open = None;
        }
        inner.ended = Some(Instant::now());
    }
}

#[cfg(test)]
mod tests;
