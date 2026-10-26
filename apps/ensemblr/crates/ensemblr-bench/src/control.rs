//! The control layer's budget (phase 12, ADR 0108: p99 under 5 ms), and
//! phase 11's follow-up: a guarded call timed end to end in the daemon,
//! from its request read to its answer written, not the gate alone. During
//! the load window, 50 fake agents (Sessions on the `control` script) each
//! call `ensemblr_get_workspace_status` once a second through the fake's
//! control calls, so every call goes `/invoke` → the policy → the handler
//! → the answer over real loopback HTTP, beside the streaming and the
//! terminals. The daemon keeps the histogram (`ControlStatus`); this reads
//! it, and stops the agents when the window ends. The window's length is
//! the scenario's: starting the agents is inside it.

use std::time::{Duration, Instant};

use ensemblr_client::Client;
use ensemblr_core::{SessionId, WorkspaceId};

use crate::stats::float;
use crate::{BenchError, Budget, Measure, Scenario};

/// The script they play (`apps/ensemblr/bench/scripts/control.jsonl`).
const SCRIPT: &str = "fake/control";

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
) -> Result<Measure, BenchError> {
    let started = Instant::now();
    let before = status(client).await?.dispatched;
    let count =
        scenario.projects * scenario.workspaces_per_project * scenario.sessions_per_workspace;
    let agents = start(client, workspaces, usize::try_from(count).unwrap_or(0)).await?;
    tokio::time::sleep(scenario.load.saturating_sub(started.elapsed())).await;
    let after = status(client).await?;
    for agent in agents {
        // The window is over; an agent that already stopped is fine.
        let _stopped = client.interrupt_session(agent).await;
    }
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

/// Opens `count` agents, round-robin over `workspaces`.
async fn start(
    client: &Client,
    workspaces: &[WorkspaceId],
    count: usize,
) -> Result<Vec<SessionId>, BenchError> {
    let mut agents = Vec::with_capacity(count);
    for workspace in workspaces.iter().cycle().take(count) {
        let summary = client
            .start_session(*workspace, SCRIPT, "go")
            .await
            .map_err(|error| BenchError::Setup(format!("starting a control agent: {error}")))?;
        agents.push(summary.id);
    }
    Ok(agents)
}

async fn status(client: &Client) -> Result<ensemblr_client::ControlStatus, BenchError> {
    client
        .control_status()
        .await
        .map_err(|error| BenchError::Run(format!("reading the control server's status: {error}")))
}
