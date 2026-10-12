//! The catalog probe: a short-lived `claude` that only reports its MCP
//! servers, so the catalog keeps every definition fresh (ADR 0056).
//!
//! A Task's `claude` reports the Programs on this computer the daemon runs
//! for it as Concierge defined them, so their own command, arguments and
//! environment never refresh from it, and a Program the user removed never
//! leaves the catalog. A probe starts `claude` at Full access in a working
//! directory, with no sandbox and nothing of Concierge's in place of the
//! user's servers, leaves out only what the defaults turn off, asks for
//! `mcp_status` after the handshake, folds the answer in as that `claude`'s
//! and stops it. It never sends a message, so it costs no API usage.
//!
//! The daemon probes the home directory once Claude Code checks out after
//! it starts, and a Task's working directory in the background when its
//! `claude` starts with hosted Programs and that directory wasn't probed in
//! the last [`PROBE_EVERY`]. One probe runs at a time; a probe that fails is
//! logged and forgotten.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use concierge_claude::{
    AuthStatus, Backend as _, CliVersion, McpServerState, McpServerStatus, Session as _,
    SessionError, SessionStart, SpawnSettings, StartError,
};
use tokio::time::{Instant, sleep, timeout};

use super::{Plan, Reporter, for_defaults, refresh};
use crate::describe::describe;
use crate::registry::Shared;
use crate::store::StoreFailure;

/// How long a directory's probe stays fresh: a Task that starts with
/// hosted Programs in it within this time starts no other.
pub(crate) const PROBE_EVERY: Duration = Duration::from_mins(10);

/// How long a probe's `claude` gets to start and finish its handshake.
const START_PATIENCE: Duration = Duration::from_secs(60);

/// How long a probe waits for its servers to finish starting, from the end
/// of the handshake; past it, the ones still starting are folded in as
/// starting.
const SETTLE_PATIENCE: Duration = Duration::from_secs(30);

/// How long a probe waits between two questions while servers start.
const ASK_AGAIN: Duration = Duration::from_millis(500);

/// Whether the daemon probes, which directories it probed when, and
/// whether a probe runs now.
#[derive(Debug, Default)]
pub(crate) struct CatalogProbes {
    enabled: bool,
    state: Mutex<ProbeState>,
}

#[derive(Debug, Default)]
struct ProbeState {
    running: bool,
    last: HashMap<PathBuf, Instant>,
}

impl CatalogProbes {
    /// Probes when `enabled`, never otherwise.
    pub(crate) fn new(enabled: bool) -> Self {
        Self {
            enabled,
            state: Mutex::default(),
        }
    }

    /// Whether a probe of `directory` starts at `now`, and marks it started
    /// when it does: never while another runs, and, unless `forced`, not
    /// within [`PROBE_EVERY`] of the last probe of `directory`.
    fn begin(&self, directory: &Path, now: Instant, forced: bool) -> bool {
        if !self.enabled {
            return false;
        }
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let fresh = state
            .last
            .get(directory)
            .is_some_and(|last| now.saturating_duration_since(*last) < PROBE_EVERY);
        if state.running || (fresh && !forced) {
            return false;
        }
        state.running = true;
        state.last.insert(directory.to_owned(), now);
        true
    }

    /// The probe that [`CatalogProbes::begin`] started ended.
    fn end(&self) {
        self.state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .running = false;
    }
}

/// Probes the home directory in the background once the daemon's `claude`
/// checks out: recent enough, and signed in.
pub(crate) fn probe_after_start(shared: &Arc<Shared>) {
    if !shared.probes.enabled {
        return;
    }
    let Some(backend) = shared.backend.clone() else {
        return;
    };
    let shared = Arc::clone(shared);
    tokio::spawn(async move {
        let cli = backend.cli();
        let (version, auth) = tokio::join!(cli.version(), cli.auth_status());
        let ready = version
            .as_ref()
            .is_ok_and(|version| !CliVersion::is_outdated(*version))
            && matches!(auth, Ok(AuthStatus::LoggedIn(_)));
        if !ready {
            tracing::info!(
                "not probing Claude Code's MCP servers: it isn't installed, recent enough and signed in yet"
            );
            return;
        }
        let home = shared.layout.home().to_owned();
        run(&shared, home, true).await;
    });
}

/// Probes `working_directory` in the background, where a Task's `claude`
/// just started with hosted Programs, unless it was probed lately or a
/// probe runs. Never holds the launch up.
pub(crate) fn probe_after_launch(shared: &Arc<Shared>, working_directory: &Path) {
    if !shared.probes.enabled {
        return;
    }
    let shared = Arc::clone(shared);
    let directory = working_directory.to_owned();
    tokio::spawn(async move { run(&shared, directory, false).await });
}

/// Runs one probe of `directory`, if [`CatalogProbes::begin`] lets it.
async fn run(shared: &Shared, directory: PathBuf, forced: bool) {
    if shared.is_stopping() || !shared.probes.begin(&directory, Instant::now(), forced) {
        return;
    }
    let started = Instant::now();
    match probe(shared, &directory).await {
        Ok(servers) => tracing::info!(
            directory = %directory.display(),
            servers,
            took_ms = started.elapsed().as_millis(),
            "probed Claude Code's MCP servers"
        ),
        Err(error) => tracing::info!(
            directory = %directory.display(),
            error = %describe(&error),
            "couldn't probe Claude Code's MCP servers"
        ),
    }
    shared.probes.end();
}

/// Why a probe found nothing out.
#[derive(Debug, thiserror::Error)]
enum ProbeError {
    #[error("there is no claude to start")]
    NoClaude,
    #[error("couldn't read the catalog")]
    Store(#[from] StoreFailure),
    #[error("claude didn't start")]
    Start(#[from] StartError),
    #[error("claude didn't start in time")]
    StartTimedOut,
    #[error("claude didn't report its MCP servers")]
    Status(#[from] SessionError),
    #[error("the daemon is stopping")]
    Stopping,
}

/// Starts a `claude` in `directory` as the module says, folds its report
/// into the catalog and stops it. Returns how many servers it reported.
async fn probe(shared: &Shared, directory: &Path) -> Result<usize, ProbeError> {
    let backend = shared.backend.as_ref().ok_or(ProbeError::NoClaude)?;
    let plan = for_defaults(shared, directory).await?;
    let settings = settings(directory, &plan);
    let mut session = timeout(
        START_PATIENCE,
        backend.start(&settings, SessionStart::new_session()),
    )
    .await
    .map_err(|_| ProbeError::StartTimedOut)??;
    let report = settled(&mut session).await;
    if let Err(error) = session.stop().await {
        tracing::debug!(error = %describe(&error), "the probe's claude didn't stop cleanly");
    }
    let servers = report?;
    if shared.is_stopping() {
        return Err(ProbeError::Stopping);
    }
    let reporter = Reporter {
        working_directory: directory.to_owned(),
        denied: plan.denied,
        overridden: Vec::new(),
        known: true,
    };
    refresh(shared, &servers, &reporter).await;
    Ok(servers.len())
}

/// What a probe's `claude` in `directory` starts with: Claude Code's own
/// setup with what the defaults turn off left out, nothing else.
fn settings(directory: &Path, plan: &Plan) -> SpawnSettings {
    let denied = Plan {
        denied: plan.denied.clone(),
        ..Plan::default()
    };
    SpawnSettings {
        settings: denied.settings().map(|settings| settings.to_string()),
        ..SpawnSettings::new(directory)
    }
}

/// The servers `session` reports once none is still starting, or as they
/// are when [`SETTLE_PATIENCE`] runs out.
async fn settled<S: concierge_claude::Session>(
    session: &mut S,
) -> Result<Vec<McpServerStatus>, SessionError> {
    let deadline = Instant::now() + SETTLE_PATIENCE;
    loop {
        let servers = session.request_mcp_status()?.await?;
        let starting = servers
            .iter()
            .any(|server| server.state == McpServerState::Pending);
        if !starting || Instant::now() + ASK_AGAIN >= deadline {
            return Ok(servers);
        }
        sleep(ASK_AGAIN).await;
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use concierge_core::ConnectorName;
    use tokio::time::Instant;

    use super::{CatalogProbes, PROBE_EVERY, Plan, settings};

    #[test]
    fn a_directory_is_probed_again_only_after_a_while_and_one_probe_runs_at_a_time() {
        let probes = CatalogProbes::new(true);
        let now = Instant::now();
        let work = Path::new("/work");

        assert!(probes.begin(work, now, false));
        // Another runs: nothing else starts, forced or not.
        assert!(!probes.begin(Path::new("/elsewhere"), now, false));
        assert!(!probes.begin(Path::new("/elsewhere"), now, true));
        probes.end();
        assert!(!probes.begin(work, now + PROBE_EVERY / 2, false));
        assert!(probes.begin(Path::new("/elsewhere"), now, false));
        probes.end();
        assert!(probes.begin(work, now + PROBE_EVERY, false));
        probes.end();
        assert!(probes.begin(work, now + PROBE_EVERY, true));
        probes.end();

        assert!(!CatalogProbes::new(false).begin(work, now, true));
    }

    #[test]
    fn a_probes_claude_leaves_out_what_the_defaults_turn_off_and_nothing_else() {
        let plan = Plan {
            denied: vec![ConnectorName::new("linear").unwrap()],
            ask_first: vec![ConnectorName::new("rea").unwrap()],
            ports: vec![2587],
            ..Plan::default()
        };

        let probing = settings(Path::new("/home/ada"), &plan);

        assert_eq!(
            probing.settings.as_deref(),
            Some(r#"{"deniedMcpServers":[{"serverName":"linear"}]}"#)
        );
        assert_eq!(probing.working_directory, Path::new("/home/ada"));
        assert!(probing.mcp_configs.is_empty() && probing.wrapper.is_none());
        assert_eq!(probing.append_system_prompt, None);
        assert_eq!(
            settings(Path::new("/home/ada"), &Plan::default()).settings,
            None
        );
    }
}
