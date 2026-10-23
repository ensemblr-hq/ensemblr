//! The thinking level a Task runs at, Claude Code's effort (ADR 0040,
//! ADR 0041).

use concierge_core::ThinkingLevel;
use concierge_event::TaskEvent;
use concierge_harness::Session;
use concierge_protocol::Failure;
use tokio::time::timeout;

use super::session::WIND_DOWN;
use super::{Actor, Slot, describe};
use crate::remembered::model::fit_level;

impl Actor {
    /// Picks the Task's thinking level, or Claude Code's default with
    /// `None`. A running `claude` takes it from its next request to the
    /// model; one started later gets it with `--effort`. Going back to the
    /// default restarts a `claude` that runs at a level of its own before
    /// the next message: Claude Code has no way back to the default the
    /// user's settings pick.
    pub(super) async fn set_thinking_level(
        &mut self,
        level: Option<ThinkingLevel>,
    ) -> Result<(), Failure> {
        if level == self.task.thinking_level() {
            return Ok(());
        }
        let task = self.task.id();
        self.record(vec![TaskEvent::ThinkingLevelChanged { task, level }.into()])
            .await?;
        self.task = self.task.clone().with_thinking_level(level);
        self.changed();
        self.send_thinking_level(false).await;
        Ok(())
    }

    /// The level the Task's `claude` should run at: the Task's, fitted to
    /// the levels its model offers. The Task keeps the level the user chose.
    fn fitted_level(&self) -> Option<ThinkingLevel> {
        fit_level(
            self.task.model(),
            self.task.thinking_level(),
            &self.current_options().models,
        )
    }

    /// Tells the running `claude` the level it should run at, when it runs
    /// at another, or `again` after a model switch, which may have moved
    /// it. One that should go back to the default, or doesn't take the
    /// level, starts again before the next message; a turn under way keeps
    /// the level it has.
    pub(super) async fn send_thinking_level(&mut self, again: bool) {
        let level = self.fitted_level();
        // A `claude` that is starting gets it once it has started, and none
        // running gets it as it starts.
        let Slot::Running(session) = &mut self.session else {
            return;
        };
        if level == self.effort && !(again && level.is_some()) {
            // Back at the level it runs at: a restart asked for on the way
            // is no longer needed.
            self.stale.effort = false;
            return;
        }
        let Some(level) = level else {
            tracing::info!(task = %self.task.id(), "claude runs at a thinking level of its own; it starts again on the default before the next message");
            self.stale.effort = true;
            return;
        };
        let failed = match timeout(WIND_DOWN, session.set_thinking_level(level)).await {
            Ok(Ok(())) => {
                self.effort = Some(level);
                self.stale.effort = false;
                return;
            }
            Ok(Err(error)) => describe(&error),
            Err(_) => format!("no answer within {} seconds", WIND_DOWN.as_secs()),
        };
        tracing::warn!(task = %self.task.id(), error = %failed, "claude didn't switch thinking levels; it starts again before the next message");
        self.stale.effort = true;
    }
}
