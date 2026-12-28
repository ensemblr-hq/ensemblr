//! What clients ask of a Task's Access level, Grants, Connectors and approval
//! mode, and the kill switch of Computer use.

use super::super::approving::asks_less;
use super::Actor;
use super::switched_off_notice;
use crate::registry::internal;
use crate::{connectors, grants};
use concierge_core::{
    AccessLevel, AccessLevelChange, ApprovalMode, ConnectorChange, ConnectorChoices, Grant, Task,
};
use concierge_event::TaskEvent;
use concierge_protocol::{Failure, WaitingChange};

impl Actor {
    /// The kill switch stopped the Task's Computer use: the history says
    /// so, and the turn stops.
    pub(in super::super) async fn computer_use_stopped(
        &mut self,
        notice: String,
    ) -> Result<(), Failure> {
        self.notice(notice).await;
        self.interrupt().await
    }

    /// Switches the Task to `level`. The next message starts `claude` again
    /// inside the new level, resuming the session. A higher level lets a
    /// turn at work finish at the old one; a lower one stops it at once
    /// (ADR 0083).
    pub(in super::super) async fn set_access_level(
        &mut self,
        level: AccessLevel,
    ) -> Result<(), Failure> {
        let raised = level > self.task.access().level();
        if raised {
            self.shared.computer_use.refuse_widening()?;
        }
        let AccessLevelChange::Restart(restart) = self.task.change_access_level(level) else {
            return Ok(());
        };
        self.shared.require_sandbox(level)?;
        let switched_off = restart.switched_off();
        let widens = raised && switched_off.is_empty();
        let stopped = !widens && self.stop_for_narrowing().await;
        let task = restart.into_task();
        self.record_access(&task).await?;
        self.task = task;
        if widens {
            self.widened(WaitingChange::AccessLevel { level }).await;
        } else {
            let went = if raised { "changed" } else { "went down" };
            self.narrowed(stopped, &format!("the Access level {went} to {level}"))
                .await;
        }
        self.changed();
        if !switched_off.is_empty() {
            self.notice(switched_off_notice(switched_off, level)).await;
        }
        Ok(())
    }

    /// Switches `grant` on or off for the Task. `claude` gets its flags and
    /// MCP servers when it starts, so the next message starts it again with
    /// the new Grants. Switching one on lets a turn at work finish without
    /// it; switching one off stops the turn at once (ADR 0083).
    ///
    /// Switching on a Grant the Task's Harness can't use is refused, even in
    /// a Task that holds it from an older version. Switching it off works.
    ///
    /// # Errors
    ///
    /// Also refused above the Task's Access level, and while something on
    /// screen forbids widening. Fails when the store can't be written.
    pub(in super::super) async fn set_grant(
        &mut self,
        grant: Grant,
        enabled: bool,
    ) -> Result<(), Failure> {
        if enabled {
            grants::require_working(&[grant], self.task.harness())?;
        }
        if self.task.access().grants().contains(grant) == enabled {
            return Ok(());
        }
        if enabled {
            self.shared.computer_use.refuse_widening()?;
        }
        let task = if enabled {
            self.task.with_grant(grant).map_err(grants::refused)?
        } else {
            self.task.without_grant(grant)
        };
        let stopped = !enabled && self.stop_for_narrowing().await;
        self.record_access(&task).await?;
        self.task = task;
        if enabled {
            self.widened(WaitingChange::Grant { grant }).await;
        } else {
            self.narrowed(stopped, &format!("{grant} was switched off"))
                .await;
        }
        self.changed();
        Ok(())
    }

    /// Changes what the Task says about Connectors. `claude` gets its MCP
    /// servers when it starts, so the next message starts it again with
    /// the new Connectors. A change that leaves every Connector at least as
    /// open as it was lets a turn at work finish without it; any other
    /// stops the turn at once (ADR 0083).
    pub(in super::super) async fn set_connectors(
        &mut self,
        replace: bool,
        changes: &[ConnectorChange],
    ) -> Result<(), Failure> {
        let task = self.task.id();
        let snapshot = self.task.clone();
        let mut layers = self
            .shared
            .store
            .read(move |reader| connectors::task_layers(reader, &snapshot))
            .await
            .map_err(|error| internal(&error))?
            .into_iter();
        let current = layers.next().unwrap_or_default();
        let below: Vec<ConnectorChoices> = layers.collect();
        let choices = connectors::changed(current.clone(), replace, changes);
        if choices == current {
            return Ok(());
        }
        let below: Vec<&ConnectorChoices> = below.iter().collect();
        let widens = ConnectorChoices::widens(&current, &choices, &below);
        let stopped = !widens && self.stop_for_narrowing().await;
        self.record(vec![TaskEvent::ConnectorsChanged { task, choices }.into()])
            .await?;
        if widens {
            self.widened(WaitingChange::Connectors).await;
        } else {
            self.narrowed(stopped, "the Task's Connectors changed")
                .await;
        }
        self.changed();
        self.shared.publish_connectors();
        Ok(())
    }

    /// Records the Access level and Grants of `task` as they now are.
    ///
    /// # Errors
    ///
    /// Fails when the store can't be written.
    pub(in super::super) async fn record_access(&mut self, task: &Task) -> Result<(), Failure> {
        self.record(vec![
            TaskEvent::AccessChanged {
                task: task.id(),
                access: task.access(),
            }
            .into(),
        ])
        .await
    }

    pub(in super::super) async fn set_approval_mode(
        &mut self,
        mode: ApprovalMode,
    ) -> Result<(), Failure> {
        if mode == self.task.approval_mode() {
            return Ok(());
        }
        if asks_less(mode, self.task.approval_mode()) {
            self.shared.computer_use.refuse_widening()?;
        }
        let task = self.task.id();
        self.record(vec![
            TaskEvent::ApprovalModeChanged {
                task,
                approval_mode: mode,
            }
            .into(),
        ])
        .await?;
        self.task = self.task.clone().with_approval_mode(mode);
        // Its system prompt names the mode (ADR 0036).
        self.mark_stale();
        self.changed();
        // What the new mode doesn't ask about goes ahead now, and what
        // Never ask refuses is refused.
        self.decide_waiting_again().await;
        Ok(())
    }
}
