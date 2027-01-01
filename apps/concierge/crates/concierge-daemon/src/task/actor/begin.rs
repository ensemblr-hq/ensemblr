//! Preparing the turn a message starts (ADR 0077).
//!
//! Before a turn starts on a signed-in Machine, it catches up with the
//! Account: a sync round, the Task read again, its Scratch and transcript
//! brought down. Then it claims the turn on the Sync server. All of that
//! waits for the network, so it runs off the actor's loop, and the Task goes
//! on answering Subscribe, Interrupt and Stop meanwhile. A message written
//! while it runs goes with it, in order; an Interrupt or a Stop cancels it
//! and drops the messages with their Attachments.
//!
//! The whole of it is bounded: a server that doesn't answer turns the turn
//! into one that runs without a lease, with a notice if its files couldn't be
//! brought down (ADR 0077, offline).

use std::future::pending;
use std::mem;
use std::sync::Arc;
use std::time::Duration;

use concierge_core::Task;
use concierge_protocol::{Failure, FailureKind};
use tokio::sync::oneshot;
use tokio::task::JoinHandle;
use tokio::time::timeout;

use super::lease::{Parking, acquire};
use super::remote::{Reload, read_task};
use super::sending::{Outgoing, refuse_unmapped};
use super::{Actor, Initial};
use crate::registry::Shared;
use crate::sync::files;
use crate::sync::turns::{Claim, Lost};
use crate::task::Sent;

/// How long a turn waits for a sync round before it goes on without one.
const CATCH_UP_PATIENCE: Duration = Duration::from_secs(10);

/// How long bringing the Task up to date takes before the turn goes on with
/// the files this Machine has: the round it waits for, the Task read again
/// and the files brought down. The claim that follows has its own five
/// seconds, so the whole preparation takes about twenty at the most.
const FILES_PATIENCE: Duration = Duration::from_secs(15);

/// What the Task says when its files didn't come down in time.
const FILES_TOO_SLOW: &str = "The Task's files couldn't be brought down from the Sync server in \
    time, so this turn runs with the files this Machine has.";

/// A turn that is being prepared for the messages that wait for it.
#[derive(Debug)]
pub(super) struct Preparing {
    receiver: oneshot::Receiver<Prepared>,
    task: JoinHandle<()>,
    /// The messages that start the turn, oldest first.
    messages: Vec<Outgoing>,
}

impl Preparing {
    /// Whether an already acknowledged message is still waiting for this turn's lease.
    pub(super) fn has_acknowledged_message(&self) -> bool {
        self.messages.iter().any(Outgoing::acknowledged)
    }

    /// Adds a message written while the turn is prepared. It goes behind the
    /// others.
    pub(super) fn add(&mut self, message: Outgoing) {
        self.messages.push(message);
    }
}

impl Drop for Preparing {
    /// A preparation nobody waits for any more ends here.
    fn drop(&mut self) {
        self.task.abort();
    }
}

/// What preparing a turn came to.
#[derive(Debug)]
pub(super) struct Prepared {
    /// Whether the Task was read again after the round. The actor reads it
    /// once more before the turn starts: a change made while this ran, such
    /// as a lower Access level, must not give way to the copy read here.
    caught_up: bool,
    /// What the Task's history says before the message.
    notices: Vec<String>,
    /// How claiming the turn ended, or why the turn can't start.
    outcome: Result<Claim, Failure>,
}

impl Prepared {
    /// What a preparation whose task ended without an answer comes to.
    fn abandoned() -> Self {
        Self {
            caught_up: false,
            notices: Vec::new(),
            outcome: Err(Failure::new(
                FailureKind::Internal,
                "Preparing the turn was abandoned. Send the message again.",
            )),
        }
    }
}

/// What the preparation of a turn says next. Cancel safe, so the actor can
/// wait on it beside its commands.
pub(super) async fn next_prepared(preparing: &mut Option<Preparing>) -> Prepared {
    match preparing {
        Some(preparing) => (&mut preparing.receiver)
            .await
            .unwrap_or_else(|_| Prepared::abandoned()),
        None => pending().await,
    }
}

/// Catches `task` up with the Account and claims its turn.
async fn prepare(
    shared: &Arc<Shared>,
    task: Task,
    run: bool,
    (parking, epoch, lost): (&Parking, u64, Lost),
) -> Prepared {
    let id = task.id();
    let mut fresh: Option<Initial> = None;
    let mut notices = Vec::new();
    let brought_down = timeout(FILES_PATIENCE, async {
        // A Run's first turn is made here, moments ago: there is nothing to
        // catch up with.
        if !run {
            if let Some(session) =
                crate::sync::session_for(shared, &concierge_store::Thing::Task(id))
            {
                shared
                    .sync
                    .catch_up(session.account, CATCH_UP_PATIENCE)
                    .await;
            }
            fresh = read_task(shared, id).await;
        }
        let task = fresh.as_ref().map_or(&task, |fresh| &fresh.task);
        files::prepare_turn(shared, task).await
    })
    .await;
    match brought_down {
        Ok(Ok(Some(sentence))) => notices.push(sentence),
        Ok(Ok(None)) => {}
        Ok(Err(sentence)) => {
            return Prepared {
                caught_up: fresh.is_some(),
                notices,
                outcome: Err(Failure::new(FailureKind::Internal, sentence)),
            };
        }
        Err(_) => {
            tracing::warn!(task = %id, "bringing the Task's files down took too long; the turn goes on without them");
            notices.push(FILES_TOO_SLOW.to_owned());
        }
    }
    let claim = acquire(shared, parking, id, epoch, lost).await;
    Prepared {
        caught_up: fresh.is_some(),
        notices,
        outcome: Ok(claim),
    }
}

impl Actor {
    /// Starts preparing the turn `message` starts, in the background.
    /// [`Actor::prepared`] takes it from there.
    pub(super) fn prepare_turn(&mut self, message: Outgoing) {
        let epoch = self.new_epoch();
        let lost = self.lost_handler(epoch);
        let shared = Arc::clone(&self.shared);
        let parking = Arc::clone(&self.parking);
        let task = self.task.clone();
        let run = self.run.is_some();
        let (sender, receiver) = oneshot::channel();
        let work = tokio::spawn(async move {
            let prepared = prepare(&shared, task, run, (&parking, epoch, lost)).await;
            // If the actor stopped waiting, the lease it holds is dropped
            // with the answer, and the server lets it go in time.
            let _gone = sender.send(prepared);
        });
        self.preparing = Some(Preparing {
            receiver,
            task: work,
            messages: vec![message],
        });
    }

    /// The turn is ready to start: the Task is up to date and the claim
    /// ended. Another Machine running the turn holds the messages; otherwise
    /// the first starts the turn, here, and the rest go behind it. A turn
    /// that didn't start leaves the Task free, so how agents ended meanwhile
    /// goes to the Task's agent, and the replies from Ensemblr held go next.
    ///
    /// A preparation cancelled meanwhile only lets go the lease it took, so
    /// it isn't left to run out. The turn is refused when the Task was
    /// archived or the user removed while it was prepared, or when catching up
    /// brought a Folder this Machine has no place for (ADR 0076).
    pub(super) async fn prepared(&mut self, prepared: Prepared) {
        let Some(mut preparing) = self.preparing.take() else {
            if let Ok(Claim::Granted { lease, .. }) = prepared.outcome {
                tokio::spawn(async move { lease.release().await });
            }
            return;
        };
        let messages = mem::take(&mut preparing.messages);
        drop(preparing);
        if prepared.caught_up
            && let Some(fresh) = read_task(&self.shared, self.task.id()).await
        {
            self.take_fresh(fresh, Reload::default()).await;
        }
        let refused = match (self.refuse_closed(), messages.first()) {
            (Ok(()), Some(first)) => refuse_unmapped(&self.shared, &self.task, first).await,
            (closed, _) => closed,
        };
        if let Err(failure) = refused {
            if let Ok(Claim::Granted { lease, .. }) = prepared.outcome {
                tokio::spawn(async move { lease.release().await });
            }
            self.not_started(messages, failure).await;
            self.freed().await;
            return;
        }
        match prepared.outcome {
            Err(failure) => self.not_started(messages, failure).await,
            Ok(Claim::Taken { holder }) => {
                for message in messages {
                    self.hold(message, holder.name.clone());
                }
            }
            Ok(claim) => self.started_here(messages, claim, prepared.notices).await,
        }
        self.freed().await;
    }

    /// The preparation of a turn is over: what waited for it goes on. How agents
    /// ended is handed over only if the Task is at work for it, and so holds the
    /// turn's lease. What is kept for the user's next message waits for a turn
    /// that starts here: another Machine may have this one.
    async fn freed(&mut self) {
        if self.agents.owes_answers() {
            self.hand_over().await;
        }
        self.refresh_held_work();
        self.ensemblr_free();
    }

    /// The turn can't start: the first message fails, and the ones written
    /// behind it each try for a turn of their own.
    async fn not_started(&mut self, messages: Vec<Outgoing>, failure: Failure) {
        let mut messages = messages.into_iter();
        if let Some(first) = messages.next() {
            self.respond(first, Err(failure)).await;
        }
        for message in messages {
            self.send(message).await;
        }
    }

    /// Starts the turn here, under the lease the claim granted if it did.
    async fn started_here(
        &mut self,
        messages: Vec<Outgoing>,
        claim: Claim,
        mut notices: Vec<String>,
    ) {
        if let Claim::Granted { lease, cut_off } = claim {
            self.lease = Some(lease);
            if let Some(machine) = cut_off {
                notices.push(format!(
                    "The turn on {machine} was cut off: it stopped answering."
                ));
            }
        }
        for notice in notices {
            self.notice(notice).await;
        }
        let mut messages = messages.into_iter();
        if let Some(mut first) = messages.next() {
            let result = self.start_message(&mut first).await.map(|()| Sent::Done);
            self.respond(first, result).await;
        }
        for message in messages {
            self.send(message).await;
        }
    }

    /// Ends the preparation of a turn, if one runs: its messages fail with
    /// `failure` and their Attachments are removed. A lease the preparation
    /// had already taken is let go, not left to run out.
    pub(super) async fn cancel_preparing(&mut self, failure: Failure) {
        let Some(mut preparing) = self.preparing.take() else {
            return;
        };
        preparing.task.abort();
        if let Ok(Prepared {
            outcome: Ok(Claim::Granted { lease, .. }),
            ..
        }) = preparing.receiver.try_recv()
        {
            tokio::spawn(async move { lease.release().await });
        }
        for message in mem::take(&mut preparing.messages) {
            self.respond(message, Err(failure.clone())).await;
        }
        self.refresh_held_work();
        self.ensemblr_free();
    }
}

#[cfg(test)]
impl Actor {
    /// Makes the actor busy preparing a turn that never gets ready.
    pub(super) fn prepare_nothing(&mut self) {
        let (_unused, receiver) = oneshot::channel();
        self.preparing = Some(Preparing {
            receiver,
            task: tokio::spawn(async {}),
            messages: Vec::new(),
        });
    }

    /// The preparation ends without a turn.
    pub(super) async fn fail_preparing(&mut self) {
        let failure = Failure::new(FailureKind::Internal, "claim failed");
        self.prepared(Prepared {
            caught_up: false,
            notices: Vec::new(),
            outcome: Err(failure),
        })
        .await;
    }
}

#[cfg(test)]
mod tests {
    use concierge_event::{Author, Event, TaskActivity};
    use tokio::sync::mpsc::UnboundedReceiver;
    use tokio::sync::oneshot;

    use super::super::held::tests::waiting_actor_with_commands;
    use super::{Actor, Prepared, Preparing};
    use crate::task::Command;

    /// Makes `actor` busy preparing a turn and has Ensemblr's agents send
    /// `texts` meanwhile: the actor holds each one.
    async fn hold_while_preparing(actor: &mut Actor, texts: &[&str]) {
        actor.prepare_nothing();
        for text in texts {
            actor
                .shared
                .ensemblr
                .messages
                .accept(
                    &uuid::Uuid::now_v7().to_string(),
                    actor.task.id(),
                    (*text).to_owned(),
                )
                .await
                .unwrap()
                .unwrap();
        }
        assert_eq!(
            actor
                .shared
                .ensemblr
                .messages
                .waiting(actor.task.id())
                .len(),
            texts.len()
        );
    }

    /// Runs what the actor asked itself to do, as its loop would, for a few
    /// rounds, and returns how many held replies it released.
    async fn run_queued_releases(
        actor: &mut Actor,
        received: &mut UnboundedReceiver<Command>,
    ) -> usize {
        let mut released = 0;
        for _ in 0..10 {
            while let Ok(command) = received.try_recv() {
                if matches!(command, Command::ReleaseBridge) {
                    released += 1;
                    actor.release_bridge().await;
                }
            }
        }
        released
    }

    /// The text of every message the Task's history holds as the user's,
    /// oldest first: what was delivered, never a notice about a failure.
    ///
    /// # Arguments
    /// `actor` is the Task's actor.
    ///
    /// # Returns
    /// The texts of its `TaskActivity::Message` events with `Author::User`.
    fn user_messages(actor: &Actor) -> Vec<String> {
        let task = actor.task.id();
        let page = actor
            .shared
            .store
            .read_now(|reader| reader.history(task, None, 100))
            .unwrap();
        page.entries
            .iter()
            .rev()
            .filter_map(|recorded| match &recorded.event {
                Event::Activity(TaskActivity::Message {
                    author: Author::User,
                    text,
                    ..
                }) => Some(text.clone()),
                _ => None,
            })
            .collect()
    }

    #[tokio::test]
    async fn a_turn_taken_by_another_machine_keeps_the_message_on_disk() {
        let (_folder, mut actor, _sender, _received) = waiting_actor_with_commands().await;
        let task = actor.task.id();
        actor
            .shared
            .ensemblr
            .messages
            .accept("remote-take", task, "keep identity".into())
            .await
            .unwrap()
            .unwrap();
        let (id, text) = actor.shared.ensemblr.messages.next(task).unwrap();
        let (_sender, receiver) = oneshot::channel();
        actor.preparing = Some(Preparing {
            receiver,
            task: tokio::spawn(async {}),
            messages: vec![super::super::sending::Outgoing::from_ensemblr(id, text)],
        });
        actor
            .prepared(Prepared {
                caught_up: false,
                notices: Vec::new(),
                outcome: Ok(crate::sync::turns::Claim::Taken {
                    holder: crate::sync::turns::Holder {
                        machine: concierge_core::MachineId::from_uuid(uuid::Uuid::now_v7()),
                        name: "Laptop".into(),
                        email: None,
                    },
                }),
            })
            .await;
        let restored = crate::ensemblr::messages::Messages::load(&actor.shared.store);
        assert_eq!(
            restored.next(task),
            Some(("remote-take".into(), "keep identity".into()))
        );
        assert_eq!(user_messages(&actor), Vec::<String>::new());
        assert_eq!(actor.held_messages().len(), 1);
        actor.release_held().await;
        assert_eq!(user_messages(&actor), ["keep identity"]);
        assert_eq!(
            crate::ensemblr::messages::Messages::load(&actor.shared.store).next(task),
            None
        );
    }

    #[tokio::test]
    async fn daemon_shutdown_preserves_preparing_and_remote_bridge_messages_without_notices() {
        for remote in [false, true] {
            let (_folder, mut actor, _sender, _received) = waiting_actor_with_commands().await;
            let task = actor.task.id();
            actor
                .shared
                .ensemblr
                .messages
                .accept("shutdown", task, "keep me".into())
                .await
                .unwrap()
                .unwrap();
            let (id, text) = actor.shared.ensemblr.messages.next(task).unwrap();
            let message = super::super::sending::Outgoing::from_ensemblr(id, text);
            if remote {
                actor.hold(message, "Laptop".into());
            } else {
                let (_sender, receiver) = oneshot::channel();
                actor.preparing = Some(Preparing {
                    receiver,
                    task: tokio::spawn(async {}),
                    messages: vec![message],
                });
            }
            actor.shared.updates.worker.stop();
            actor.cancel_preparing(crate::task::stopped()).await;
            actor.drop_held().await;
            let restored = crate::ensemblr::messages::Messages::load(&actor.shared.store);
            assert_eq!(
                restored.next(task),
                Some(("shutdown".into(), "keep me".into()))
            );
            let page = actor
                .shared
                .store
                .read_now(|reader| reader.history(task, None, 100))
                .unwrap();
            assert!(!page.entries.iter().any(|entry| matches!(
                entry.event,
                Event::Activity(TaskActivity::Notice { .. } | TaskActivity::Message { .. })
            )));
        }
    }

    #[tokio::test]
    async fn a_failed_preparation_still_sends_every_held_bridge_reply_to_a_free_task() {
        let (_folder, mut actor, _sender, mut received) = waiting_actor_with_commands().await;
        hold_while_preparing(&mut actor, &["first reply", "second reply"]).await;

        actor.fail_preparing().await;
        let released = run_queued_releases(&mut actor, &mut received).await;

        assert_eq!(released, 2);
        assert_eq!(
            actor.shared.ensemblr.messages.waiting(actor.task.id()),
            Vec::<String>::new()
        );
        assert_eq!(user_messages(&actor), ["first reply", "second reply"]);
    }

    #[tokio::test]
    async fn a_held_bridge_reply_that_cannot_be_sent_does_not_strand_the_next() {
        let (_folder, mut actor, _sender, mut received) = waiting_actor_with_commands().await;
        hold_while_preparing(&mut actor, &["one", "two", "three"]).await;
        actor.preparing = None;
        actor.archived = true;
        actor.ensemblr_free();

        let released = run_queued_releases(&mut actor, &mut received).await;

        assert_eq!(released, 3);
        assert_eq!(
            actor.shared.ensemblr.messages.waiting(actor.task.id()),
            Vec::<String>::new()
        );
    }
}
