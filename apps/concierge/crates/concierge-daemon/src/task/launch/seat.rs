//! Who a Harness is started for, the Task or an agent of its (ADR 0325), and
//! what that leaves it of what the Task has.

use std::path::PathBuf;
use std::sync::Arc;

use concierge_core::{Harness, Task};
use concierge_protocol::AgentSettings;
use ensemblr_bridge::ops::EnsemblrProject;
use ensemblr_harness::SpawnSettings;

use crate::agents::Launched as AgentsLaunched;
use crate::connectors::Plan;
use crate::ensemblr::Attachment as EnsemblrAttachment;
use crate::registry::Shared;
use crate::task::prompt;

/// Who a Harness is started for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Seat {
    /// The Task itself.
    Task,
    /// An agent the Task's agent started (ADR 0325), which gets at most what
    /// the Task has: no tools to start agents, none of its Harness's own
    /// Subagents, no Computer use and no Ensemblr server.
    Agent {
        /// The folder its Harness keeps its state in, no other's.
        state: PathBuf,
        /// The linked Ensemblr Projects that the Harness which started it
        /// reaches.
        projects: Vec<EnsemblrProject>,
    },
}

impl Seat {
    /// The folder a Harness in this seat keeps its state in: its own, or
    /// `of_task`, the Task's.
    pub(super) fn state_or(&self, of_task: PathBuf) -> PathBuf {
        match self {
            Self::Task => of_task,
            Self::Agent { state, .. } => state.clone(),
        }
    }

    /// The linked Ensemblr Projects a Harness in this seat reads and never
    /// writes (ADR 0187): those `attachment`, its own, reaches, and for an
    /// agent, which has none, those of the Harness that started it.
    pub(super) fn linked<'a>(
        &'a self,
        attachment: Option<&'a EnsemblrAttachment>,
    ) -> &'a [EnsemblrProject] {
        match self {
            Self::Task => attachment.map_or(&[], |attachment| &attachment.projects),
            Self::Agent { projects, .. } => projects,
        }
    }

    /// What of `plan`, the Task's, a Harness in this seat gets.
    pub(super) fn holding(&self, plan: Plan) -> Plan {
        let own = *self == Self::Task;
        Plan {
            ensemblr: plan.ensemblr && own,
            agents: plan.agents && own,
            ..plan
        }
    }
}

/// `settings` as `task`'s Harness in `seat` starts with them under `agents`:
/// with its own Subagents or without, and an agent's Codex with a state
/// folder at every Access level, so that no two share one.
pub(super) fn seated(
    settings: SpawnSettings,
    task: &Task,
    seat: &Seat,
    agents: AgentSettings,
) -> SpawnSettings {
    let state_directory = match seat {
        Seat::Agent { state, .. } if task.harness() == Harness::Codex => Some(state.clone()),
        Seat::Agent { .. } | Seat::Task => settings.state_directory.clone(),
    };
    SpawnSettings {
        native_subagents: keeps_subagents(task.harness(), seat, agents),
        state_directory,
        ..settings
    }
}

/// What the Harness in `seat` starts agents with: the settings now, and a
/// token when `plan` gives it the tools (ADR 0325).
pub(super) fn agents_for(shared: &Shared, seat: &Seat, plan: &Plan) -> AgentsLaunched {
    AgentsLaunched {
        settings: shared.agents.settings(),
        registration: (*seat == Seat::Task && plan.agents)
            .then(|| shared.agents.register())
            .flatten()
            .map(Arc::new),
        projects: Vec::new(),
    }
}

/// What a Harness in `seat` that can start agents with `agents` is told about
/// that.
pub(super) const fn told_of_agents(seat: &Seat, agents: &AgentsLaunched) -> prompt::Agents {
    match seat {
        Seat::Agent { .. } => prompt::Agents::Started,
        Seat::Task if agents.registration.is_some() => prompt::Agents::Starts(agents.settings),
        Seat::Task => prompt::Agents::None,
    }
}

/// Whether `harness` in `seat` keeps its own Subagents under `settings`. An
/// agent never does, so that everything that runs has a row in the Task.
pub(super) fn keeps_subagents(harness: Harness, seat: &Seat, settings: AgentSettings) -> bool {
    *seat == Seat::Task && settings.native.of(harness).unwrap_or(true)
}
