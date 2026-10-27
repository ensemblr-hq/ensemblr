//! The control layer's budget (phase 12, ADR 0108: p99 under 5 ms), and
//! phase 11's follow-up: a guarded call timed end to end in the daemon,
//! from its request read to its answer written, not the gate alone. During
//! the load window, 50 fake agents (Sessions on the `control` script) each
//! call `ensemblr_get_workspace_status` once a second through the fake's
//! control calls, so every call goes `/invoke` → the policy → the handler
//! → the answer over real loopback HTTP, beside the streaming and the
//! terminals. The daemon keeps the histogram (`ControlStatus`); this reads
//! it, and stops the agents when the window ends. The window's length is
//! the scenario's. A regular run opens the agents inside it. A soak opens
//! them before warm-up, then starts their second turn inside it.

use std::time::{Duration, Instant};

use ensemblr_client::Client;
use ensemblr_core::followup::Disposition;
use ensemblr_core::{SessionId, WorkspaceId};

use crate::stats::float;
use crate::{BenchError, Budget, Measure, Scenario};

/// The script they play (`apps/ensemblr/bench/scripts/control.jsonl`).
const SCRIPT: &str = "fake/control";

/// The control Sessions a soak prepares before its warm-up baseline.
pub(crate) struct Agents(Vec<SessionId>);

/// Runs the load window of `scenario` with as many agents as it has
/// Sessions calling across `workspaces` (50 in the full scenario): the
/// daemon's p99 over their calls. A window in which no call was answered
/// reads as the whole window, so it misses.
///
/// # Errors
///
/// An agent that doesn't start, or a status the daemon doesn't give.
pub(crate) async fn alongside(
    client: &Client,
    workspaces: &[WorkspaceId],
    scenario: &Scenario,
    prepared: Option<Agents>,
) -> Result<Measure, BenchError> {
    let started = Instant::now();
    let before = status(client).await?.dispatched;
    let agents = match prepared {
        Some(agents) => {
            if let Err(error) = agents.start_measured_turn(client).await {
                agents.interrupt(client).await;
                return Err(error);
            }
            agents
        }
        None => prepare(client, workspaces, scenario).await?,
    };
    tokio::time::sleep(scenario.load.saturating_sub(started.elapsed())).await;
    let after = status(client).await;
    agents.interrupt(client).await;
    let after = after?;
    let p99_ms = if after.dispatched > before {
        float(after.dispatch_p99_us) / 1e3
    } else {
        duration_ms(scenario.load)
    };
    Ok(Measure::new(Budget::ControlP99, p99_ms))
}

fn duration_ms(duration: Duration) -> f64 {
    duration.as_secs_f64() * 1e3
}

/// Opens the scenario's agents, round-robin over `workspaces`.
pub(crate) async fn prepare(
    client: &Client,
    workspaces: &[WorkspaceId],
    scenario: &Scenario,
) -> Result<Agents, BenchError> {
    let count =
        scenario.projects * scenario.workspaces_per_project * scenario.sessions_per_workspace;
    let count = usize::try_from(count).unwrap_or(0);
    let mut agents = Vec::with_capacity(count);
    for workspace in workspaces.iter().cycle().take(count) {
        let summary = client
            .start_session(*workspace, SCRIPT, "go")
            .await
            .map_err(|error| BenchError::Setup(format!("starting a control agent: {error}")))?;
        agents.push(summary.id);
    }
    Ok(Agents(agents))
}

impl Agents {
    /// Starts a second turn in exactly these prepared Sessions.
    async fn start_measured_turn(&self, client: &Client) -> Result<(), BenchError> {
        for agent in &self.0 {
            let disposition = client.send_message(*agent, "go").await.map_err(|error| {
                BenchError::Run(format!(
                    "starting prepared control agent {agent:?}: {error}"
                ))
            })?;
            require_start(*agent, disposition)?;
        }
        Ok(())
    }

    /// Stops exactly these Sessions; one that already stopped is fine.
    async fn interrupt(self, client: &Client) {
        for agent in self.0 {
            let _stopped = client.interrupt_session(agent).await;
        }
    }
}

fn require_start(agent: SessionId, disposition: Disposition) -> Result<(), BenchError> {
    match disposition {
        Disposition::Start => Ok(()),
        other => Err(BenchError::Run(format!(
            "prepared control agent {agent}'s second message was {other:?}, not Start"
        ))),
    }
}

async fn status(client: &Client) -> Result<ensemblr_client::ControlStatus, BenchError> {
    client
        .control_status()
        .await
        .map_err(|error| BenchError::Run(format!("reading the control server's status: {error}")))
}

#[cfg(test)]
mod tests {
    use ensemblr_core::SessionId;
    use ensemblr_core::followup::Disposition;

    use super::require_start;

    #[test]
    fn a_prepared_agent_must_start_a_new_turn() {
        let agent: SessionId = "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d70".parse().unwrap();
        assert!(require_start(agent, Disposition::Start).is_ok());

        let error = require_start(agent, Disposition::Queue).unwrap_err();
        assert!(error.to_string().contains(&agent.to_string()));
        assert!(error.to_string().contains("Queue"));
    }
}
