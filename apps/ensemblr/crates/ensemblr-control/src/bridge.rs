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
//! The poster holds a [`Posted`]: it learns what Concierge said from
//! [`Mailbox::acknowledge`], or gives up after [`ACK_TIMEOUT_MS`] and
//! withdraws it (ADR 0307). One that nobody holds goes once that time passes.
//! A newer poll ends an open one, which answers no messages. Nothing here
//! polls: a waiting poll sleeps on the [`Notify`] until a message, a newer
//! poll or a change of the confirming Tasks wakes it, or its wait runs out.

use std::collections::{HashMap, VecDeque};
use std::mem;
use std::pin::pin;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use ensemblr_bridge::ops::{
    ACK_TIMEOUT_MS, Ack, ConciergeMessage, GRACE_MS, PENDING_MAX, TAKE_MAX, Taken,
};
use tokio::sync::{Notify, oneshot};
use tokio::time::Instant;

/// What a sender is told when Concierge said it couldn't deliver a message
/// and gave no reason.
const NOT_DELIVERED: &str = "Concierge couldn't deliver the message";

/// What Concierge said became of a posted message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// Its Concierge Task took it: sent it, or holds it until it is free.
    Delivered,
    /// Concierge refused it, and why, as the sender is told.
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

/// A message in the mailbox, as whoever posted it holds it. Dropping it
/// leaves the message there for a poll to take until its deadline.
#[derive(Debug)]
pub struct Posted<'a> {
    mailbox: &'a Mailbox,
    id: String,
    answered: oneshot::Receiver<Outcome>,
}

impl Posted<'_> {
    /// Waits up to [`ACK_TIMEOUT_MS`] for Concierge's acknowledgement.
    ///
    /// Returns what it said, or `None` when nothing came in time; the message
    /// then stays until [`Self::withdraw`].
    pub async fn answer(&mut self) -> Option<Outcome> {
        let wait = Duration::from_millis(ACK_TIMEOUT_MS);
        tokio::time::timeout(wait, &mut self.answered)
            .await
            .ok()?
            .ok()
    }

    /// Gives up on the message.
    ///
    /// Returns the answer that came at the last moment, or `None` after
    /// forgetting the message, whose later acknowledgement is then unknown.
    #[must_use]
    pub fn withdraw(mut self) -> Option<Outcome> {
        let mut inner = self.mailbox.lock();
        let answered = self.answered.try_recv().ok();
        if answered.is_none() {
            inner.remove(&self.id);
        }
        answered
    }
}

/// The mailbox of one daemon run.
#[derive(Debug, Default)]
pub struct Mailbox {
    inner: Mutex<Inner>,
    /// Wakes the open poll: a message came, the confirming Tasks changed, or
    /// a newer poll took over.
    wake: Notify,
    /// How often a waiting poll was woken, for the bench: an idle poll is
    /// never woken.
    wakeups: AtomicU64,
}

#[derive(Debug, Default)]
struct Inner {
    /// The messages no poll has taken yet, oldest first.
    pending: VecDeque<ConciergeMessage>,
    /// The last batch handed over but not yet acknowledged, oldest first.
    in_flight: VecDeque<ConciergeMessage>,
    /// Each message's acknowledgement deadline and its sender, who may
    /// have stopped waiting.
    waiting: HashMap<String, (Instant, oneshot::Sender<Outcome>)>,
    /// Whether the confirming Tasks changed since an answer carried them.
    confirming_changed: bool,
    /// The polls opened so far; the open one's number, if one is.
    polls: u64,
    open: Option<u64>,
    /// When the last poll ended.
    ended: Option<Instant>,
}

impl Mailbox {
    /// Queues `message` under its own id and wakes the open poll.
    ///
    /// Returns the handle its poster waits or withdraws with.
    ///
    /// # Errors
    ///
    /// [`Refused::NotListening`] or [`Refused::Full`]; nothing is kept.
    pub fn post(&self, message: ConciergeMessage) -> Result<Posted<'_>, Refused> {
        let mut inner = self.lock();
        let now = Instant::now();
        if !inner.listening(now) {
            return Err(Refused::NotListening);
        }
        inner.expire(now);
        if inner.pending.len() + inner.in_flight.len() >= PENDING_MAX {
            return Err(Refused::Full);
        }
        let id = message.id.clone();
        let (answer, answered) = oneshot::channel();
        let deadline = now + Duration::from_millis(ACK_TIMEOUT_MS);
        inner.waiting.insert(id.clone(), (deadline, answer));
        inner.pending.push_back(message);
        drop(inner);
        self.wake.notify_waiters();
        Ok(Posted {
            mailbox: self,
            id,
            answered,
        })
    }

    /// Takes `ack`'s message out and tells its sender what became of it.
    ///
    /// Returns whether the mailbox still had it; `false` for one it never
    /// held, withdrew or expired.
    pub fn acknowledge(&self, ack: &Ack) -> bool {
        let mut inner = self.lock();
        let Some(answer) = inner.remove(&ack.id) else {
            return false;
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
        true
    }

    /// Waits up to `wait` for something to hand over and takes at most
    /// [`TAKE_MAX`] messages; an unacknowledged prior batch is returned
    /// first. Dropping the future (Concierge hung up) ends the poll and
    /// leaves every message outstanding.
    ///
    /// Returns no message when the wait runs out, a newer poll takes over or
    /// the confirming Tasks changed. The caller fills `confirming_tasks`.
    pub async fn take(&self, wait: Duration) -> Taken {
        let deadline = Instant::now() + wait;
        let poll = self.open();
        let _open = Open {
            mailbox: self,
            poll,
        };
        loop {
            let mut woken = pin!(self.wake.notified());
            woken.as_mut().enable();
            if let Some(taken) = self.ready(poll) {
                return taken;
            }
            tokio::select! {
                () = woken => {
                    self.wakeups.fetch_add(1, Ordering::Relaxed);
                }
                () = tokio::time::sleep_until(deadline) => return Taken::default(),
            }
        }
    }

    /// What the poll numbered `poll` answers now, or `None` when it has to
    /// wait. A poll another one replaced answers nothing and uses nothing up.
    fn ready(&self, poll: u64) -> Option<Taken> {
        let mut inner = self.lock();
        inner.expire(Instant::now());
        if inner.open != Some(poll) {
            return Some(Taken::default());
        }
        let messages = inner.hand_over();
        let changed = mem::take(&mut inner.confirming_changed);
        (!messages.is_empty() || changed).then(|| Taken {
            messages,
            confirming_tasks: Vec::new(),
        })
    }

    /// A poll the daemon answered without waiting: it ends an open one, counts
    /// for listening, and its answer carries the confirming Tasks.
    pub fn heard(&self) {
        let poll = self.open();
        drop(Open {
            mailbox: self,
            poll,
        });
        self.lock().confirming_changed = false;
    }

    /// The Tasks Ensemblr asks the user about changed: the open poll, or else
    /// the next one, answers at once.
    pub fn confirming_changed(&self) {
        self.lock().confirming_changed = true;
        self.wake.notify_waiters();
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

    /// Opens a poll, which ends any open one.
    /// Returns the new poll's number.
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

    /// The mailbox's state, also after a panic elsewhere poisoned its lock.
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Inner {
    /// Removes the message `id` from wherever it waits.
    ///
    /// Returns its sender's channel, or `None` for an id it doesn't hold.
    fn remove(&mut self, id: &str) -> Option<oneshot::Sender<Outcome>> {
        self.pending.retain(|message| message.id != id);
        self.in_flight.retain(|message| message.id != id);
        self.waiting.remove(id).map(|(_, answer)| answer)
    }

    /// Drops every message whose deadline passed by `now` and whose sender
    /// stopped waiting, taken or not (ADR 0126): it is never handed over
    /// late, and frees its place. A sender still waiting withdraws its own.
    fn expire(&mut self, now: Instant) {
        let Self {
            pending,
            in_flight,
            waiting,
            ..
        } = self;
        waiting.retain(|_, (deadline, answer)| *deadline > now || !answer.is_closed());
        pending.retain(|message| waiting.contains_key(&message.id));
        in_flight.retain(|message| waiting.contains_key(&message.id));
    }

    /// The unacknowledged batch, or else the next [`TAKE_MAX`] pending
    /// messages, which become it.
    fn hand_over(&mut self) -> Vec<ConciergeMessage> {
        if self.in_flight.is_empty() {
            let count = self.pending.len().min(TAKE_MAX);
            self.in_flight.extend(self.pending.drain(..count));
        }
        self.in_flight.iter().cloned().collect()
    }

    /// Whether a Concierge is listening at `now`.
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
    /// Notes when the poll ended, and that none is open if it was the newest.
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
