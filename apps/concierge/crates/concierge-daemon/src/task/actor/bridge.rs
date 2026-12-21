//! Messages from Ensemblr's agents in the Bridge Task (ADR 0124). One goes
//! as the user's message, its header in its text, when the Task is free.
//! While the Task works, waits for the user, or another Machine runs its
//! turn, it waits here, unrecorded, shown with the held messages, and the
//! held ones go one per turn once the Task is free again. Stopping the
//! Task, or the daemon, drops them with a notice, as ADR 0077 does.

use concierge_protocol::{Failure, FailureKind, TaskStatus};

use super::held::quoted;
use super::sending::Outgoing;
use super::{Actor, Command, Slot};
use crate::task::{Reply, Sent};

/// Where an agent's own words start in what the Bridge Task is sent.
const BELOW_HEADER: &str = "\n---\n";

/// How many messages from Ensemblr a busy Task holds. Each one held is
/// shown, so the whole queue goes to every client on each change.
const HELD_MAX: usize = 100;

/// Refuses a message from Ensemblr when the Task holds [`HELD_MAX`]
/// already; Ensemblr hears why with its acknowledgement.
fn refuse_full(held: usize) -> Result<(), Failure> {
    if held < HELD_MAX {
        return Ok(());
    }
    Err(Failure::new(
        FailureKind::InvalidRequest,
        format!(
            "The Task holds {HELD_MAX} messages from Ensemblr already. Send it again once it \
             has taken some."
        ),
    ))
}

impl Actor {
    /// Takes a message from Ensemblr: sends it when the Task is free, holds
    /// it otherwise. Either way it is the Task's now, which `reply` says.
    pub(super) async fn deliver_from_ensemblr(&mut self, text: String, reply: Reply<Sent>) {
        let mut message = Outgoing::from_ensemblr(text, Some(reply));
        if !self.busy_for_ensemblr() && self.held_bridge.is_empty() {
            self.send(message).await;
            return;
        }
        let admitted = refuse_full(self.held_bridge.len()).and_then(|()| self.admit(&mut message));
        if let Err(failure) = admitted {
            self.respond(message, Err(failure)).await;
            return;
        }
        self.shared.set_held_work(self.task.id(), true);
        let Outgoing { text, reply, .. } = message;
        self.held_bridge.push_back(text);
        if let Some(reply) = reply {
            // Ensemblr may have hung up.
            let _gone = reply.send(Ok(Sent::Held));
        }
        self.held_changed();
    }

    /// Has the actor send the oldest held message from Ensemblr, once the
    /// Task is free: after each change of its status.
    pub(super) fn ensemblr_free(&mut self) {
        if self.held_bridge.is_empty() || self.bridge_release_due || self.busy_for_ensemblr() {
            return;
        }
        if let Some(me) = self.me.upgrade() {
            self.bridge_release_due = me.send(Command::ReleaseBridge).is_ok();
        }
    }

    /// Sends the oldest held message from Ensemblr, if the Task is still
    /// free; it starts the Task's next turn. One that starts none leaves the
    /// Task free, so the next goes at once.
    pub(super) async fn release_bridge(&mut self) {
        self.bridge_release_due = false;
        if self.busy_for_ensemblr() || self.held_bridge.is_empty() {
            return;
        }
        let Some(admission) = self.admit_held() else {
            return;
        };
        let Some(text) = self.held_bridge.pop_front() else {
            return;
        };
        self.held_changed();
        let mut outgoing = Outgoing::from_ensemblr(text, None);
        outgoing.admitted = Some(admission);
        self.send(outgoing).await;
        self.refresh_held_work();
        self.ensemblr_free();
    }

    /// Drops the held messages from Ensemblr, and the Task's history says
    /// which: the user stopped the Task, or the daemon stops.
    pub(super) async fn drop_held_bridge(&mut self) {
        if self.held_bridge.is_empty() {
            return;
        }
        let held: Vec<String> = self.held_bridge.drain(..).collect();
        self.notice(dropped_notice(&held)).await;
        self.held_changed();
        self.refresh_held_work();
    }

    /// Root protection narrows at once; endpoint changes wait for the turn.
    pub(super) async fn ensemblr_changed(&mut self) {
        let link = self.ensemblr_link.borrow_and_update().clone();
        let roots = self.shared.ensemblr.read_only_roots(&link);
        let narrowed = roots.iter().any(|root| {
            !self
                .ensemblr_roots
                .iter()
                .any(|before| root.starts_with(before))
        });
        let roots_changed = roots != self.ensemblr_roots;
        self.ensemblr_roots = roots;
        if narrowed {
            let stopped = self.stop_for_narrowing().await;
            self.narrowed(stopped, "Ensemblr's root protection changed")
                .await;
        } else if matches!(self.session, Slot::Running(_))
            && (roots_changed
                || self
                    .connectors
                    .ensemblr
                    .is_some_and(|started| started != link.generation))
        {
            self.stale.ensemblr = true;
        }
    }

    /// An explicit unknown or expired response to renewal leaves the
    /// running Harness's Task token unusable. It keeps a turn already in
    /// flight, but the actor replaces the Harness before another starts.
    pub(super) fn ensemblr_lease_expired(&mut self) {
        if self
            .ensemblr
            .as_deref()
            .is_some_and(crate::ensemblr::Attached::invalidated)
        {
            tracing::info!(task = %self.task.id(), "Ensemblr's Task token expired; the Harness starts again before the next turn");
            self.stale.ensemblr = true;
        }
    }

    /// Whether a message from Ensemblr waits rather than starting a turn.
    fn busy_for_ensemblr(&self) -> bool {
        self.is_working()
            || self.preparing.is_some()
            || !self.held_remote.is_empty()
            || self.turn.stop_by.is_some()
            || self.stop_hold.winding_down()
            || self.status.awaits_user()
            || matches!(self.status, TaskStatus::Elsewhere { .. })
    }
}

/// An agent's own words in `text`, without the header.
fn words(text: &str) -> &str {
    text.split_once(BELOW_HEADER)
        .map_or(text, |(_, words)| words)
}

/// What the Task's history says of messages from Ensemblr that were dropped.
fn dropped_notice(held: &[String]) -> String {
    let quotes: Vec<String> = held.iter().map(|text| quoted(words(text), 0)).collect();
    if held.len() == 1 {
        format!(
            "A message from an Ensemblr agent was dropped: {}.",
            quotes.join(", ")
        )
    } else {
        format!(
            "{} messages from Ensemblr agents were dropped: {}.",
            held.len(),
            quotes.join(", ")
        )
    }
}

/// What the Task's history says of a held message from Ensemblr that
/// couldn't be sent, for `reason`.
pub(super) fn unsent_notice(text: &str, reason: &str) -> String {
    format!(
        "A message from an Ensemblr agent wasn't sent: {reason} It said {}.",
        quoted(words(text), 0)
    )
}

#[cfg(test)]
mod tests {
    use super::{HELD_MAX, dropped_notice, refuse_full, unsent_notice};

    const SENT: &str = "Message from an Ensemblr agent (reason: done)\n\
                        Workspace \"api\" (ws-1) in Project \"api\" · a terminal\n---\nAll green";

    #[test]
    fn a_busy_task_holds_messages_from_ensemblr_up_to_its_limit_and_refuses_the_next() {
        assert!(refuse_full(0).is_ok());
        assert!(refuse_full(HELD_MAX - 1).is_ok());
        assert!(refuse_full(HELD_MAX).is_err());
    }

    #[test]
    fn a_dropped_message_is_quoted_by_the_agents_words() {
        assert_eq!(
            dropped_notice(&[SENT.to_owned()]),
            "A message from an Ensemblr agent was dropped: “All green”."
        );
        assert_eq!(
            dropped_notice(&[SENT.to_owned(), SENT.to_owned()]),
            "2 messages from Ensemblr agents were dropped: “All green”, “All green”."
        );
    }

    #[test]
    fn an_unsent_message_says_why_and_what_it_said() {
        assert_eq!(
            unsent_notice(SENT, "This Task is archived."),
            "A message from an Ensemblr agent wasn't sent: This Task is archived. It said \
             “All green”."
        );
    }
}
