//! The messages written while another Machine runs the Task's turn, which
//! wait here, unrecorded, until it ends (ADR 0077).
//!
//! They live only in the daemon's memory. Stopping the Task, deleting it or
//! stopping the daemon drops them, and the Task's history says so.
//! An update counts a Task with ordinary remote messages,
//! as running work until delivery or a notice. Durable Bridge messages
//! survive daemon shutdown and do not hold updates open.

use std::mem;
use std::path::PathBuf;
use std::sync::Arc;

use concierge_protocol::{HeldMessage, Update};
use tokio::time::Instant;

use super::sending::Outgoing;
use super::{Actor, Command, HeldDelivery};
use crate::task::{Sent, attachments as task_attachments};
use ensemblr_update::daemon::Admitted;

/// How much of a message the notice about it quotes.
const QUOTED: usize = 40;

/// Text shown across queued rows, leaving room even after JSON escaping in a 16 MiB frame.
const DISPLAY_BYTES: usize = 1 << 20;

/// What the notices call a Machine the server hasn't named.
const ANOTHER_MACHINE: &str = "another Machine";

/// A message written while another Machine ran the Task's turn, which waits
/// here, unrecorded, until that turn ends (ADR 0077).
#[derive(Debug)]
pub(super) struct Held {
    text: String,
    /// Its Attachments, already copied into the Scratch.
    attachments: Vec<PathBuf>,
    without_unmapped: bool,
    ensemblr: Option<String>,
    /// The Machine whose turn it waits for.
    machine: String,
}

impl Held {
    /// A message that waits for the turn of `machine`. Its client is told
    /// it is held.
    pub(super) fn of(message: Outgoing, machine: String) -> Self {
        let Outgoing {
            text,
            attachments,
            without_unmapped,
            ensemblr,
            reply,
            ..
        } = message;
        if let Some(reply) = reply {
            let _gone = reply.send(Ok(Sent::Held));
        }
        Self {
            text,
            attachments,
            without_unmapped,
            ensemblr,
            machine,
        }
    }

    /// Restores this held message, including its durable Bridge identity.
    fn into_message(self) -> Outgoing {
        let mut message = Outgoing::waited(self.text, self.attachments, self.without_unmapped);
        message.ensemblr = self.ensemblr;
        message
    }
}

impl Actor {
    /// Projects waiting remote messages, then Bridge messages, into a shared 1 MiB
    /// display budget, retaining their order and complete Attachment paths.
    pub(super) fn held_messages(&self) -> Vec<HeldMessage> {
        let bridge = self.shared.ensemblr.messages.waiting(self.task.id());
        let texts = self
            .held_remote
            .iter()
            .filter(|held| held.ensemblr.is_none())
            .map(|held| (held.text.as_str(), held.attachments.as_slice()))
            .chain(bridge.iter().map(|text| (text.as_str(), [].as_slice())));
        let count = self
            .held_remote
            .iter()
            .filter(|held| held.ensemblr.is_none())
            .count()
            + bridge.len();
        let total: usize = texts.clone().map(|(text, _)| text.len()).sum();
        let mut budget = DISPLAY_BYTES;
        let mut remaining = total;
        texts
            .enumerate()
            .map(|(index, (text, attachments))| {
                let share = if remaining <= budget {
                    text.len()
                } else {
                    budget / (count - index)
                };
                let shown = display_text(text, share);
                budget = budget.saturating_sub(shown.len());
                remaining = remaining.saturating_sub(text.len());
                HeldMessage {
                    text: shown,
                    attachments: attachments.to_vec(),
                }
            })
            .collect()
    }

    /// Holds a message for the turn of `machine`.
    pub(super) fn hold(&mut self, message: Outgoing, machine: String) {
        if message.ensemblr.is_none() {
            self.shared.set_held_work(self.task.id(), true);
        }
        self.held_remote.push(Held::of(message, machine));
        self.held_changed();
        self.settle_status();
    }

    /// Holds a message behind the ones that already wait, and has the actor
    /// look again at whether any Machine still runs the turn.
    pub(super) fn hold_behind(&mut self, message: Outgoing) {
        let machine = self
            .held_remote
            .last()
            .map(|held| held.machine.clone())
            .or_else(|| self.shared.sync.remote_turn(self.task.id()))
            .unwrap_or_else(|| ANOTHER_MACHINE.to_owned());
        self.hold(message, machine);
        if let Some(me) = self.me.upgrade() {
            // The actor may have ended.
            let _gone = me.send(Command::TurnsChanged);
        }
    }

    /// Tells subscribers which messages wait for another Machine's turn, and
    /// sees to asking again for the turn while any do.
    pub(super) fn held_changed(&mut self) {
        if self.held_remote.is_empty() {
            self.held_retry = None;
        } else {
            let every = self.shared.sync.held_retry_every();
            self.held_retry
                .get_or_insert_with(|| Instant::now() + every);
        }
        let held = self.held_messages();
        self.broadcast(&Update::HeldChanged { held });
    }

    /// Sends the messages that waited, in the order they were written: the
    /// first starts a turn, which claims the lease again, and the rest are
    /// sent as messages written during it. If another Machine took the turn
    /// meanwhile, they wait again.
    pub(super) async fn release_held(&mut self) {
        let Some(admission) = self.admit_held() else {
            return;
        };
        let held = mem::take(&mut self.held_remote);
        self.held_changed();
        for message in held {
            let mut outgoing = message.into_message();
            outgoing.admitted = Some(Arc::clone(&admission));
            self.send(outgoing).await;
        }
        self.settle_status();
        self.refresh_held_work();
    }

    /// Reserves the delivery before anything is removed from a waiting queue.
    pub(super) fn admit_held(&mut self) -> Option<Arc<Admitted>> {
        if let Ok(admission) = self.shared.admit() {
            Some(Arc::new(admission))
        } else {
            if !self.shared.is_stopping() {
                self.held_delivery = HeldDelivery::WaitingForUpdate;
            }
            None
        }
    }

    /// Retries waiting remote and Bridge messages once an install releases admission.
    pub(super) async fn retry_after_update(&mut self) {
        if self.shared.updates.worker.snapshot().state
            == concierge_protocol::UpdateState::Installing
        {
            return;
        }
        self.held_delivery = HeldDelivery::Idle;
        self.turns_changed().await;
        self.held_changed();
        self.ensemblr_free();
    }

    /// The time to ask again for the turn the held messages wait for has
    /// come: the push that said it ended may have been missed. The first
    /// message claims the turn, and goes if it is free. When the server can't
    /// be reached it goes without a lease, as a turn does offline.
    pub(super) async fn retry_held(&mut self) {
        self.held_retry = None;
        if self.held_remote.is_empty() {
            return;
        }
        if self.is_working() || self.preparing.is_some() {
            // A turn runs here: it asks again when it ends.
            self.held_changed();
            return;
        }
        tracing::info!(task = %self.task.id(), messages = self.held_remote.len(), "asking again whether the turn the held messages wait for is over");
        self.release_held().await;
    }

    /// Drops the messages that wait, with their Attachments: the user
    /// stopped the Task, or the daemon stops. The Task's history says which
    /// messages were dropped, before subscribers hear the list is empty.
    pub(super) async fn drop_held(&mut self) {
        self.drop_held_bridge().await;
        let held = mem::take(&mut self.held_remote);
        if held.is_empty() {
            return;
        }
        let ordinary: Vec<Held> = held
            .into_iter()
            .filter(|message| message.ensemblr.is_none())
            .collect();
        if !ordinary.is_empty() {
            self.notice(dropped_notice(&ordinary)).await;
        }
        let held = ordinary;
        for message in &held {
            task_attachments::remove(&message.attachments).await;
        }
        self.held_changed();
        self.settle_status();
        self.refresh_held_work();
    }

    /// Drops the messages that wait without saying so: the Task is gone,
    /// and so is the history that would say it.
    pub(super) async fn discard_held(&mut self) {
        let held = mem::take(&mut self.held_remote);
        if held.is_empty() {
            return;
        }
        for message in &held {
            task_attachments::remove(&message.attachments).await;
        }
        self.held_changed();
        self.refresh_held_work();
    }

    /// Updates the count after a held delivery or its notice has settled.
    pub(super) fn refresh_held_work(&self) {
        let held = self
            .held_remote
            .iter()
            .any(|message| message.ensemblr.is_none())
            || self
                .preparing
                .as_ref()
                .is_some_and(super::begin::Preparing::has_acknowledged_message);
        self.shared.set_held_work(self.task.id(), held);
    }
}

/// Projects `text` into `budget` UTF-8 bytes, marking a cut with an ellipsis when it fits.
fn display_text(text: &str, budget: usize) -> String {
    if text.len() <= budget {
        return text.to_owned();
    }
    let suffix = if budget >= "…".len() { "…" } else { "" };
    let mut shown = text.to_owned();
    shown.truncate(text.floor_char_boundary(budget.saturating_sub(suffix.len())));
    shown.push_str(suffix);
    shown
}

/// What the Task's history says of messages that were dropped.
pub(super) fn dropped_notice(held: &[Held]) -> String {
    let quotes: Vec<String> = held
        .iter()
        .map(|message| quoted(&message.text, message.attachments.len()))
        .collect();
    let mut machines: Vec<&str> = held
        .iter()
        .map(|message| message.machine.as_str())
        .collect();
    machines.dedup();
    let machines = machines.join(" and ");
    if held.len() == 1 {
        format!(
            "A message written while {machines} ran the turn was dropped: {}.",
            quotes.join(", ")
        )
    } else {
        format!(
            "{} messages written while {machines} ran the turn were dropped: {}.",
            held.len(),
            quotes.join(", ")
        )
    }
}

/// What the Task's history says of a message that waited and couldn't be
/// sent, for `reason`.
pub(super) fn unsent_notice(text: &str, attachments: usize, reason: &str) -> String {
    format!(
        "A message written while another Machine ran the turn wasn't sent: {reason} It said \
         {}.",
        quoted(text, attachments)
    )
}

/// The start of a message, for a notice about it.
pub(super) fn quoted(text: &str, attachments: usize) -> String {
    let words = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if words.is_empty() {
        let plural = if attachments == 1 { "" } else { "s" };
        return format!("({attachments} attachment{plural})");
    }
    let mut characters = words.chars();
    let start: String = characters.by_ref().take(QUOTED).collect();
    if characters.next().is_some() {
        format!("“{}…”", start.trim_end())
    } else {
        format!("“{start}”")
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::{Held, QUOTED, dropped_notice, quoted, unsent_notice};

    /// Refused, cancelled and failed installs leave each queue untouched until admission reopens.
    #[tokio::test]
    async fn a_waiting_delivery_does_not_dequeue_when_an_install_closes_admission() {
        use concierge_protocol::UpdateState;
        for bridge in [false, true] {
            for outcome in [
                UpdateState::Ready {
                    version: "1.0.0".into(),
                },
                UpdateState::Idle,
                UpdateState::Failed {
                    reason: "fixture".into(),
                },
            ] {
                let (folder, mut actor, _, _) = waiting_actor_with_commands().await;
                let attachment = folder.path().join("attachment");
                if bridge {
                    actor
                        .shared
                        .ensemblr
                        .messages
                        .accept("bridge", actor.task.id(), "Bridge message".into())
                        .await
                        .unwrap()
                        .unwrap();
                } else {
                    std::fs::write(&attachment, "fixture").unwrap();
                    let mut row = held("Remote message", "Laptop");
                    row.attachments.push(attachment.clone());
                    actor.held_remote.push(row);
                }
                actor.refresh_held_work();
                let shared = std::sync::Arc::clone(&actor.shared);
                let worker = &shared.updates.worker;
                worker.set_installing_for_test(true);
                if bridge {
                    actor.release_bridge().await;
                    assert_eq!(
                        &actor.shared.ensemblr.messages.waiting(actor.task.id())[0],
                        "Bridge message"
                    );
                } else {
                    actor.release_held().await;
                    assert_eq!(
                        actor.held_remote[0].attachments.as_slice(),
                        std::slice::from_ref(&attachment)
                    );
                    assert!(attachment.exists());
                }
                assert_eq!(shared.busy_tasks(), usize::from(!bridge));
                worker.set_state_for_test(outcome);
                actor.retry_after_update().await;
                if bridge {
                    actor.release_bridge().await;
                }
                assert!(
                    actor
                        .shared
                        .ensemblr
                        .messages
                        .waiting(actor.task.id())
                        .is_empty()
                        && actor.held_remote.is_empty()
                );
            }
        }
    }

    /// Opens a temporary Task with the same actor initializer as a live Task,
    /// and hands back its command channel, both ends: the actor holds only a
    /// weak sender, so the strong one must outlive a test that sends, and the
    /// receiver shows what the actor asks itself to do. The Task's own actor is
    /// stopped, so nothing else reads or settles what the Task holds. Returns
    /// the folder that holds the data, the actor and the two ends.
    pub(in crate::task) async fn waiting_actor_with_commands() -> (
        tempfile::TempDir,
        super::Actor,
        tokio::sync::mpsc::UnboundedSender<crate::task::Command>,
        tokio::sync::mpsc::UnboundedReceiver<crate::task::Command>,
    ) {
        use std::sync::Arc;
        let directory = tempfile::tempdir().unwrap();
        let (store, _) =
            crate::store::StoreHandle::open(&directory.path().join("history.db")).unwrap();
        let path = directory.path().to_owned();
        let shared = crate::registry::Shared::for_tests(
            store,
            crate::layout::Layout::new(path.clone(), path.clone()),
            path,
            "fixture",
            0,
        );
        let registry = crate::registry::Registry::new(shared);
        let task = registry
            .create(concierge_protocol::NewTask::default())
            .await
            .unwrap()
            .id;
        registry.task(task).await.unwrap().stop().await;
        let initial = registry
            .shared
            .store
            .read(move |reader| crate::registry::load(reader, task))
            .await
            .unwrap()
            .unwrap();
        let (commands, received) = tokio::sync::mpsc::unbounded_channel();
        let actor = super::super::prepare_actor(
            Arc::clone(&registry.shared),
            initial,
            commands.downgrade(),
            Arc::default(),
        );
        (directory, actor, commands, received)
    }

    /// Creates a remote-message fixture from `text` and its Machine name.
    fn held(text: &str, machine: &str) -> Held {
        Held {
            text: text.to_owned(),
            attachments: Vec::new(),
            without_unmapped: false,
            ensemblr: None,
            machine: machine.to_owned(),
        }
    }

    #[test]
    fn dropping_one_message_names_the_machine_and_quotes_it() {
        let notice = dropped_notice(&[held("sort the receipts", "Laptop")]);

        assert_eq!(
            notice,
            "A message written while Laptop ran the turn was dropped: “sort the receipts”."
        );
    }

    #[test]
    fn dropping_several_messages_counts_them_and_quotes_each() {
        let notice = dropped_notice(&[held("one", "Laptop"), held("two", "Laptop")]);

        assert_eq!(
            notice,
            "2 messages written while Laptop ran the turn were dropped: “one”, “two”."
        );
    }

    #[test]
    fn a_long_message_is_quoted_by_its_start_on_one_line() {
        let long = format!("first line\nsecond {}", "x".repeat(QUOTED * 2));

        let quote = quoted(&long, 0);

        assert!(quote.starts_with("“first line second xxx"), "{quote}");
        assert!(quote.ends_with("…”"), "{quote}");
        assert!(quote.chars().count() <= QUOTED + 3, "{quote}");
    }

    #[test]
    fn a_message_with_only_attachments_is_quoted_by_how_many_it_has() {
        assert_eq!(quoted("", 1), "(1 attachment)");
        assert_eq!(quoted("  ", 3), "(3 attachments)");
    }

    #[test]
    fn a_message_that_waited_and_couldnt_be_sent_says_why_and_what_it_said() {
        let notice = unsent_notice("hello", 0, "This Task is archived.");

        assert_eq!(
            notice,
            "A message written while another Machine ran the turn wasn't sent: This Task is \
             archived. It said “hello”."
        );
    }
}
