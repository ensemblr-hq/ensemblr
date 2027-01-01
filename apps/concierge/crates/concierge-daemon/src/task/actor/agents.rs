//! The agents the Task's agent starts on any Harness (ADR 0326).
//!
//! An agent is a Harness process of its own, at most at the Task's Access,
//! that the actor owns beside the Task's `claude`. It works in stints: the call
//! that starts it begins one, and so does a follow-up once it ended. A stint is
//! a Subagent of its call in the history, and its answer is that call's
//! result. Its process ends with the stint; a follow-up resumes its session.
//!
//! `asks` answers the tools, `stints` starts agents, follows them and ends
//! them, `relabel` makes what an agent's Harness says the Task's, and `told`
//! is what the Task's agent reads about them. How a stint ended goes to a call
//! that waits for it, or to the Task's agent in a message once it has no turn.
//! The Task stays at work until then.

mod asks;
mod ends;
mod relabel;
mod stints;
mod told;

use std::collections::{HashMap, HashSet};
use std::future::poll_fn;
use std::mem;
use std::path::PathBuf;
use std::pin::Pin;
use std::task::Poll;

use concierge_core::{AccessLevel, FailureCause, Harness, Model, SessionId};
use concierge_protocol::{PromptAgent, RunningSubagent};
use ensemblr_harness::{AssistantMessage, ContentBlock, Session, UserMessage};
use serde_json::Value;
use tokio::sync::{oneshot, watch};

pub(super) use told::{ONE_LEVEL, is_hand_over};

use super::subagents::Subagents;
use super::{Actor, Signal, Slot, next_signal};
use crate::agents::{Answer, SEND_TOOL, SERVER_NAME, START_TOOL};
use crate::connectors::{self, Launched};
use crate::task::failed::{Failed, Heard};
use crate::task::launch::Given;
use crate::task::outputs::Outputs;
use crate::task::{AgentLine, Sandboxed};

/// How many agents run at once in one Task.
const AT_ONCE: usize = 4;

/// The agents of the Task that this daemon started, in the order they
/// started.
#[derive(Debug, Default)]
pub(super) struct Agents {
    known: Vec<Agent>,
    /// The number in the newest one's id.
    started: u32,
    /// How often an agent was set to work in the Task, as far as this actor
    /// knows: in the history it started from, by another Machine since, or here.
    set_to_work: u32,
    /// The calls in the history that may start a stint and started none yet,
    /// oldest first.
    calls: Vec<Called>,
    /// The calls that started a stint and haven't had their own result, which
    /// only says so.
    launching: HashSet<String>,
    /// Why the agents whose Harness couldn't start failed, by the call that
    /// began their stint. The Task's Harness writes that call's result, so the
    /// cause waits here for it.
    unstarted: HashMap<String, FailureCause>,
    /// The calls that wait for agents to end.
    waiting: Vec<Waiter>,
}

/// An agent, at work or not.
#[derive(Debug)]
struct Agent {
    /// What the Task's agent calls it.
    id: String,
    harness: Harness,
    /// The model it was started on, `None` for its Harness's default.
    model: Option<Model>,
    /// A few words on its work.
    description: String,
    /// Its Harness's session.
    session: SessionId,
    /// The folder its Harness keeps its state in.
    state: PathBuf,
    /// Whether its Harness took a message, so its session can be resumed.
    resumable: bool,
    /// What it works on now.
    stint: Option<Stint>,
    /// How its last stint ended, after those before it that the Task's agent
    /// doesn't know of yet.
    endings: Vec<Ended>,
    /// The processes of its stints so far, on their way out. Its session is
    /// free again once they are gone.
    leaving: Option<Leaving>,
}

/// Processes of one agent on their way out, and what they ran in. It stays
/// true however often it is asked, so that no stint can lose it.
#[derive(Debug, Clone)]
pub(super) struct Leaving(watch::Receiver<()>);

impl Leaving {
    /// Returns once they are gone.
    pub(super) async fn gone(mut self) {
        let _nobody_left = self.0.changed().await;
    }
}

/// How a stint ended, and what the Task's agent knows of that.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Ended {
    how: End,
    told: Told,
}

/// How far the word of how a stint ended got.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Told {
    /// Nobody told the Task's agent yet, and the Task is at work until then.
    No,
    /// It is in a message on its way to the Task's agent.
    OnItsWay,
    /// No Harness could start to hear it, so it goes with the next message or
    /// the next call that waits. The Task isn't at work for it.
    Kept,
    /// The Task's agent knows, or is to hear it only when it asks.
    Yes,
}

/// How a stint ended.
#[derive(Debug, Clone, PartialEq, Eq)]
enum End {
    /// With this answer.
    Done(String),
    /// With a failure.
    Failed(Failed),
    /// Stopped by the user or the Task's agent.
    Stopped,
}

/// A piece of work an agent is on.
#[derive(Debug)]
struct Stint {
    /// The call it runs under.
    call: String,
    /// Its Harness.
    slot: Slot,
    /// What it still has to be told, oldest first.
    messages: Vec<String>,
    /// Where the call that began the stint hears that it started.
    started: Option<oneshot::Sender<Answer>>,
    /// What its Harness said of why its turn is failing, before the result.
    heard: Heard,
    /// The last thing it said.
    said: Option<String>,
    /// What it answered before a message that came while it worked, oldest
    /// first. The Task's agent gets one answer for all of it.
    answers: Vec<String>,
    /// What its Harness runs with, once it runs.
    place: Place,
    /// The file tools it called and has no result of.
    outputs: Outputs,
}

/// What a Harness runs with.
#[derive(Debug, Default)]
struct Place {
    connectors: Launched,
    working_directory: Option<PathBuf>,
    level: Option<AccessLevel>,
    /// The Folders it was started with, as this Machine has them.
    folders: Vec<Given>,
    /// Dropped once the process has stopped.
    sandbox: Option<Sandboxed>,
}

/// A call to one of the tools that start work, as the history has it.
#[derive(Debug)]
struct Called {
    call: String,
    /// The call of the Harness's own Subagent that makes it, or `None` for the
    /// Task's agent.
    by: Option<String>,
    tool: &'static str,
    input: Value,
}

/// A call that waits until one of these agents ends.
#[derive(Debug)]
struct Waiter {
    agents: Vec<String>,
    answer: oneshot::Sender<Answer>,
}

/// What decides about a call: what the Harness that makes it runs with.
#[derive(Debug, Clone, Copy)]
pub(super) struct Caller<'a> {
    pub(super) harness: Harness,
    pub(super) connectors: &'a Launched,
    pub(super) working_directory: Option<&'a PathBuf>,
    pub(super) level: Option<AccessLevel>,
}

impl Agents {
    /// None yet, for a Task in whose history agents were set to work `started`
    /// times. The Task's agent may remember those, so no new one gets the id of
    /// one.
    pub(super) fn after(started: u32) -> Self {
        Self {
            started,
            set_to_work: started,
            ..Self::default()
        }
    }

    /// The history now has agents set to work `started` times, some of them
    /// perhaps on another Machine: see [`Agents::after`]. Once another Machine
    /// started any, an id may be one of its agents' too, as both number on from
    /// the same history while they are apart. So those here that are done and
    /// told of are forgotten, and no message meant for the other's reaches them.
    pub(super) fn number_on_from(&mut self, started: u32) {
        if started > self.set_to_work {
            self.known.retain(|agent| {
                agent.stint.is_some() || agent.endings.iter().any(Ended::is_untold)
            });
            self.set_to_work = started;
        }
        self.started = self.started.max(started);
    }

    /// Whether one works, or how one ended still has to reach the Task's
    /// agent. One that was stopped reaches it only along with another.
    pub(super) fn is_busy(&self) -> bool {
        self.is_running() || self.owes_answers()
    }

    /// Whether one works.
    pub(super) fn is_running(&self) -> bool {
        self.known.iter().any(|agent| agent.stint.is_some())
    }

    /// The stints under way, each by its call, in the order of their agents.
    pub(super) fn running(&self) -> impl Iterator<Item = RunningSubagent> {
        self.stints().map(|(_, stint)| RunningSubagent {
            call: stint.call.clone(),
            stoppable: true,
        })
    }

    /// The Folders the agents at work were started with.
    pub(super) fn folders(&self) -> impl Iterator<Item = &Given> {
        self.stints().flat_map(|(_, stint)| &stint.place.folders)
    }

    /// Whether the Harness of one is still starting, so what it starts with
    /// isn't known yet.
    pub(super) fn is_starting(&self) -> bool {
        self.stints()
            .any(|(_, stint)| matches!(stint.slot, Slot::Starting(_)))
    }

    /// The agent that works under the call `call`.
    pub(super) fn working_under(&self, call: &str) -> Option<String> {
        self.stints()
            .find(|(_, stint)| stint.call == call)
            .map(|(agent, _)| agent.id.clone())
    }

    /// Whether `id` is one of these agents, at work or not.
    pub(super) fn has(&self, id: &str) -> bool {
        self.known.iter().any(|agent| agent.id == id)
    }

    /// Whether the agent `id` works.
    pub(super) fn runs_as(&self, id: &str) -> bool {
        self.stints().any(|(agent, _)| agent.id == id)
    }

    /// The call the agent `id` works under.
    pub(super) fn call_of(&self, id: &str) -> Option<String> {
        self.stints()
            .find(|(agent, _)| agent.id == id)
            .map(|(_, stint)| stint.call.clone())
    }

    /// Who a prompt of the agent `id` says is asking.
    pub(super) fn asking(&self, id: &str) -> Option<PromptAgent> {
        self.stints()
            .find(|(agent, _)| agent.id == id)
            .map(|(agent, stint)| PromptAgent {
                call: stint.call.clone(),
                description: Some(agent.description.clone()),
                harness: agent.harness,
            })
    }

    /// Every agent at work, with what it works on.
    fn stints(&self) -> impl Iterator<Item = (&Agent, &Stint)> {
        self.known
            .iter()
            .filter_map(|agent| agent.stint.as_ref().map(|stint| (agent, stint)))
    }

    /// The agent `id`.
    fn get(&self, id: &str) -> Option<&Agent> {
        self.known.iter().find(|agent| agent.id == id)
    }

    /// The agent `id`, to change.
    fn get_mut(&mut self, id: &str) -> Option<&mut Agent> {
        self.known.iter_mut().find(|agent| agent.id == id)
    }

    /// What the agent `id` works on, to change.
    fn stint_mut(&mut self, id: &str) -> Option<&mut Stint> {
        self.get_mut(id)?.stint.as_mut()
    }

    /// The running session of the agent `id`.
    fn session_mut(&mut self, id: &str) -> Option<&mut Box<dyn Session>> {
        match &mut self.stint_mut(id)?.slot {
            Slot::Running(session) => Some(session),
            Slot::Starting(_) | Slot::Stopped => None,
        }
    }

    /// Notes the calls in `message`, which `harness` sent, that may start a
    /// stint.
    fn called(&mut self, message: &AssistantMessage, harness: Harness) {
        for block in &message.message.content {
            if let ContentBlock::ToolUse {
                id, name, input, ..
            } = block
                && let Some(tool) = starting_tool(name, harness)
            {
                self.calls.push(Called {
                    call: id.clone(),
                    by: message.parent_tool_use_id.clone(),
                    tool,
                    input: input.clone(),
                });
            }
        }
    }

    /// Takes the oldest noted call of `tool` with these very `arguments`, or
    /// unless it has to be `exact` the oldest of `tool` that the Task's agent
    /// made itself. Returns it.
    fn claim(&mut self, tool: &str, arguments: &Value, exact: bool) -> Option<Called> {
        let same = |called: &Called| called.tool == tool && called.input == *arguments;
        let index = self.calls.iter().position(same).or_else(|| {
            self.calls
                .iter()
                .position(|called| !exact && called.tool == tool && called.by.is_none())
        })?;
        Some(self.calls.remove(index))
    }

    /// Whether the Task's agent and a Subagent of its Harness both made a call
    /// of `tool` with these very `arguments`, so that nothing tells whose a
    /// request is.
    fn is_ambiguous(&self, tool: &str, arguments: &Value) -> bool {
        let made_by = |own: bool| {
            self.calls.iter().any(|called| {
                called.tool == tool && called.input == *arguments && called.by.is_none() == own
            })
        };
        made_by(true) && made_by(false)
    }

    /// The results in `message` came. Returns those that only say that a stint
    /// started, which the history leaves out: the stint's end is the call's
    /// result. A call that started nothing never will.
    fn launches_in(&mut self, message: &UserMessage) -> Vec<String> {
        let answered = message
            .message
            .content
            .iter()
            .filter_map(|block| match block {
                ContentBlock::ToolResult { tool_use_id, .. } => Some(tool_use_id.as_str()),
                _ => None,
            });
        let mut launches = Vec::new();
        for call in answered {
            self.calls.retain(|called| called.call != call);
            launches.extend(self.launching.take(call));
        }
        launches
    }

    /// Why the agent that `call` was to set to work couldn't start, when that is
    /// what its result says. Told once.
    pub(super) fn why_unstarted(&mut self, call: &str) -> Option<FailureCause> {
        self.unstarted.remove(call)
    }

    /// The process of the Task's own Harness is gone, and every call it made
    /// with it.
    pub(super) fn calls_over(&mut self) {
        self.calls.clear();
        self.launching.clear();
        self.unstarted.clear();
        self.waiting.clear();
    }

    /// The turn of the Task's agent is over, and so are its calls. Those of its
    /// Harness's own `subagents` at work go on, to be turned down by name.
    pub(super) fn turn_over(&mut self, subagents: &Subagents) {
        self.calls
            .retain(|called| called.by.as_deref().is_some_and(|by| subagents.runs(by)));
        self.launching.clear();
        self.waiting.clear();
    }

    /// Whether the Task is at work until its agent hears how one ended. One
    /// that was stopped reaches it only along with another.
    pub(super) fn owes_answers(&self) -> bool {
        self.endings()
            .any(|ended| ended.told == Told::No && ended.how != End::Stopped)
    }

    /// Whether how one ended waits to be handed to the Task's agent, what was
    /// kept for its next message included.
    pub(super) fn has_to_hand_over(&self) -> bool {
        self.endings()
            .any(|ended| ended.is_untold() && ended.how != End::Stopped)
    }

    /// How every stint ended that is still remembered.
    fn endings(&self) -> impl Iterator<Item = &Ended> {
        self.known.iter().flat_map(|agent| &agent.endings)
    }

    /// Marks every ending that `which` picks as `told`.
    fn mark(&mut self, which: fn(&Ended) -> bool, told: Told) {
        let endings = self.known.iter_mut().flat_map(|agent| &mut agent.endings);
        for ended in endings.filter(|ended| which(ended)) {
            ended.told = told;
        }
    }

    /// Nobody is told any more how those that ended did, unless the Task's
    /// agent asks. What is on its way to it stays so.
    pub(super) fn forget_endings(&mut self) {
        self.waiting.clear();
        self.mark(Ended::is_untold, Told::Yes);
    }

    /// Says how those of `ids` ended that the Task's agent doesn't know of.
    /// Returns the text, or `None` when it knows of all.
    fn untold(&self, ids: &[String]) -> Option<String> {
        let of_these = self.known.iter().filter(|agent| ids.contains(&agent.id));
        said(of_these, Ended::is_untold)
    }

    /// The Task's agent was told how every stint of the agents `ids` ended.
    fn heard(&mut self, ids: &[String]) {
        for agent in &mut self.known {
            if ids.contains(&agent.id) {
                agent.mark_known();
            }
        }
    }

    /// Puts how every agent ended that the Task's agent still has to hear of
    /// into a message that is handed to it now. One handed to it before is over.
    /// Returns the text, or `None` when there is nothing.
    fn hand(&mut self) -> Option<String> {
        self.handed_over();
        self.mark(Ended::is_untold, Told::OnItsWay);
        said(self.known.iter(), |ended| ended.told == Told::OnItsWay)
    }

    /// The Task's agent read the message that hands over how agents ended, or
    /// the turn it began was stopped.
    pub(super) fn handed_over(&mut self) {
        self.mark(|ended| ended.told == Told::OnItsWay, Told::Yes);
    }

    /// No Harness could start to hear how agents ended, so that is kept for the
    /// next message, and nothing is at work for it.
    pub(super) fn keep_endings(&mut self) {
        self.mark(|ended| ended.told != Told::Yes, Told::Kept);
    }

    /// Answers the calls that have nothing left to wait for: each one whose
    /// agent ended, also when several wait for the same. An answer whose
    /// caller hung up stays untold.
    fn answer_waiting(&mut self) {
        let mut heard = Vec::new();
        for Waiter { agents, answer } in mem::take(&mut self.waiting) {
            if answer.is_closed() {
                continue;
            }
            match self.answer_for(&agents) {
                Some(said) => {
                    if answer.send(Answer::Said(said)).is_ok() {
                        heard.extend(agents);
                    }
                }
                None => self.waiting.push(Waiter { agents, answer }),
            }
        }
        self.heard(&heard);
    }
}

impl Agent {
    /// Notes that a stint of it ended as `how`, which the Task's agent doesn't
    /// know yet.
    fn end(&mut self, how: End) {
        self.endings.retain(|ended| ended.told != Told::Yes);
        self.endings.push(Ended {
            how,
            told: Told::No,
        });
    }

    /// The Task's agent knows how its stints ended.
    fn mark_known(&mut self) {
        for ended in &mut self.endings {
            ended.told = Told::Yes;
        }
    }

    /// The Task's agent knows how its last stint ended.
    fn mark_last_known(&mut self) {
        if let Some(ended) = self.endings.last_mut() {
            ended.told = Told::Yes;
        }
    }
}

impl Ended {
    /// Whether the Task's agent still has to be told.
    fn is_untold(&self) -> bool {
        matches!(self.told, Told::No | Told::Kept)
    }
}

/// Says how the stints of `agents` ended that `which` picks, oldest first for
/// each. Returns the text, or `None` when it picks none.
fn said<'a>(agents: impl Iterator<Item = &'a Agent>, which: fn(&Ended) -> bool) -> Option<String> {
    let endings: Vec<String> = agents
        .flat_map(|agent| {
            let picked = agent.endings.iter().filter(move |ended| which(ended));
            picked.map(move |ended| told::ended(agent, &ended.how))
        })
        .collect();
    (!endings.is_empty()).then(|| endings.join("\n\n"))
}

/// The tool of Concierge's server that `name` is on `harness`, if it is one
/// that can start a stint.
fn starting_tool(name: &str, harness: Harness) -> Option<&'static str> {
    let tool = connectors::tool_of(SERVER_NAME, name, harness)?;
    [START_TOOL, SEND_TOOL]
        .into_iter()
        .find(|starting| *starting == tool)
}

/// The wait for what one agent's Harness says next, with the agent's id.
type NextSignal<'a> = Pin<Box<dyn Future<Output = (String, Signal)> + Send + 'a>>;

/// What an agent's Harness says next, and the agent's id. Cancel safe, like
/// [`next_signal`]: it never ends while none works.
pub(super) async fn next_agent_signal(agents: &mut Agents) -> (String, Signal) {
    let mut signals: Vec<NextSignal<'_>> = agents
        .known
        .iter_mut()
        .filter_map(|agent| {
            let id = agent.id.clone();
            let stint = agent.stint.as_mut()?;
            Some(Box::pin(async move { (id, next_signal(&mut stint.slot).await) }) as _)
        })
        .collect();
    poll_fn(|context| {
        signals
            .iter_mut()
            .find_map(|signal| match signal.as_mut().poll(context) {
                Poll::Ready(said) => Some(Poll::Ready(said)),
                Poll::Pending => None,
            })
            .unwrap_or(Poll::Pending)
    })
    .await
}

impl Actor {
    /// Has the calls made with the running Harness's token reach this actor,
    /// for as long as that Harness runs.
    pub(super) fn connect_agents(&self) {
        if let Some(registration) = &self.agents_launched.registration {
            registration.connect(AgentLine::new(self.me.clone(), registration.launch()));
        }
    }

    /// The running session a request or answer of `agent` goes to: one of
    /// the Task's agents' by its id, or the Task's own `claude`'s for a
    /// Subagent it runs itself and for `None`.
    pub(super) fn session_of(&mut self, agent: Option<&str>) -> Option<&mut Box<dyn Session>> {
        if let Some(agent) = agent.filter(|agent| self.agents.has(agent)) {
            return self.agents.session_mut(agent);
        }
        match &mut self.session {
            Slot::Running(session) => Some(session),
            Slot::Starting(_) | Slot::Stopped => None,
        }
    }

    /// What the Harness behind `agent` runs with, as in
    /// [`Actor::session_of`].
    pub(super) fn caller(&self, agent: Option<&str>) -> Caller<'_> {
        let found = agent.and_then(|id| {
            self.agents
                .stints()
                .find(|(agent, _)| agent.id == id)
                .map(|(agent, stint)| (agent.harness, &stint.place))
        });
        match found {
            Some((harness, place)) => Caller {
                harness,
                connectors: &place.connectors,
                working_directory: place.working_directory.as_ref(),
                level: place.level,
            },
            None => Caller {
                harness: self.task.harness(),
                connectors: &self.connectors,
                working_directory: self.working_directory.as_ref(),
                level: self.launched_level,
            },
        }
    }

    /// Whether the Subagent `agent` names still works: one of the Harness's
    /// own, or one of the Task's agents.
    pub(super) fn is_at_work(&self, agent: &str) -> bool {
        self.subagents.runs_as(agent) || self.agents.runs_as(agent)
    }

    /// Notes the calls in `message`, the Task's own `claude`'s, that may
    /// start an agent.
    pub(super) fn agents_called(&mut self, message: &AssistantMessage) {
        if self.agents_launched.registration.is_some() {
            self.agents.called(message, self.task.harness());
        }
    }

    /// The calls whose results in `message` only say that an agent started.
    pub(super) fn agent_launches(&mut self, message: &UserMessage) -> Vec<String> {
        self.agents.launches_in(message)
    }

    /// Whether the call of `tool` by `agent` is one the Task's agent starts
    /// and steers agents with. It goes ahead: what an agent does is decided
    /// call by call.
    pub(super) fn steers_agents(&self, agent: Option<&str>, tool: &str) -> bool {
        let ours = agent.is_some_and(|agent| self.agents.has(agent));
        !ours
            && self.agents_launched.registration.is_some()
            && connectors::tool_of(SERVER_NAME, tool, self.task.harness())
                .is_some_and(crate::agents::is_tool)
    }

    /// The running Harness was started with other settings for agents than
    /// the user has now, so it starts again before the next message.
    pub(super) fn note_agent_settings(&mut self) {
        if matches!(self.session, Slot::Running(_))
            && self
                .agents_launched
                .is_outdated(self.task.harness(), self.shared.agents.settings())
        {
            self.stale.agents = true;
        }
    }
}

#[cfg(test)]
mod tests;
