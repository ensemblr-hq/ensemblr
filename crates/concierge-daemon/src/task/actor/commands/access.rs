//! What clients ask of a Task's Access level, Grants, Connectors and approval
//! mode, and the kill switch of Computer use.

use super::switched_off_notice;
use super::{Actor, Slot};
use crate::registry::internal;
use crate::task::approval;
use crate::{connectors, grants};
use concierge_core::{AccessLevel, AccessLevelChange, ApprovalMode, ConnectorChange, Grant, Task};
use concierge_event::TaskEvent;
use concierge_protocol::{Failure, PermissionAnswer};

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

    /// Switches the Task to `level`. A running `claude` stops, and the next
    /// message starts it again inside the new level, resuming the session.
    pub(in super::super) async fn set_access_level(
        &mut self,
        level: AccessLevel,
    ) -> Result<(), Failure> {
        if level > self.task.access().level() {
            self.shared.computer_use.refuse_widening()?;
        }
        let AccessLevelChange::Restart(restart) = self.task.change_access_level(level) else {
            return Ok(());
        };
        self.shared.require_sandbox(level)?;
        // The old `claude` winds down at the old level, so what it says
        // until it ends is recorded before the change.
        if !matches!(self.session, Slot::Stopped) {
            self.stop_session().await;
        }
        let switched_off = restart.switched_off();
        let task = restart.into_task();
        self.record_access(&task).await?;
        self.task = task;
        self.changed();
        if !switched_off.is_empty() {
            self.notice(switched_off_notice(switched_off, level)).await;
        }
        Ok(())
    }

    /// Switches `grant` on or off for the Task. Like an Access level change
    /// it stops a running `claude`, which gets its flags and MCP servers
    /// when it starts, and the next message starts it again with the new
    /// Grants.
    pub(in super::super) async fn set_grant(
        &mut self,
        grant: Grant,
        enabled: bool,
    ) -> Result<(), Failure> {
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
        if !matches!(self.session, Slot::Stopped) {
            self.stop_session().await;
        }
        self.record_access(&task).await?;
        self.task = task;
        self.changed();
        Ok(())
    }

    /// Changes what the Task says about Connectors. Like a Grant change it
    /// stops a running `claude`, which gets its MCP servers when it starts,
    /// and the next message starts it again with the new Connectors.
    pub(in super::super) async fn set_connectors(
        &mut self,
        replace: bool,
        changes: &[ConnectorChange],
    ) -> Result<(), Failure> {
        let task = self.task.id();
        let current = self
            .shared
            .store
            .read(move |reader| reader.task_connectors(task))
            .await
            .map_err(|error| internal(&error))?
            .unwrap_or_default();
        let choices = connectors::changed(current.clone(), replace, changes);
        if choices == current {
            return Ok(());
        }
        if !matches!(self.session, Slot::Stopped) {
            self.stop_session().await;
        }
        self.record(vec![TaskEvent::ConnectorsChanged { task, choices }.into()])
            .await?;
        self.changed();
        self.shared.publish_connectors();
        Ok(())
    }

    /// Records the Access level and Grants of `task` as they now are.
    async fn record_access(&mut self, task: &Task) -> Result<(), Failure> {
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
        if mode == ApprovalMode::Auto {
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
        // What the new mode doesn't ask about goes ahead now.
        let level = self.task.access().level();
        let allowed: Vec<String> = self
            .prompts
            .iter()
            .filter(|waiting| {
                !waiting.ask_first && !mode.asks_before(approval::action(waiting.kind, level))
            })
            .map(|waiting| waiting.prompt.request.clone())
            .collect();
        for request in allowed {
            if let Err(failure) = self.answer(&request, PermissionAnswer::Allow).await {
                tracing::warn!(%failure, "couldn't allow a waiting request after the mode changed");
            }
        }
        Ok(())
    }
}
