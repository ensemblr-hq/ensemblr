//! What the Account's other Machines do in the Task: the events they write
//! and the turns they run (ADR 0073, 0077).
//!
//! Events from another Machine reach the actor as they reach the store, and
//! it folds them in as if they had been written here. What the actor holds
//! of the Task, its settings and its title, is read again from the store,
//! once no turn runs here. A `claude` that sat idle meanwhile has missed
//! what another Machine's `claude` did in the Task, so it is stopped: the
//! next message starts it again and resumes the session from the
//! transcript, which is brought up to date first.

use std::ops::ControlFlow;
use std::path::PathBuf;
use std::sync::atomic::Ordering;

use concierge_core::TaskId;
use concierge_event::{Event, Recorded, TaskEvent};
use concierge_protocol::{Failure, FailureKind, TaskStatus, Update};

use super::state::{Origin, accesses_before};
use super::{Actor, Conversation, Initial, Slot};
use crate::registry::{self, Shared, unknown_task};
use crate::task::record;

/// What the actor reads again from the store.
#[derive(Debug, Default, Clone, Copy)]
pub(super) struct Reload {
    /// The store folded the Task's rows again, so clients read its history
    /// again.
    pub(super) rebuilt: bool,
    /// Another Machine did something in the Task, so an idle `claude`
    /// here has missed it.
    pub(super) stale_claude: bool,
}

impl Reload {
    fn merge(self, other: Self) -> Self {
        Self {
            rebuilt: self.rebuilt || other.rebuilt,
            stale_claude: self.stale_claude || other.stale_claude,
        }
    }
}

/// Whether `recorded`, in the order it was written, leaves the Task archived.
fn archives(recorded: &[Recorded]) -> bool {
    let last = recorded
        .iter()
        .rev()
        .find_map(|recorded| match &recorded.event {
            Event::Task(TaskEvent::Archived { .. }) => Some(true),
            Event::Task(TaskEvent::Unarchived { .. }) => Some(false),
            _ => None,
        });
    last == Some(true)
}

impl Actor {
    /// Other Machines wrote `recorded` in the Task, and `rebuilt` says the
    /// store folded its rows again. Breaks when one of them deleted it. A
    /// first message elsewhere fixes the Harness here at once, before the Task
    /// is read again, and who is in the Task is read before the fold, which
    /// names who sent each message by it. An archive ends the agents the Task's
    /// agent started at once, and lets a turn that runs here finish.
    pub(super) async fn remote(
        &mut self,
        recorded: Vec<Recorded>,
        rebuilt: bool,
    ) -> ControlFlow<()> {
        if recorded
            .iter()
            .any(|recorded| matches!(recorded.event, Event::Task(TaskEvent::Deleted { .. })))
        {
            self.deleted_elsewhere().await;
            return ControlFlow::Break(());
        }
        let roots = self.roots_of(&recorded).await;
        if recorded
            .iter()
            .any(|recorded| record::starts_conversation(&recorded.event))
        {
            self.conversation_reached(Conversation::Started);
        }
        self.read_sharing_for(&recorded).await;
        let accesses = accesses_before(&self.shared, self.task.id(), &recorded).await;
        self.fold_recorded(&recorded, &accesses, &roots, Origin::Elsewhere);
        self.typing_sent(&recorded);
        let activity = recorded
            .iter()
            .any(|recorded| matches!(recorded.event, Event::Activity(_)));
        self.read_again(Reload {
            rebuilt,
            stale_claude: activity,
        });
        if archives(&recorded) && self.agents.is_busy() {
            self.stop_agents().await;
            self.settle_status();
        }
        if !self.narrowed_elsewhere(&recorded, rebuilt).await {
            self.reload_if_due().await;
        }
        ControlFlow::Continue(())
    }

    /// Another Machine deleted the Task: its `claude` stops and the actor
    /// ends, as for a deletion here. What the Task's turns left to upload
    /// isn't, and the Registry moves its Scratch to the trash once the
    /// actor has ended.
    async fn deleted_elsewhere(&mut self) {
        let task = self.task.id();
        let messages = &self.shared.ensemblr.messages;
        let recorded = messages.settle_task(task, |_| Vec::new()).await;
        self.take_settled(recorded).await;
        self.cancel_preparing(unknown_task(task)).await;
        self.stop_session().await;
        self.discard_held().await;
        self.abort_finishing();
        self.release_lease().await;
        self.deleted.store(true, Ordering::Release);
        self.broadcast(&Update::TaskDeleted { task });
        self.subscribers.clear();
        self.shared.publish_deleted(task);
        crate::ensemblr::task_left(&self.shared, task).await;
        tracing::info!(%task, "another Machine deleted a Task");
    }

    /// Asks for the Task to be read from the store once no turn runs.
    fn read_again(&mut self, reload: Reload) {
        self.reload_due = Some(self.reload_due.map_or(reload, |due| due.merge(reload)));
    }

    /// Reads the Task from the store if that is due and no turn runs here.
    pub(super) async fn reload_if_due(&mut self) {
        if self.is_working() {
            return;
        }
        if let Some(reload) = self.reload_due.take() {
            self.reload(reload).await;
        }
    }

    /// Takes what the store holds of the Task now, or keeps `reload` due
    /// when the store can't be read.
    async fn reload(&mut self, reload: Reload) {
        match read_task(&self.shared, self.task.id()).await {
            Some(fresh) => self.take_fresh(fresh, reload).await,
            None => self.read_again(reload),
        }
    }

    /// Takes `fresh`, the Task as the store holds it: its settings, title,
    /// place and archive state, and whether Claude ever worked on it.
    pub(super) async fn take_fresh(&mut self, fresh: Initial, reload: Reload) {
        let task = self.task.id();
        // The history holds more than this actor has seen, or it was told
        // another Machine worked.
        let missed = reload.stale_claude || fresh.last_at > self.last_at;
        if missed && !matches!(self.session, Slot::Stopped) && !self.is_working() {
            tracing::info!(%task, "another Machine worked in the Task; stopping the idle claude");
            self.stop_session().await;
        }
        let settings = fresh.task != self.task;
        let switched = fresh.task.harness() != self.task.harness();
        let moved = fresh.title != self.title
            || fresh.archived != self.archived
            || fresh.pinned != self.pinned
            || fresh.place != self.place;
        if fresh.archived && !self.archived {
            crate::ensemblr::task_left(&self.shared, task).await;
        }
        self.task = fresh.task;
        self.title = fresh.title;
        self.archived = fresh.archived;
        self.pinned = fresh.pinned;
        self.place = fresh.place;
        self.created = fresh.created;
        self.last_activity = fresh.last_activity;
        self.last_entry = fresh.last_entry.or(self.last_entry);
        self.last_at = self.last_at.max(fresh.last_at);
        self.conversation = self.conversation.max(fresh.conversation);
        self.agents.number_on_from(fresh.agents_started);
        self.take_sharing(fresh.sharing, fresh.senders);
        // Another Machine moved the Task to another Harness before its
        // first message (ADR 0088).
        if switched {
            self.harness_switched().await;
            return;
        }
        if settings {
            self.mark_stale();
        }
        if reload.rebuilt || settings || moved {
            self.changed();
        } else {
            self.shared.publish(&self.info());
        }
    }

    /// The turns other Machines run changed: the status says whether
    /// another still runs one here, and a message that waited goes once none
    /// does.
    pub(super) async fn turns_changed(&mut self) {
        // A failure stays on show until the next message, as it does
        // without another Machine.
        if !matches!(self.status, TaskStatus::Failed { .. }) {
            self.settle_status();
        }
        let free = self.shared.sync.remote_turn(self.task.id()).is_none();
        if free && !self.held_remote.is_empty() && !self.has_turn() {
            self.release_held().await;
        }
    }
}

/// Reads `task` as the store holds it. A store that can't be read is
/// logged, and the Task goes on as it is.
pub(super) async fn read_task(shared: &Shared, task: TaskId) -> Option<Initial> {
    let read = shared
        .store
        .read(move |reader| registry::load(reader, task))
        .await;
    match read {
        Ok(fresh) => fresh,
        Err(error) => {
            tracing::warn!(%task, %error, "couldn't read a Task other Machines changed");
            None
        }
    }
}

/// What a message refused for Folders that aren't mapped says.
pub(super) fn unmapped_refusal(unmapped: &[PathBuf]) -> Failure {
    let names: Vec<String> = unmapped
        .iter()
        .map(|path| path.display().to_string())
        .collect();
    Failure::new(
        FailureKind::UnmappedFolders,
        format!(
            "This Machine hasn't mapped {}. The agent can't reach {}. Map {} to a place on this \
             Machine, or send the message without {}.",
            names.join(", "),
            if names.len() == 1 { "it" } else { "them" },
            if names.len() == 1 { "it" } else { "them" },
            if names.len() == 1 { "it" } else { "them" },
        ),
    )
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use concierge_protocol::FailureKind;

    use super::{Reload, unmapped_refusal};

    #[test]
    fn a_refusal_names_each_folder_that_isnt_mapped() {
        let failure =
            unmapped_refusal(&[PathBuf::from("/work/taxes"), PathBuf::from("/work/bills")]);

        assert_eq!(failure.kind, FailureKind::UnmappedFolders);
        assert!(
            failure.message.contains("/work/taxes, /work/bills"),
            "{}",
            failure.message
        );
        assert!(
            failure.message.contains("without them"),
            "{}",
            failure.message
        );
    }

    #[test]
    fn two_reloads_asked_for_before_one_runs_become_one_that_does_both() {
        let merged = Reload {
            rebuilt: true,
            stale_claude: false,
        }
        .merge(Reload {
            rebuilt: false,
            stale_claude: true,
        });

        assert!(merged.rebuilt && merged.stale_claude);
    }
}
