//! Sending the user's messages: checking them, holding them behind another
//! Machine's turn, preparing a turn for them, and recording them and handing
//! them to `claude`.

use std::path::PathBuf;
use std::sync::Arc;

use concierge_core::Task;
use concierge_event::{Author, Event, TaskActivity, TaskEvent};
use concierge_protocol::{Failure, FailureKind};
use ensemblr_harness::Session;

use super::filing::Titling;
use super::held::unsent_notice;
use super::{Actor, Conversation, Slot};
use crate::admission::Admitted;
use crate::files::mentioned;
use crate::registry::Shared;
use crate::sync::files;
use crate::task::{Reply, Sent, attachments as task_attachments, record};

/// A message on its way to `claude`.
#[derive(Debug)]
pub(super) struct Outgoing {
    /// What it says.
    pub(super) text: String,
    /// Its Attachments, already copied into the Scratch.
    pub(super) attachments: Vec<PathBuf>,
    /// It goes although the Task has Folders this Machine hasn't mapped
    /// (ADR 0076).
    pub(super) without_unmapped: bool,
    /// Where its answer goes. A message that waited for another Machine's
    /// turn has none: it was answered when it was held.
    pub(super) reply: Option<Reply<Sent>>,
    /// Keeps a restart that waits for idle Tasks from stopping between the
    /// message coming in and its Task working (ADR 0025).
    pub(super) admitted: Option<Arc<Admitted>>,
    /// An Ensemblr agent wrote it to the Bridge Task (ADR 0124).
    from_ensemblr: bool,
}

impl Outgoing {
    /// Whether a client already received the held acknowledgement for this message.
    pub(super) const fn acknowledged(&self) -> bool {
        self.reply.is_none()
    }

    /// A message a client sent.
    pub(super) fn new(
        text: String,
        attachments: Vec<PathBuf>,
        without_unmapped: bool,
        reply: Reply<Sent>,
    ) -> Self {
        Self {
            text,
            attachments,
            without_unmapped,
            reply: Some(reply),
            admitted: None,
            from_ensemblr: false,
        }
    }

    /// A message that waited for another Machine's turn and goes again.
    pub(super) const fn waited(
        text: String,
        attachments: Vec<PathBuf>,
        without_unmapped: bool,
    ) -> Self {
        Self {
            text,
            attachments,
            without_unmapped,
            reply: None,
            admitted: None,
            from_ensemblr: false,
        }
    }

    /// A message from an Ensemblr agent, `text` with its header. One that
    /// waited has no `reply`: Ensemblr was answered when it was held.
    pub(super) fn from_ensemblr(text: String, reply: Option<Reply<Sent>>) -> Self {
        Self {
            text,
            attachments: Vec::new(),
            without_unmapped: false,
            reply,
            admitted: None,
            from_ensemblr: true,
        }
    }
}

impl Actor {
    /// Sends the user's message. It is recorded and written to `claude`, or
    /// held behind another Machine's turn, or refused, and its Attachments
    /// are removed if it isn't sent. A message that starts a turn waits for
    /// the turn to be prepared, off the actor's loop, and is answered then.
    pub(super) async fn send(&mut self, mut message: Outgoing) {
        if let Err(failure) = self.admit(&mut message) {
            self.respond(message, Err(failure)).await;
            return;
        }
        // Messages written before this one wait for another Machine's turn
        // (ADR 0077). This one goes behind them, and they all go once it
        // ends.
        if !self.held_remote.is_empty() {
            self.hold_behind(message);
            return;
        }
        // Another message is preparing the turn: this one goes with it.
        if let Some(preparing) = &mut self.preparing {
            preparing.add(message);
            return;
        }
        // A `claude` that ended and nothing noticed yet fails the turn it
        // was on now, before this message starts the next one. What it
        // said before it ended reaches history first.
        if let Slot::Running(session) = &mut self.session
            && session.has_exited()
        {
            self.drain_exited().await;
        }
        // A message that starts a turn claims it before anything is
        // recorded; one written during a turn goes to `claude` as it is.
        if !self.has_turn() {
            if let Err(failure) = refuse_unmapped(&self.shared, &self.task, &message).await {
                self.respond(message, Err(failure)).await;
                return;
            }
            let thing = concierge_store::Thing::Task(self.task.id());
            if crate::sync::session_for(&self.shared, &thing).is_some() {
                self.prepare_turn(message);
                return;
            }
        }
        let result = self.start_message(&message).await.map(|()| Sent::Done);
        self.respond(message, result).await;
    }

    /// Checks the message and lets it in: the Task isn't archived, it says
    /// something, and the daemon still takes work. `message` holds admission
    /// until the Task works so an idle restart cannot overtake it (ADR 0025).
    pub(super) fn admit(&self, message: &mut Outgoing) -> Result<(), Failure> {
        self.refuse_closed()?;
        self.refuse_missing_harness()?;
        message.text = message.text.trim().to_owned();
        if message.text.is_empty() && message.attachments.is_empty() {
            return Err(Failure::new(
                FailureKind::InvalidRequest,
                "A message can't be empty.",
            ));
        }
        if message.admitted.is_none() {
            message.admitted = Some(Arc::new(self.shared.admit()?));
        }
        Ok(())
    }

    /// Refuses work in a Task that is archived, or that the user was
    /// removed from.
    pub(super) fn refuse_closed(&self) -> Result<(), Failure> {
        if self.archived {
            return Err(archived());
        }
        self.refuse_removed()
    }

    /// Records `message` and hands it to `claude`, starting one if none
    /// runs. The turn it starts is claimed.
    ///
    /// What this `claude` starts with may have changed since it started, or
    /// it may be on another model than the Task's; the next one starts
    /// right, though a turn still running keeps what it has. A token
    /// Ensemblr rejected while the message was recorded gets no new turn
    /// either. The first line titles the Task until Claude Code's own title
    /// for it arrives (ADR 0028).
    ///
    /// Written while a stopped run is still ending, or while Subagents are
    /// still stopping, the message would end with that run or with the
    /// `claude` stopped for not ending it, so it is held until then.
    ///
    /// # Errors
    ///
    /// Returns what recording the message fails with.
    pub(super) async fn start_message(&mut self, message: &Outgoing) -> Result<(), Failure> {
        let text = message.text.clone();
        let attachments = message.attachments.as_slice();
        self.ensemblr_lease_expired();
        if self.stale.any() && !self.is_working() {
            self.stop_session().await;
        }
        let task = self.task.id();
        let mentions = mentioned(&self.shared, task, &text).await;
        let mut events: Vec<Event> = vec![
            TaskActivity::Message {
                task,
                author: Author::User,
                text: text.clone(),
                attachments: attachments.to_vec(),
                mentions,
                subagent: None,
            }
            .into(),
        ];
        let wants_title = self.title.is_none() && matches!(self.titling, Titling::Settled);
        let description = wants_title
            .then(|| super::commands::describe_first(&text, attachments))
            .filter(|description| !description.is_empty());
        if let Some(title) = description.as_deref().and_then(record::title_from) {
            events.push(TaskEvent::Renamed { task, title }.into());
        }
        self.record(events).await?;
        self.conversation_reached(Conversation::Started);
        if let Some(description) = description {
            self.titling = Titling::Wanted(description);
        }

        self.ensemblr_lease_expired();
        if self.stale.any() && !self.is_working() {
            self.stop_session().await;
        }
        self.outputs.begin().await;
        let text = task_attachments::message_for_claude(&text, attachments);
        if self.turn.stop_by.is_some()
            || self.subagents.stop_by.is_some()
            || self.stop_hold.winding_down()
        {
            self.turn.held.push(text);
            self.settle_status();
            return Ok(());
        }
        self.deliver(text).await;
        self.settle_status();
        if matches!(self.session, Slot::Stopped) {
            self.start_session().await;
        }
        Ok(())
    }

    /// Answers the client that sent `message`. A message that isn't sent
    /// removes its Attachments, and one that waited and can't be sent now
    /// says so in the Task's history, since nobody is waiting for its
    /// answer.
    pub(super) async fn respond(&mut self, message: Outgoing, result: Result<Sent, Failure>) {
        let Outgoing {
            text,
            attachments,
            reply,
            from_ensemblr,
            ..
        } = message;
        if let Err(failure) = &result {
            task_attachments::remove(&attachments).await;
            if reply.is_none() {
                let notice = if from_ensemblr {
                    super::bridge::unsent_notice(&text, &failure.message)
                } else {
                    unsent_notice(&text, attachments.len(), &failure.message)
                };
                self.notice(notice).await;
            }
        }
        if let Some(reply) = reply {
            // The client may have hung up before its answer.
            let _gone = reply.send(result);
        }
    }
}

/// Refuses a message that starts a turn while `task` has Folders this
/// Machine hasn't mapped, unless it says to go without them.
pub(super) async fn refuse_unmapped(
    shared: &Shared,
    task: &Task,
    message: &Outgoing,
) -> Result<(), Failure> {
    let unmapped = files::unmapped_folders(shared, task).await?;
    if unmapped.is_empty() || message.without_unmapped {
        return Ok(());
    }
    Err(super::remote::unmapped_refusal(&unmapped))
}

/// What a message to an archived Task is refused with.
pub(super) fn archived() -> Failure {
    Failure::new(
        FailureKind::Archived,
        "This Task is archived. Unarchive it to send it a message.",
    )
}
