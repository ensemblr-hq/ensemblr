//! The stints of the Task's agents: starting one and following it. How one
//! ends is in `ends`.

use std::mem;

use concierge_core::{
    ConnectorChoices, ConnectorName, FailureCause, Grant, Harness, Task, TurnFailure,
};
use concierge_event::TaskActivity;
use ensemblr_harness::{
    AssistantMessage, ContentBlock, Event as ClaudeEvent, PermissionRequest, SessionError,
    TurnResult, UserMessage, exit_summary, mcp_tool_prefix, plain_text,
};
use tokio::sync::oneshot;

use super::relabel::relabeled;
use super::{Agent, End, Place, Stint, told};
use crate::agents::Answer;
use crate::connectors::{self, Undecided};
use crate::task::actor::events::{keep_read_pictures, text_in};
use crate::task::actor::session::send_with_memory;
use crate::task::actor::{Actor, Signal, Slot, Started, Starting, describe};
use crate::task::failed::{Failed, Heard};
use crate::task::launch::Seat;
use crate::task::outputs::Outputs;
use crate::task::record;

/// What the answer of an agent that wrote nothing reads as.
const NO_ANSWER: &str = "It ended without writing an answer.";

/// Why an agent's call that reads the resources of every MCP server is refused
/// when the Task doesn't allow every one.
const NAME_A_SERVER: &str = "A call that names no server reaches every one, and this Task doesn't \
     allow them all, so Concierge refused it. Name the server you want.";

/// Why an agent's call to a Codex app new to this Machine is refused when the
/// Task's Connectors set any apart.
const UNKNOWN_APP: &str = "Concierge doesn't know this Codex app yet, so it can't tell what this \
     Task allows of it, and refused this call. Say so in your answer: a Task on Codex makes it known.";

/// Why an agent's call to an MCP server new to its Harness is refused while
/// nothing says what the Task allows of that server.
const UNDECIDED: &str = "Concierge couldn't read this Task's Connectors, so it refused this call. \
     Try it again.";

impl Agent {
    /// `task` as this agent runs it: on its own Harness, session and model,
    /// at the Harness's default thinking level, and without the pointer and
    /// keyboard, which one Task holds at a time.
    fn task(&self, task: &Task) -> Task {
        task.without_grant(Grant::ComputerUse)
            .with_harness(self.harness)
            .with_session(self.session)
            .with_model(self.model.clone())
            .with_thinking_level(None)
    }
}

impl Actor {
    /// Begins a stint of the agent `id` under the call `call`: its Harness
    /// starts in the background, once no process of an earlier stint is left,
    /// and is then told `message`. `started` hears once it runs, or why it
    /// doesn't.
    pub(super) async fn begin_stint(
        &mut self,
        id: &str,
        call: String,
        message: String,
        started: oneshot::Sender<Answer>,
    ) {
        let Some(agent) = self.agents.get_mut(id) else {
            return;
        };
        let Some(backend) = self.shared.harness_backend(agent.harness) else {
            let _gone = started.send(Answer::Refused(told::not_installed(agent.harness)));
            return;
        };
        let activity = TaskActivity::AgentStarted {
            task: self.task.id(),
            call: call.clone(),
            harness: agent.harness,
            model: agent.model.as_ref().map(ToString::to_string),
            description: agent.description.clone(),
        };
        let seat = Seat::Agent {
            state: agent.state.clone(),
            projects: self.agents_launched.projects.clone(),
        };
        let starting = Starting::begin(
            &self.shared,
            backend,
            agent.task(&self.task),
            seat,
            agent.resumable,
            agent.leaving.clone(),
        );
        agent.stint = Some(Stint {
            call: call.clone(),
            slot: Slot::Starting(starting),
            messages: vec![message],
            started: Some(started),
            heard: Heard::default(),
            said: None,
            answers: Vec::new(),
            place: Place::default(),
            outputs: Outputs::new(self.shared.layout.scratch(self.task.id())),
        });
        self.agents.launching.insert(call);
        self.agents.set_to_work += 1;
        self.record_activities(vec![activity]).await;
        self.subagents_changed();
    }

    /// Takes in what the Harness of the agent `id` says: that it started or
    /// couldn't, its next event, or that it exited.
    pub(in crate::task::actor) async fn agent_signal(&mut self, id: &str, signal: Signal) {
        match signal {
            Signal::Started(started) => match *started {
                Ok(started) => self.agent_started(id, started).await,
                Err(failed) => self.agent_start_failed(id, failed).await,
            },
            Signal::Event(event) => match *event {
                Some(event) => self.agent_event(id, event).await,
                None => self.agent_exited(id).await,
            },
        }
    }

    /// The Harness of the agent `id` runs, as `started` says. The call that
    /// began the stint hears it, along with how an earlier stint ended that the
    /// Task's agent doesn't know of yet, and the agent is told its work.
    async fn agent_started(&mut self, id: &str, started: Started) {
        let Started {
            shared_memory,
            session,
            working_directory,
            sandbox,
            connectors,
            folders,
            level,
            ..
        } = started;
        let ids = [id.to_owned()];
        let earlier = self.agents.untold(&ids);
        let Some(agent) = self.agents.get_mut(id) else {
            return;
        };
        agent.session = session.session_id();
        let said: Vec<String> = [told::started(agent)].into_iter().chain(earlier).collect();
        let harness = agent.harness;
        let Some(stint) = &mut agent.stint else {
            return;
        };
        stint.slot = Slot::Running(session);
        stint.place = Place {
            connectors: connectors.held_by(harness),
            working_directory: Some(working_directory),
            level: Some(level),
            folders,
            sandbox,
        };
        let hears = stint.started.take();
        if hears.is_some_and(|hears| hears.send(Answer::Said(said.join("\n\n"))).is_ok()) {
            self.agents.heard(&ids);
        }
        tracing::info!(task = %self.task.id(), agent = id, %harness, %level, "an agent started");
        self.brief_agent(id, shared_memory).await;
    }

    /// The Harness of the agent `id` couldn't start, as `failed` says. That is
    /// the result of the call that began the stint, so the history gets it
    /// from there, and it ends the wait of every other call. An agent whose
    /// first stint this was is forgotten once the Task's agent knows.
    async fn agent_start_failed(&mut self, id: &str, failed: Failed) {
        let reason = failed.message.clone();
        tracing::warn!(task = %self.task.id(), agent = id, %reason, "an agent couldn't start");
        let Some(agent) = self.agents.get_mut(id) else {
            return;
        };
        let Some(stint) = agent.stint.take() else {
            return;
        };
        let first = agent.endings.is_empty();
        agent.end(End::Failed(failed.clone()));
        self.agents.launching.remove(&stint.call);
        self.agents.unstarted.insert(stint.call, failed.cause);
        self.agents.answer_waiting();
        let hears = stint.started;
        if hears.is_some_and(|hears| hears.send(Answer::Refused(reason)).is_ok()) {
            if first {
                self.agents.known.retain(|agent| agent.id != id);
            } else if let Some(agent) = self.agents.get_mut(id) {
                agent.mark_last_known();
            }
        }
        self.subagents_changed();
        self.hand_over().await;
    }

    /// Sends the agent `id` everything that waits for it, as one message, so
    /// that its next result answers all of it. `memory` goes in front of a
    /// Harness's first. One that exited is left to the end of its events, which
    /// says why.
    async fn brief_agent(&mut self, id: &str, mut memory: Option<String>) {
        let Some(agent) = self.agents.get_mut(id) else {
            return;
        };
        let Some(stint) = &mut agent.stint else {
            return;
        };
        let Slot::Running(session) = &mut stint.slot else {
            return;
        };
        let text = mem::take(&mut stint.messages).join("\n\n");
        let sent = send_with_memory(&mut memory, &text, |outbound| async move {
            session.send_user_message(&outbound).await
        });
        match sent.await {
            Ok(_prefix) => agent.resumable |= agent.harness == Harness::ClaudeCode,
            Err(SessionError::Exited) => {}
            Err(error) => {
                let reason = format!("It couldn't be told its work: {}", describe(&error));
                self.agent_ended(id, End::Failed(reason.into())).await;
            }
        }
    }

    /// Takes in `event`, which the Harness of the agent `id` sent. Its
    /// messages and calls are recorded under the call it runs under, and what
    /// it asks goes the way the Task's own `claude`'s does.
    async fn agent_event(&mut self, id: &str, event: ClaudeEvent) {
        let Some(call) = self.agents.call_of(id) else {
            return;
        };
        let is_own = matches!(
            &event,
            ClaudeEvent::Assistant(message) if message.parent_tool_use_id.is_none()
        );
        match relabeled(event, id, &call) {
            ClaudeEvent::Assistant(message) => self.agent_wrote(id, &message, is_own).await,
            ClaudeEvent::User(message) => self.agent_heard(id, &message).await,
            ClaudeEvent::PermissionRequest(request) => {
                if self.decides_server_of(id, &request).await {
                    self.on_permission(request, None).await;
                }
            }
            ClaudeEvent::ToolGate(request) => {
                if self.decides_server_of(id, &request).await {
                    self.on_tool_gate(request).await;
                }
            }
            ClaudeEvent::Question(request) => self.on_question(request, Some(id)),
            ClaudeEvent::PermissionCancelled(request) => {
                self.permission_cancelled(&request, Some(id)).await;
            }
            ClaudeEvent::Result(result) => self.agent_answered(id, &result).await,
            ClaudeEvent::Failure(failure) => {
                if let Some(stint) = self.agents.stint_mut(id) {
                    stint.heard.failure(failure);
                }
            }
            other => {
                tracing::trace!(task = %self.task.id(), agent = id, event = ?other, "not recorded");
            }
        }
    }

    /// Records `message`, which the agent `id` wrote, or a Subagent of its
    /// Harness unless it `is_own`, and notes the files its calls may write. One
    /// of its own that says what went wrong in an answer's place waits for the
    /// result, whose failure says the same.
    async fn agent_wrote(&mut self, id: &str, message: &AssistantMessage, is_own: bool) {
        let home = self.shared.layout.home().to_owned();
        let mut activities = record::assistant_activities(self.task.id(), message);
        if let Some(stint) = self.agents.stint_mut(id) {
            if is_own {
                activities = stint.heard.wrote(message, activities);
                let said = text_in(&message.message.content);
                if message.error.is_none() && !said.trim().is_empty() {
                    stint.said = Some(said);
                }
            }
            let directory = stint.place.working_directory.clone().unwrap_or(home);
            for block in &message.message.content {
                if let ContentBlock::ToolUse {
                    id, name, input, ..
                } = block
                {
                    stint
                        .outputs
                        .call_started(id, name, input, &directory)
                        .await;
                }
            }
        }
        self.record_activities(activities).await;
    }

    /// Records the results in `message` of calls the agent `id` made, with
    /// the files they wrote. A replay only says that its Harness took a
    /// message.
    async fn agent_heard(&mut self, id: &str, message: &UserMessage) {
        if message.is_replay() {
            if let Some(agent) = self.agents.get_mut(id) {
                agent.resumable |= message.was_kept();
            }
            return;
        }
        let task = self.task.id();
        let activities = record::user_activities(task, message);
        let mut activities = self.with_refusals(activities);
        for block in &message.message.content {
            let ContentBlock::ToolResult {
                tool_use_id,
                is_error,
                ..
            } = block
            else {
                continue;
            };
            self.allowances.remove(tool_use_id);
            if let Some(stint) = self.agents.stint_mut(id)
                && let Some(output) = stint.outputs.call_finished(tool_use_id, *is_error).await
            {
                activities.push(TaskActivity::OutputRecorded { task, output });
            }
        }
        keep_read_pictures(&self.shared.layout.media_cache(task), message).await;
        self.record_activities(activities).await;
    }

    /// Decides about what `request`, the agent `id`'s, reaches that the
    /// catalog didn't know as the agent's Harness started: as the Task's
    /// Connectors say, before the call itself is decided about. Returns whether
    /// the call can be. One that they don't settle, or that came while they
    /// can't be read, is refused here.
    async fn decides_server_of(&mut self, id: &str, request: &PermissionRequest) -> bool {
        let connectors = self.caller(Some(id)).connectors;
        let Some(reached) = connectors.undecided_by(&request.tool_name, &request.input) else {
            return true;
        };
        let task = self.task.clone();
        let layers = self
            .shared
            .store
            .read(move |reader| connectors::task_layers(reader, &task))
            .await;
        let refusal = match (layers, reached) {
            (Err(error), _) => {
                tracing::warn!(task = %self.task.id(), agent = id, %error, "couldn't read the Task's Connectors; refusing an agent's call to what is new");
                Some(UNDECIDED)
            }
            (Ok(layers), Undecided::Server(server)) => {
                let prefixes = vec![mcp_tool_prefix(ConnectorName::as_str(&server))];
                if let Some(stint) = self.agents.stint_mut(id) {
                    let connectors = &mut stint.place.connectors;
                    connectors.decide(vec![(server, prefixes)], &layers);
                }
                None
            }
            (Ok(layers), Undecided::EveryServer) => {
                (!connectors::allow_the_others(&layers)).then_some(NAME_A_SERVER)
            }
            (Ok(layers), Undecided::CodexApp) => {
                (!layers.iter().all(ConnectorChoices::is_empty)).then_some(UNKNOWN_APP)
            }
        };
        if let Some(message) = refusal {
            self.refuse_unasked(request, message).await;
        }
        refusal.is_none()
    }

    /// The agent `id` ended its turn with `result`. What was written to it
    /// meanwhile starts its next one; without any, this is its answer.
    async fn agent_answered(&mut self, id: &str, result: &TurnResult) {
        let Some(agent) = self.agents.get_mut(id) else {
            return;
        };
        agent.resumable = true;
        let name = agent.harness.agent();
        let Some(stint) = &mut agent.stint else {
            return;
        };
        let said = match stint.heard.finish(result, name) {
            Ok(said) => said,
            Err(failed) => {
                stint.answers.extend(answer_beside(&failed, result));
                self.agent_ended(id, End::Failed(failed)).await;
                return;
            }
        };
        let answer = result
            .result
            .clone()
            .filter(|text| !text.trim().is_empty())
            .or_else(|| stint.said.take());
        let is_done = stint.messages.is_empty();
        if !is_done {
            stint.answers.extend(answer.clone());
            stint.said = None;
        }
        self.record_activities(said).await;
        if is_done {
            let answer = answer.unwrap_or_else(|| NO_ANSWER.to_owned());
            self.agent_ended(id, End::Done(answer)).await;
        } else {
            self.brief_agent(id, None).await;
        }
    }

    /// The Harness of the agent `id` exited before it answered.
    async fn agent_exited(&mut self, id: &str) {
        let Some(agent) = self.agents.get_mut(id) else {
            return;
        };
        let name = agent.harness.agent();
        let Some(stint) = &mut agent.stint else {
            return;
        };
        let Slot::Running(mut session) = mem::replace(&mut stint.slot, Slot::Stopped) else {
            return;
        };
        let (why, crash) = match session.stop().await {
            Ok(exit) => (
                plain_text(&exit_summary(exit.code, &exit.stderr)),
                FailureCause::said_last(TurnFailure::Crash { exit: exit.code }, &exit.stderr),
            ),
            Err(error) => {
                let said = describe(&error);
                let crash = FailureCause::said(TurnFailure::Crash { exit: None }, &said);
                (said, crash)
            }
        };
        drop(session);
        let reason = format!("{name} stopped before it was done. ({why})");
        let failed = stint.heard.settle(reason, crash);
        self.agent_ended(id, End::Failed(failed)).await;
    }
}

/// The answer in `result` that the message of `failed` doesn't give: a turn
/// stopped after its answer still has one for whoever started the agent.
fn answer_beside(failed: &Failed, result: &TurnResult) -> Option<String> {
    result
        .result
        .clone()
        .filter(|answer| {
            !result.is_error && !result.subtype.is_error() && *answer != failed.message
        })
        .filter(|answer| !answer.trim().is_empty())
}
