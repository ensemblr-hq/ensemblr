//! The model a Task runs on, and what its `claude` offers the composer
//! (ADR 0026).

use std::mem;

use concierge_core::Model;
use concierge_event::TaskEvent;
use concierge_protocol::{ClaudeOptions, Failure, Update};
use tokio::time::timeout;

use super::ending::WIND_DOWN;
use super::{Actor, Slot, describe};
use crate::options;

impl Actor {
    /// Picks the model the Task runs on, or Claude Code's default with
    /// `None`. A running `claude` switches from its next turn; one started
    /// later gets it with `--model`. Going back to the default restarts a
    /// `claude` that was started with `--model` before the next message:
    /// for that process Claude Code's "default" is the model it started
    /// on.
    pub(super) async fn set_model(&mut self, model: Option<Model>) -> Result<(), Failure> {
        if model.as_ref() == self.task.model() {
            return Ok(());
        }
        let task = self.task.id();
        self.record(vec![
            TaskEvent::ModelChanged {
                task,
                model: model.clone(),
            }
            .into(),
        ])
        .await?;
        self.task = self.task.clone().with_model(model);
        self.changed();
        self.send_model().await;
        Ok(())
    }

    /// Tells the running `claude` the Task's model. One that doesn't take
    /// it, or that was started with `--model` and should go back to the
    /// default, starts again before the next message.
    pub(super) async fn send_model(&mut self) {
        // A `claude` that is starting gets it once it has started, and none
        // running gets it as it starts.
        let Slot::Running(session) = &mut self.session else {
            return;
        };
        let model = self.task.model().map(Model::as_str);
        if model.is_none() && self.launched_model.is_some() {
            tracing::info!(task = %self.task.id(), "claude was started on another model; it starts again on the default before the next message");
            self.stale.model = true;
            return;
        }
        let failed = match timeout(WIND_DOWN, session.set_model(model)).await {
            Ok(Ok(())) => {
                // The level the Task's level fits to may differ on this
                // model, and the switch may have moved it.
                self.send_thinking_level(true).await;
                // It runs the Task's model now, so what waited for a fresh
                // `claude` goes to this one, unless it waits for what a
                // fresh one can do as well.
                if mem::take(&mut self.stale.model) && !self.stale.holds_messages() {
                    for text in mem::take(&mut self.queued) {
                        self.write_message(&text).await;
                    }
                }
                return;
            }
            Ok(Err(error)) => describe(&error),
            Err(_) => format!("no answer within {} seconds", WIND_DOWN.as_secs()),
        };
        tracing::warn!(task = %self.task.id(), error = %failed, "claude didn't switch models; it starts again before the next message");
        self.stale.model = true;
    }

    /// A turn ended on a `claude` that may be on another model than the
    /// Task's, or that started before a change widened what the Task can
    /// do, and messages wait for one that isn't: it starts now, and they go
    /// to it. Messages it took before the change are its own to answer
    /// first, and so are the Subagents it runs, which would stop with it,
    /// and their reports, which only it can hand Claude.
    pub(super) async fn restart_if_stale(&mut self) {
        if !self.stale.holds_messages()
            || self.queued.is_empty()
            || self.turn.is_running()
            || self.subagents.is_busy()
        {
            return;
        }
        tracing::info!(task = %self.task.id(), ensemblr = self.stale.ensemblr, model = self.stale.model, widened = self.stale.widened.len(), "the turn ended; claude starts again with the Task's model and what it can do now");
        self.replace_session().await;
    }

    /// Stops the running `claude` between turns and starts another, leaving
    /// the agents the Task's agent started at work.
    async fn replace_session(&mut self) {
        self.stop_process().await;
        self.start_session().await;
    }

    /// Stops the running `claude` between turns, and nothing of the agents at
    /// work.
    async fn stop_process(&mut self) {
        self.stop_running().await;
        self.release_places();
    }

    /// Whether the running `claude` is out of date, as far as shows now, and
    /// nothing at work would stop with it: no turn, and no Subagent of its own.
    fn can_renew(&mut self) -> bool {
        self.ensemblr_lease_expired();
        self.note_agent_settings();
        self.stale.any() && !self.has_turn() && !self.subagents.is_busy()
    }

    /// Lets go of an out-of-date `claude` before the Task's agent is handed how
    /// its agents ended, which keeps those endings.
    pub(super) async fn drop_stale_process(&mut self) {
        if self.can_renew() {
            self.stop_process().await;
        }
    }

    /// Lets go of an out-of-date `claude` before the next message starts
    /// another: the whole session once the Task has nothing to do, and the
    /// process alone while agents it started work or it has yet to hear how one
    /// ended. One with a turn or with Subagents of its own, which would stop
    /// with it, is left.
    pub(super) async fn drop_stale(&mut self) {
        if !self.can_renew() {
            return;
        }
        if self.agents.is_running() || self.agents.has_to_hand_over() {
            self.stop_process().await;
        } else {
            self.stop_session().await;
        }
    }

    /// What the composer is offered now: what the Task's own `claude`
    /// offers once one ran, the latest any `claude` offered until then.
    pub(super) fn current_options(&self) -> ClaudeOptions {
        self.options
            .clone()
            .unwrap_or_else(|| self.offered.borrow().clone())
    }

    /// Takes in what the running Harness offers now, and tells
    /// subscribers when that changed. A process keeps the models it started
    /// with, so one older than the last listing adds only its commands
    /// (ADR 0327). One pinned to a model or level doesn't say the Harness's
    /// defaults; what others said fills them in (ADR 0094).
    pub(super) fn refresh_options(&mut self) {
        let Slot::Running(session) = &self.session else {
            return;
        };
        let offered = self.shared.offered_by(self.task.harness());
        let outdated = offered.listed_after(self.started_at);
        let own = options::from_session(session.options());
        let now = if outdated {
            ClaudeOptions {
                models: offered.models(),
                ..own
            }
        } else {
            options::with_defaults(own, &offered.models())
        };
        if self.options.as_ref() == Some(&now) {
            return;
        }
        let seen = self.current_options();
        if offered.report(session.options(), self.started_at) {
            self.shared.publish_models();
        }
        self.options = Some(now.clone());
        if seen != now {
            self.broadcast(&Update::OptionsChanged { options: now });
        }
    }

    /// The latest any process of the Task's Harness offered changed. Until
    /// the Task's own ran, that is what its subscribers see. After that, they
    /// see its models only when a listing newer than the Task's process read
    /// them (ADR 0327).
    pub(super) fn offered_changed(&mut self) {
        let latest = self.offered.borrow_and_update().clone();
        let options = match &self.options {
            None => latest,
            Some(own) => {
                let offered = self.shared.offered_by(self.task.harness());
                if own.models == latest.models || !offered.listed_after(self.started_at) {
                    return;
                }
                let options = ClaudeOptions {
                    models: latest.models,
                    commands: own.commands.clone(),
                };
                self.options = Some(options.clone());
                options
            }
        };
        self.broadcast(&Update::OptionsChanged { options });
    }
}
