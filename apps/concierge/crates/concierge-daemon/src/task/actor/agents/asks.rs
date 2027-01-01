//! Answering the tools the Task's agent starts and steers agents with.

use concierge_core::{Harness, Model, SessionId};
use concierge_protocol::Failure;
use ensemblr_harness::STOPPED;
use serde_json::Value;
use tokio::sync::oneshot;
use uuid::Uuid;

use super::{AT_ONCE, Agent, Agents, End, Ended, Waiter, told};
use crate::agents::{Answer, Ask, Brief, Call, Registration, SEND_TOOL, START_TOOL};
use crate::options::chosen_model;
use crate::task::actor::Actor;

impl Agents {
    /// Answers a call that waits for the agents `ids`, or for every one at
    /// work when it names none: at once when one ended that the Task's agent
    /// doesn't know of, or when none of them works, and else once one ends.
    pub(super) fn wait_for(&mut self, ids: Vec<String>, answer: oneshot::Sender<Answer>) {
        let ids = if ids.is_empty() {
            self.known
                .iter()
                .filter(|agent| agent.stint.is_some() || agent.endings.iter().any(Ended::is_untold))
                .map(|agent| agent.id.clone())
                .collect()
        } else {
            ids
        };
        if let Some(missing) = ids.iter().find(|id| !self.has(id)) {
            let _gone = answer.send(Answer::Refused(told::unknown(missing)));
            return;
        }
        match self.answer_for(&ids) {
            Some(said) => {
                if answer.send(Answer::Said(said)).is_ok() {
                    self.heard(&ids);
                }
            }
            None => self.waiting.push(Waiter {
                agents: ids,
                answer,
            }),
        }
    }

    /// What a call that waits for the agents `ids` is answered now: how those
    /// ended that the Task's agent doesn't know of, or how each ended last when
    /// none of them works. `None` while it has to wait on.
    pub(super) fn answer_for(&self, ids: &[String]) -> Option<String> {
        self.untold(ids).or_else(|| {
            let works = ids.iter().any(|id| self.runs_as(id));
            (!works).then(|| self.endings_of(ids))
        })
    }

    /// How each of `ids` ended last, told again, or that nobody works when
    /// there is nothing to tell.
    fn endings_of(&self, ids: &[String]) -> String {
        let endings: Vec<String> = ids
            .iter()
            .filter_map(|id| {
                let agent = self.get(id)?;
                Some(told::ended(agent, &agent.endings.last()?.how))
            })
            .collect();
        if endings.is_empty() {
            told::NOBODY_WORKS.to_owned()
        } else {
            endings.join("\n\n")
        }
    }
}

impl Actor {
    /// Answers `call`, which the Harness of the launch numbered `launch` made
    /// of one of the tools, on `answer`. One that starts a stint is answered
    /// once its Harness runs, and one that waits once an agent ends. A call
    /// that outlived its launch gets no answer: the calls in the history are
    /// another Harness's by now.
    pub(in crate::task::actor) async fn agents_asked(
        &mut self,
        launch: u64,
        call: Call,
        answer: oneshot::Sender<Answer>,
    ) {
        let running = self.agents_launched.registration.as_deref();
        if running.map(Registration::launch) != Some(launch) {
            return;
        }
        let Call {
            ask,
            arguments,
            exact,
        } = call;
        let now = match ask {
            Ask::Harnesses => Answer::Said(self.harness_list()),
            Ask::Start(brief) => {
                self.start_agent(brief, &arguments, exact, answer).await;
                return;
            }
            Ask::Send { agent, message } => {
                let message = Message {
                    agent,
                    text: message,
                };
                self.send_to_agent(message, &arguments, exact, answer).await;
                return;
            }
            Ask::Wait { agents } => {
                self.agents.wait_for(agents, answer);
                self.settle_status();
                return;
            }
            Ask::Stop { agent } => self.stop_agent(&agent).await,
        };
        let _gone = answer.send(now);
    }

    /// Starts an agent on `brief`, under the call the history has with
    /// `arguments`, or unless it has to be `exact` the oldest one that
    /// started nothing. `answer` hears once it runs, or why it doesn't.
    async fn start_agent(
        &mut self,
        brief: Brief,
        arguments: &Value,
        exact: bool,
        answer: oneshot::Sender<Answer>,
    ) {
        let harness = brief.harness.unwrap_or_else(|| self.task.harness());
        let model = match self
            .may_run(harness)
            .and_then(|()| self.model_on(harness, brief.model))
        {
            Ok(model) => model,
            Err(why) => {
                let _gone = answer.send(Answer::Refused(why));
                return;
            }
        };
        let call = match self.own_call(START_TOOL, arguments, exact) {
            Ok(call) => call,
            Err(refused) => {
                let _gone = answer.send(refused);
                return;
            }
        };
        self.agents.started += 1;
        let id = format!("agent-{}", self.agents.started);
        let session = SessionId::from_uuid(Uuid::new_v4());
        self.agents.known.push(Agent {
            id: id.clone(),
            harness,
            model,
            description: brief.description,
            session,
            state: self.shared.layout.agent_state(self.task.id(), session),
            resumable: false,
            stint: None,
            endings: Vec::new(),
            leaving: None,
        });
        self.begin_stint(&id, call, brief.prompt, answer).await;
    }

    /// Passes `message` on for the call the history has with `arguments`, found
    /// as [`Actor::start_agent`] does. An agent at work gets it once its turn is
    /// over, and one that ended goes on with it under that call. `answer` hears
    /// what came of it.
    async fn send_to_agent(
        &mut self,
        message: Message,
        arguments: &Value,
        exact: bool,
        answer: oneshot::Sender<Answer>,
    ) {
        let Message { agent: id, text } = message;
        let Some(harness) = self.agents.get(&id).map(|agent| agent.harness) else {
            let _gone = answer.send(Answer::Refused(told::unknown(&id)));
            return;
        };
        if !self.agents.runs_as(&id)
            && let Err(why) = self.may_run(harness)
        {
            let _gone = answer.send(Answer::Refused(why));
            return;
        }
        let call = match self.own_call(SEND_TOOL, arguments, exact) {
            Ok(call) => call,
            Err(refused) => {
                let _gone = answer.send(refused);
                return;
            }
        };
        if let Some(agent) = self.agents.get_mut(&id)
            && let Some(stint) = &mut agent.stint
        {
            stint.messages.push(text);
            let _gone = answer.send(Answer::Said(told::queued(agent)));
            return;
        }
        self.begin_stint(&id, call, text, answer).await;
    }

    /// The id of the call of `tool` that a request with `arguments` is, found
    /// as [`Agents::claim`] does. While a Subagent of the Task's Harness works
    /// it has to be `exact`: the request may be that one's, and the history may
    /// not show its call yet.
    ///
    /// # Errors
    ///
    /// What to answer instead: that the history doesn't show it yet, that a
    /// Subagent of the Task's Harness made it, which starts no agents: they are
    /// one level deep, each with a row of its own, or that it can't be told
    /// whether it did.
    pub(super) fn own_call(
        &mut self,
        tool: &str,
        arguments: &Value,
        exact: bool,
    ) -> Result<String, Answer> {
        if self.agents.is_ambiguous(tool, arguments) {
            return Err(Answer::Refused(told::SAME_CALL.to_owned()));
        }
        let exact = exact || self.subagents.is_busy();
        match self.agents.claim(tool, arguments, exact) {
            None => Err(Answer::Unseen),
            Some(called) if called.by.is_some() => Err(Answer::Refused(told::ONE_LEVEL.to_owned())),
            Some(called) => Ok(called.call),
        }
    }

    /// Stops the agent `id` for the Task's agent, which then knows how it
    /// ended. Returns what it is told.
    async fn stop_agent(&mut self, id: &str) -> Answer {
        if !self.agents.has(id) {
            return Answer::Refused(told::unknown(id));
        }
        if !self.agents.runs_as(id) {
            return Answer::Said(format!("{id} isn't at work."));
        }
        self.agent_ended(id, End::Stopped).await;
        if let Some(agent) = self.agents.get_mut(id) {
            agent.mark_last_known();
        }
        Answer::Said(format!("Stopped {id}."))
    }

    /// Whether a stint may begin on `harness` now. None does while a change that
    /// widens what the Task can do waits for its turn to end (ADR 0083): it
    /// would start with what the Task's own Harness doesn't have yet.
    ///
    /// # Errors
    ///
    /// Why not, for the Task's agent to read.
    fn may_run(&self, harness: Harness) -> Result<(), String> {
        let own = self.task.harness();
        if self.shared.is_stopping() {
            return Err("Concierge is stopping.".to_owned());
        }
        if self.stop_hold.holds() {
            return Err(STOPPED.to_owned());
        }
        if !self.stale.widened.is_empty() {
            return Err(told::AFTER_THIS_TURN.to_owned());
        }
        if harness != own && !self.agents_launched.settings.cross_harness {
            return Err(told::own_harness_only(own));
        }
        if !self.shared.has_harness(harness) {
            self.shared.look_for(harness);
            return Err(told::not_installed(harness));
        }
        if self.agents.stints().count() >= AT_ONCE {
            return Err(told::too_many(AT_ONCE));
        }
        Ok(())
    }

    /// The model `name` asks for on `harness`, `None` for its default.
    /// Returns it.
    ///
    /// # Errors
    ///
    /// Why there is no such model, for the Task's agent to read. A Pi that
    /// hasn't said what it has takes none by name, since it never runs an
    /// Anthropic model (ADR 0089) and nothing else here would tell.
    fn model_on(&self, harness: Harness, name: Option<String>) -> Result<Option<Model>, String> {
        let Some(model) = chosen_model(name).map_err(|failure| failure.message)? else {
            return Ok(None);
        };
        let offered = self.shared.offered_by(harness).models();
        let unknown = told::picks(&offered).next().is_none();
        let offers = told::picks(&offered).any(|each| each.value == model.as_str());
        if offers || (unknown && harness != Harness::Pi) {
            Ok(Some(model))
        } else {
            Err(told::not_offered(harness, model.as_str(), &offered))
        }
    }

    /// What `list_harnesses` answers: every Harness the Task's agent can
    /// start agents on, with its models, or why it can't.
    fn harness_list(&self) -> String {
        let own = self.task.harness();
        let everywhere = self.agents_launched.settings.cross_harness;
        let lines = Harness::ALL
            .into_iter()
            .filter(|harness| everywhere || *harness == own)
            .map(|harness| {
                told::harness_line(
                    harness,
                    own,
                    self.shared.has_harness(harness),
                    &self.shared.offered_by(harness).models(),
                )
            })
            .collect::<Vec<_>>()
            .join("\n");
        if everywhere {
            lines
        } else {
            format!("{lines}\n{}", told::own_harness_only(own))
        }
    }

    /// Stops the Subagent the call `call` started and no other, as the user
    /// asked on its row. One that ended already is left as it is.
    ///
    /// # Errors
    ///
    /// When its Harness can't stop one Subagent by itself, or didn't take it.
    pub(in crate::task::actor) async fn stop_subagent(
        &mut self,
        call: &str,
    ) -> Result<(), Failure> {
        if let Some(id) = self.agents.working_under(call) {
            self.agent_ended(&id, End::Stopped).await;
            return Ok(());
        }
        self.stop_native_subagent(call).await
    }
}

/// A message on its way to an agent.
struct Message {
    /// The agent's id.
    agent: String,
    /// What it says.
    text: String,
}
