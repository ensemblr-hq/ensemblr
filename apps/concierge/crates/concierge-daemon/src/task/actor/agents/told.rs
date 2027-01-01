//! What the Task's agent reads about the agents it starts.

use concierge_protocol::ModelOption;

use concierge_core::Harness;

use super::{Agent, End};

/// The value that stands for a Harness's own pick among its models.
const DEFAULT_MODEL: &str = "default";

/// What the call that began a stint is answered when the stint was stopped while
/// its Harness still started.
pub(super) const NEVER_STARTED: &str = "The agent was stopped before it started.";

/// What `wait_for_agents` is answered when there is nobody to wait for.
pub(super) const NOBODY_WORKS: &str = "No agent is at work in this Task.";

/// Why a Subagent of the Task's own Harness can't use the tools.
pub(in crate::task::actor) const ONE_LEVEL: &str = "Only the Task's own agent starts and steers \
     agents, and you are a subagent of it. Say in your answer what you would hand to one.";

/// Why a call that the Task's agent and a Subagent of its Harness both made, in
/// the same words, is refused.
pub(super) const SAME_CALL: &str = "This Task's agent and one of its subagents made this very call \
     at the same time, so Concierge can't tell which of you asks. Only the Task's own agent starts \
     and steers agents. If that is you, change the wording and call again.";

/// Why no agent starts while a change to what the Task can do waits.
pub(super) const AFTER_THIS_TURN: &str = "The user just gave this Task more to work with. That \
     starts with your next turn, and so do new agents. Finish this turn without starting any.";

/// What the call that began a stint of `agent` is answered once its Harness
/// runs.
pub(super) fn started(agent: &Agent) -> String {
    let model = agent
        .model
        .as_ref()
        .map_or_else(String::new, |model| format!(" with {model}"));
    format!(
        "{} works on {}{model} now, while you go on. Call wait_for_agents for its answer, or end \
         your turn: the answer then reaches you in a message.",
        agent.id, agent.harness
    )
}

/// What a message for `agent` is answered while it works.
pub(super) fn queued(agent: &Agent) -> String {
    format!(
        "{} reads this once its current turn is over, and goes on from there. You get one answer \
         for all of it.",
        agent.id
    )
}

/// How a stint of `agent` ended as `how`, with its answer. One that ended
/// before the work it is on now says so.
pub(super) fn ended(agent: &Agent, how: &End) -> String {
    let when = if agent.stint.is_some() {
        "From before your last message to it: "
    } else {
        ""
    };
    let name = format!(
        "{when}{} ({}, “{}”)",
        agent.id, agent.harness, agent.description
    );
    match how {
        End::Done(answer) => format!("{name} is done. Its answer:\n\n{answer}"),
        End::Failed(failed) => format!("{name} failed: {}", failed.message),
        End::Stopped => format!("{name} was stopped before it was done."),
    }
}

/// What the message that hands over how agents ended opens with.
const HAND_OVER: &str = "This message is from Concierge, not from the user. Work you gave to \
     agents has ended:";

/// The message that hands over `endings`, what [`ended`] says of agents that
/// ended while the Task's agent had no turn.
pub(super) fn handed_over(endings: &str) -> String {
    format!("{HAND_OVER}\n\n{endings}\n\nGo on from here, and tell the user what came of it.")
}

/// Whether `text` is a message of [`handed_over`].
pub(in crate::task::actor) fn is_hand_over(text: &str) -> bool {
    text.contains(HAND_OVER)
}

/// Why an agent isn't started while `most` of them work.
pub(super) fn too_many(most: usize) -> String {
    format!(
        "{most} agents work in this Task already, and that is the most at once. Wait for one to \
         end with wait_for_agents, then call this again."
    )
}

/// Why no agent is started on another Harness than `own`, the Task's.
pub(super) fn own_harness_only(own: Harness) -> String {
    format!(
        "The user turned \"Cross-Harness orchestration\" off in Concierge's settings, so agents \
         in this Task run on {own} only. Leave `harness` out."
    )
}

/// Why no agent is started on `harness`, which this computer doesn't have.
pub(super) fn not_installed(harness: Harness) -> String {
    format!("{harness} isn't installed on this computer. list_harnesses says what is.")
}

/// Why a call that names the agent `id` does nothing.
pub(super) fn unknown(id: &str) -> String {
    format!("There's no agent {id:?} in this Task. Use an id that start_agent gave you.")
}

/// Why `harness` isn't given the model `model`, when it offers `offered`.
pub(super) fn not_offered(harness: Harness, model: &str, offered: &[ModelOption]) -> String {
    if picks(offered).next().is_none() {
        return format!(
            "{harness} hasn't said which models it has yet. Leave `model` out to use its default."
        );
    }
    let names: Vec<&str> = picks(offered).map(|model| model.value.as_str()).collect();
    format!(
        "{harness} doesn't offer the model {model:?}. It offers: {}.",
        names.join(", ")
    )
}

/// One line of `list_harnesses`: `harness`, whether it is the Task's `own`,
/// and the models in `offered`, or that it isn't `installed`.
pub(super) fn harness_line(
    harness: Harness,
    own: Harness,
    installed: bool,
    offered: &[ModelOption],
) -> String {
    let word = harness.word();
    if !installed {
        return format!("- {word}: {harness} isn't installed on this computer.");
    }
    let whose = if harness == own {
        ", this Task's own"
    } else {
        ""
    };
    let models: Vec<String> = picks(offered).map(model_name).collect();
    if models.is_empty() {
        return format!("- {word}: {harness}{whose}. It hasn't said which models it has yet.");
    }
    format!("- {word}: {harness}{whose}. Models: {}.", models.join(", "))
}

/// The models among `offered` that can be asked for by name.
pub(super) fn picks(offered: &[ModelOption]) -> impl Iterator<Item = &ModelOption> {
    offered.iter().filter(|model| model.value != DEFAULT_MODEL)
}

/// What `list_harnesses` calls `model`: the value to ask for it with, then
/// its name when that says more, and whether it is the default.
fn model_name(model: &ModelOption) -> String {
    let named = !model.display_name.is_empty() && model.display_name != model.value;
    let notes: Vec<&str> = [
        named.then_some(model.display_name.as_str()),
        model.is_default.then_some("the default"),
    ]
    .into_iter()
    .flatten()
    .collect();
    if notes.is_empty() {
        model.value.clone()
    } else {
        format!("{} ({})", model.value, notes.join(", "))
    }
}
