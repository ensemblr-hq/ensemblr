//! Archiving, unarchiving and deleting a Task.

use super::{Actor, describe};
use concierge_event::TaskEvent;
use concierge_protocol::{Failure, FailureKind, TaskStatus, TurnOutcome, Update};
use std::io::ErrorKind;
use std::path::PathBuf;
use std::sync::atomic::Ordering;

impl Actor {
    pub(in super::super) async fn archive(&mut self) -> Result<(), Failure> {
        if self.mark_archived(true).await? {
            // A turn still being prepared never starts.
            self.cancel_preparing(super::super::sending::archived())
                .await;
            // What Claude says while it stops lands after the archive.
            self.stop_session().await;
            self.drop_held_bridge().await;
            self.set_status(TaskStatus::Idle);
            crate::ensemblr::task_left(&self.shared, self.task.id()).await;
        }
        Ok(())
    }

    pub(in super::super) async fn unarchive(&mut self) -> Result<(), Failure> {
        self.mark_archived(false).await.map(drop)
    }

    /// Deletes the Task: its `claude` stops, winding down a turn in
    /// progress, and then the deletion is recorded, so nothing Claude says
    /// lands after it. Its subscribers and the Task list hear it's gone;
    /// the actor ends once this returns `Ok`.
    pub(in super::super) async fn delete(&mut self) -> Result<(), Failure> {
        self.stop_session().await;
        self.end_run(&TurnOutcome::Interrupted).await;
        let task = self.task.id();
        self.shared
            .ensemblr
            .messages
            .settle_task(task, |_| vec![TaskEvent::Deleted { task }.into()])
            .await
            .map_err(|error| {
                Failure::new(
                    FailureKind::Internal,
                    format!("Couldn't save this Task's history. ({})", describe(&error)),
                )
            })?;
        self.deleted.store(true, Ordering::Release);
        self.broadcast(&Update::TaskDeleted { task });
        self.subscribers.clear();
        self.shared.publish_deleted(task);
        crate::ensemblr::task_left(&self.shared, task).await;
        remove_agent_states(self.shared.layout.agent_states_of(task)).await;
        tracing::info!(task = %task, "deleted a task");
        Ok(())
    }

    /// Records that the Task is `archived` now. Returns whether that's a
    /// change.
    async fn mark_archived(&mut self, archived: bool) -> Result<bool, Failure> {
        if self.archived == archived {
            return Ok(false);
        }
        let task = self.task.id();
        let event = if archived {
            TaskEvent::Archived { task }
        } else {
            TaskEvent::Unarchived { task }
        };
        self.record(vec![event.into()]).await?;
        self.archived = archived;
        self.changed();
        Ok(true)
    }
}

/// Removes `states`, the state folders of a deleted Task's agents (ADR 0326).
/// What can't be removed is logged, and goes when the daemon next starts.
async fn remove_agent_states(states: PathBuf) {
    match tokio::fs::remove_dir_all(&states).await {
        Ok(()) => {}
        Err(error) if error.kind() == ErrorKind::NotFound => {}
        Err(error) => {
            tracing::warn!(%error, folder = %states.display(), "couldn't remove the state folders of a deleted Task's agents");
        }
    }
}
