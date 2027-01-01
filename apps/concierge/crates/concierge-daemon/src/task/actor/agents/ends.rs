//! How the stints of the Task's agents end: each on its own, or all of them with
//! the Task's turn, and how the Task's agent hears of it.

use concierge_event::TaskActivity;
use tokio::sync::watch;

use super::{End, Leaving, Place, Stint, told};
use crate::agents::Answer;
use crate::task::actor::{Actor, Slot, describe};
use crate::task::failed::Failed;

impl Stint {
    /// `how` it ended, with what it answered before. One that was stopped has
    /// no answer.
    fn ending(&self, how: End) -> End {
        let earlier = self.answers.join("\n\n");
        match how {
            End::Done(answer) if !earlier.is_empty() => End::Done(format!("{earlier}\n\n{answer}")),
            End::Failed(failed) if !earlier.is_empty() => End::Failed(Failed {
                message: format!(
                    "{}\n\nBefore that it answered:\n\n{earlier}",
                    failed.message
                ),
                cause: failed.cause,
            }),
            how => how,
        }
    }
}

impl Actor {
    /// Ends the stint of the agent `id` as `how`, tells whoever waits for it,
    /// and hands it over when nobody does.
    pub(super) async fn agent_ended(&mut self, id: &str, how: End) {
        let cut_short = how == End::Stopped;
        self.settle_stint(id, how, cut_short).await;
        if !self.has_turn() {
            self.settle_outputs().await;
        }
        self.subagents_changed();
        self.agents.answer_waiting();
        self.hand_over().await;
    }

    /// Takes the stint of the agent `id` off the Task as it ended, `how`: what
    /// it asked is withdrawn, its call gets its result, and its process goes.
    /// A stint that was stopped gets no result, so that it reads as stopped. Its
    /// process is ended at once when the stint is `cut_short`, and by itself when
    /// it is done.
    async fn settle_stint(&mut self, id: &str, how: End, cut_short: bool) {
        self.withdraw_prompts_of(&[id]).await;
        self.withdraw_questions_of(id);
        self.allowances
            .retain(|_, allowance| allowance.agent.as_deref() != Some(id));
        let Some(mut stint) = self.agents.get_mut(id).and_then(|agent| agent.stint.take()) else {
            return;
        };
        if let Some(waiting) = stint.started.take() {
            let _gone = waiting.send(Answer::Refused(told::NEVER_STARTED.to_owned()));
        }
        let how = stint.ending(how);
        tracing::info!(task = %self.task.id(), agent = id, stopped = how == End::Stopped, "an agent ended");
        let reason = match &how {
            End::Failed(failed) => Some(failed.message.as_str()),
            End::Done(_) | End::Stopped => None,
        };
        self.close_calls_under(&stint.call, reason).await;
        let result = match &how {
            End::Done(answer) => Some((answer.clone(), None)),
            End::Failed(failed) => Some((failed.message.clone(), Some(failed.cause.clone()))),
            End::Stopped => None,
        };
        if let Some((output, cause)) = result {
            self.record_activities(vec![TaskActivity::ToolFinished {
                task: self.task.id(),
                call: stint.call.clone(),
                output,
                failed: cause.is_some(),
                refused: false,
                subagent: None,
                cause,
            }])
            .await;
        }
        if let Some(agent) = self.agents.get_mut(id) {
            agent.leaving = Some(leave(stint, cut_short, agent.leaving.take()));
            agent.end(how);
        }
    }

    /// Ends the stint of every agent at work as `how`. Their processes go in
    /// the background. Returns whether any worked.
    async fn end_agents(&mut self, how: &End) -> bool {
        let working: Vec<String> = self
            .agents
            .stints()
            .map(|(agent, _)| agent.id.clone())
            .collect();
        for id in &working {
            self.settle_stint(id, how.clone(), true).await;
        }
        !working.is_empty()
    }

    /// Stops every agent at work, as the Task or its turn is stopped. No answer
    /// is handed over any more.
    pub(in crate::task::actor) async fn stop_agents(&mut self) {
        let owed = self.agents.owes_answers();
        let worked = self.end_agents(&End::Stopped).await;
        self.agents.forget_endings();
        if owed || worked {
            self.subagents_changed();
        }
    }

    /// Ends every agent at work as failed, as the Task's Harness stopped on its
    /// own. The Task's agent hears that, and what others answered before, once a
    /// Harness runs again.
    pub(in crate::task::actor) async fn cut_off_agents(&mut self) {
        let name = self.task.harness().agent();
        let why = format!("It was cut off: this Task's {name} stopped on its own.");
        if self.end_agents(&End::Failed(why.into())).await {
            self.subagents_changed();
        }
    }

    /// Stops every agent at work, and returns once no process of one is left.
    /// What others answered before is still told, unless the caller forgets it.
    pub(in crate::task::actor) async fn close_agents(&mut self) {
        if self.end_agents(&End::Stopped).await {
            self.subagents_changed();
        }
        let leaving: Vec<Leaving> = self
            .agents
            .known
            .iter()
            .filter_map(|agent| agent.leaving.clone())
            .collect();
        for processes in leaving {
            processes.gone().await;
        }
    }

    /// Hands the Task's agent how its agents ended, in a message that starts
    /// a turn, once it has none to hear it in. Nothing goes while the user's
    /// Stop holds, or while a turn is on its way or still ending: the end of
    /// that turn, or of its preparation, comes here again. Like any other
    /// message it goes to a Harness that runs with what the user set last.
    pub(in crate::task::actor) async fn hand_over(&mut self) {
        if self.has_turn()
            || self.preparing.is_some()
            || self.turn.stop_by.is_some()
            || self.subagents.stop_by.is_some()
            || self.stop_hold.holds()
            || self.shared.is_stopping()
            || !self.agents.has_to_hand_over()
        {
            return;
        }
        self.drop_stale_process().await;
        let Some(endings) = self.agents.hand() else {
            return;
        };
        tracing::info!(task = %self.task.id(), "handing over how agents ended");
        self.outputs.begin().await;
        self.deliver(told::handed_over(&endings)).await;
        self.settle_status();
        if matches!(self.session, Slot::Stopped) {
            self.start_session().await;
        }
        self.restart_if_stale().await;
    }
}

/// Lets the process of `stint` go: at once when it was `cut_short`, one still
/// starting included, and by itself when it is done. Its sandbox goes after it.
/// Returns what says that it is gone, and so are those of the agent that were
/// leaving `before`.
fn leave(stint: Stint, cut_short: bool, before: Option<Leaving>) -> Leaving {
    let Stint {
        slot,
        place: Place { sandbox, .. },
        ..
    } = stint;
    let (here, gone) = watch::channel(());
    tokio::spawn(async move {
        match slot {
            Slot::Running(mut session) => {
                let left = if cut_short {
                    session.terminate().await
                } else {
                    session.stop().await
                };
                if let Err(error) = left {
                    tracing::warn!(error = %describe(&error), "couldn't stop an agent cleanly");
                }
            }
            Slot::Starting(starting) => starting.abandon().await,
            Slot::Stopped => {}
        }
        drop(sandbox);
        if let Some(before) = before {
            before.gone().await;
        }
        drop(here);
    });
    Leaving(gone)
}
