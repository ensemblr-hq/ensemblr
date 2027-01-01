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
//! it starts, or once it is signed in when it wasn't then. It probes a
//! Task's working directory in the background once a `claude` that started
//! there with hosted Programs has answered its first `mcp_status`, unless a
//! probe of that directory in the last [`PROBE_EVERY`] already started
//! them. A Task that runs in its own Scratch is probed as the home
//! directory: a Scratch holds nothing of the user's configuration, so every
//! Scratch would otherwise be a directory of its own. One probe runs at a
//! time; a probe that fails is logged and forgotten.
//!
//! The Codex apps come from a `codex` probe (ADR 0096): once the daemon
//! starts, it starts `codex app-server` in the home directory, with no
//! thread, lists the apps of the user's Codex account and folds them in as
//! that `codex`'s. It runs once, beside the `claude` probe and whatever
//! Claude Code's sign-in, and costs no API usage either.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use concierge_core::{ConnectorName, Harness};
use ensemblr_claude::{AuthStatus, is_outdated};
use ensemblr_harness::{
    Backend as _, McpServerState, McpServerStatus, Session as _, SessionError, SessionStart,
    SpawnSettings, StartError,
};
use tokio::time::{Instant, sleep, timeout};

use super::{Plan, Reporter, for_defaults, refresh};
use crate::registry::Shared;
use ensemblr_base::describe;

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

/// How often a forced probe looks again for a probe that runs to end.
const FORCED_WAIT: Duration = Duration::from_secs(1);

/// Whether the daemon probes, which directories it probed lately, and
/// whether a probe runs now.
#[derive(Debug, Default)]
pub(crate) struct CatalogProbes {
    enabled: bool,
    state: Mutex<ProbeState>,
}

#[derive(Debug, Default)]
struct ProbeState {
    running: bool,
    /// The probes of the last [`PROBE_EVERY`], by directory. Older ones
    /// are dropped as the next begins: they no longer hold a probe back.
    last: HashMap<PathBuf, Probed>,
    /// The probe after the daemon started skipped because Claude Code
    /// wasn't ready, so the first check that finds it signed in probes.
    waiting_for_sign_in: bool,
}

/// One probe of a directory.
#[derive(Debug)]
struct Probed {
    at: Instant,
    /// The servers it left out.
    denied: Vec<ConnectorName>,
}

impl CatalogProbes {
    /// Probes when `enabled`, never otherwise.
    pub(crate) fn new(enabled: bool) -> Self {
        Self {
            enabled,
            state: Mutex::default(),
        }
    }

    /// Whether a probe of `directory` that leaves out `denied` starts at
    /// `now`, for a launch that hosted `hosted`, and marks it started when
    /// it does: never while another runs, and, unless `forced`, not within
    /// [`PROBE_EVERY`] of a probe of `directory` that started all of
    /// `hosted`.
    fn begin(&self, probe: &Probe, now: Instant, forced: bool) -> bool {
        if !self.enabled {
            return false;
        }
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        state
            .last
            .retain(|_, probed| now.saturating_duration_since(probed.at) < PROBE_EVERY);
        let fresh = state
            .last
            .get(&probe.directory)
            .is_some_and(|probed| !probe.hosted.iter().any(|name| probed.denied.contains(name)));
        if state.running || (fresh && !forced) {
            return false;
        }
        state.running = true;
        state.last.insert(
            probe.directory.clone(),
            Probed {
                at: now,
                denied: probe.denied.clone(),
            },
        );
        true
    }

    /// Notes that the probe after the daemon started skipped because Claude
    /// Code wasn't ready.
    fn skipped_for_sign_in(&self) {
        self.state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .waiting_for_sign_in = true;
    }

    /// Whether the probe after the daemon started still waits for Claude
    /// Code to be signed in, and forgets it: the caller probes now.
    fn take_waiting_for_sign_in(&self) -> bool {
        std::mem::take(
            &mut self
                .state
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .waiting_for_sign_in,
        )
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
/// checks out: recent enough, and signed in. Lists the Codex apps beside
/// it, when the daemon has a `codex`.
pub(crate) fn probe_after_start(shared: &Arc<Shared>) {
    if !shared.probes.enabled {
        return;
    }
    if shared.codex.is_some() {
        let shared = Arc::clone(shared);
        shared
            .tasks
            .clone()
            .spawn(async move { probe_codex(&shared).await });
    }
    let Some(backend) = shared.backend.clone() else {
        return;
    };
    let shared = Arc::clone(shared);
    shared.tasks.clone().spawn(async move {
        let cli = backend.cli();
        let (version, auth) = tokio::join!(cli.version(), cli.auth_status());
        let ready = version.as_ref().is_ok_and(|version| !is_outdated(*version))
            && matches!(auth, Ok(AuthStatus::LoggedIn(_)));
        if !ready {
            tracing::info!(
                "not probing Claude Code's MCP servers: it isn't installed, recent enough and signed in yet"
            );
            shared.probes.skipped_for_sign_in();
            return;
        }
        let home = shared.layout.home().to_owned();
        run(&shared, home, Vec::new(), true).await;
    });
}

/// Probes the home directory in the background when the probe after the
/// daemon started skipped for want of a signed-in Claude Code, which a
/// check of its setup just found signed in.
pub(crate) fn probe_after_sign_in(shared: &Arc<Shared>) {
    if !shared.probes.enabled || !shared.probes.take_waiting_for_sign_in() {
        return;
    }
    let shared = Arc::clone(shared);
    shared.tasks.clone().spawn(async move {
        let home = shared.layout.home().to_owned();
        run(&shared, home, Vec::new(), true).await;
    });
}

/// Probes `directory` in the background for a Task's `claude` that runs
/// the Programs `hosted` on the host, once it has answered its first
/// `mcp_status`: unless a probe there lately started all of them, or a
/// probe runs. The probe starts every one of `hosted`, whatever the
/// defaults say, so it reports exactly what the Task hosts.
pub(crate) fn probe_after_launch(
    shared: &Arc<Shared>,
    directory: PathBuf,
    hosted: Vec<ConnectorName>,
) {
    if !shared.probes.enabled {
        return;
    }
    let shared = Arc::clone(shared);
    shared
        .tasks
        .clone()
        .spawn(async move { run(&shared, directory, hosted, false).await });
}

/// A probe about to start.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Probe {
    directory: PathBuf,
    /// What it leaves out: what the defaults turn off, but `hosted`.
    denied: Vec<ConnectorName>,
    /// The Programs the launch it follows hosted, if any.
    hosted: Vec<ConnectorName>,
}

impl Probe {
    /// A probe of `directory` with `plan` for the defaults there, after a
    /// launch that hosted `hosted`.
    fn new(directory: PathBuf, plan: &Plan, hosted: Vec<ConnectorName>) -> Self {
        Self {
            directory,
            denied: plan
                .denied
                .iter()
                .filter(|name| !hosted.contains(name))
                .cloned()
                .collect(),
            hosted,
        }
    }
}

/// Runs one probe of `directory` after a launch that hosted `hosted`, if
/// [`CatalogProbes::begin`] lets it.
async fn run(shared: &Shared, directory: PathBuf, hosted: Vec<ConnectorName>, forced: bool) {
    if shared.is_stopping() {
        return;
    }
    let plan = match for_defaults(shared, &directory).await {
        Ok(plan) => plan,
        Err(error) => {
            tracing::info!(directory = %directory.display(), error = %describe(&error), "couldn't probe Claude Code's MCP servers");
            return;
        }
    };
    let probe = Probe::new(directory, &plan, hosted);
    // A forced probe, the home directory's, waits for one already running
    // rather than being lost behind it.
    while !shared.probes.begin(&probe, Instant::now(), forced) {
        if !forced || !shared.probes.enabled || shared.is_stopping() {
            return;
        }
        sleep(FORCED_WAIT).await;
    }
    let started = Instant::now();
    let directory = probe.directory.clone();
    match self::probe(shared, probe).await {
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
    #[error("claude didn't start")]
    Start(#[from] StartError),
    #[error("claude didn't start in time")]
    StartTimedOut,
    #[error("claude didn't report its MCP servers")]
    Status(#[from] SessionError),
    #[error("the daemon is stopping")]
    Stopping,
}

/// Lists the apps of the user's Codex account with a `codex` in the home
/// directory and folds them into the catalog as that `codex`'s, which
/// leaves out nothing. A probe that fails is logged.
async fn probe_codex(shared: &Shared) {
    let Some(codex) = &shared.codex else {
        return;
    };
    let home = shared.layout.home().to_owned();
    let started = Instant::now();
    let servers = match codex.mcp_servers(&home).await {
        Ok(servers) => servers,
        Err(error) => {
            tracing::info!(error = %describe(&error), "couldn't list the Codex apps");
            return;
        }
    };
    if shared.is_stopping() {
        return;
    }
    let reporter = Reporter {
        harness: Harness::Codex,
        working_directory: home,
        known: true,
        ..Reporter::default()
    };
    refresh(shared, &servers, &reporter).await;
    tracing::info!(
        servers = servers.len(),
        took_ms = started.elapsed().as_millis(),
        "listed the Codex apps"
    );
}

/// Starts the `claude` `probe` describes, folds its report into the
/// catalog and stops it. Returns how many servers it reported.
async fn probe(shared: &Shared, probe: Probe) -> Result<usize, ProbeError> {
    let backend = shared.backend.as_ref().ok_or(ProbeError::NoClaude)?;
    let settings = listing_settings(&probe.directory, &probe.denied);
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
        harness: Harness::ClaudeCode,
        working_directory: probe.directory,
        denied: probe.denied,
        overridden: Vec::new(),
        known: true,
    };
    refresh(shared, &servers, &reporter).await;
    Ok(servers.len())
}

/// What a `claude` in `directory` that only lists what it has starts with:
/// Claude Code's own setup with `denied` left out, nothing else.
pub(crate) fn listing_settings(directory: &Path, denied: &[ConnectorName]) -> SpawnSettings {
    let denied = Plan {
        denied: denied.to_vec(),
        ..Plan::default()
    };
    SpawnSettings {
        settings: denied.settings().map(|settings| settings.to_string()),
        ..SpawnSettings::new(directory)
    }
}

/// The servers `session` reports once none is still starting, or as they
/// are when [`SETTLE_PATIENCE`] runs out.
async fn settled<S: ensemblr_harness::Session>(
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
    use std::path::{Path, PathBuf};

    use concierge_core::ConnectorName;
    use tokio::time::Instant;

    use super::{CatalogProbes, PROBE_EVERY, Plan, Probe, listing_settings};

    fn name(text: &str) -> ConnectorName {
        ConnectorName::new(text).unwrap()
    }

    fn probe_of(directory: &str, denied: &[&str], hosted: &[&str]) -> Probe {
        let plan = Plan {
            denied: denied.iter().map(|text| name(text)).collect(),
            ..Plan::default()
        };
        Probe::new(
            PathBuf::from(directory),
            &plan,
            hosted.iter().map(|text| name(text)).collect(),
        )
    }

    #[test]
    fn a_directory_is_probed_again_only_after_a_while_and_one_probe_runs_at_a_time() {
        let probes = CatalogProbes::new(true);
        let now = Instant::now();
        let work = probe_of("/work", &[], &[]);
        let elsewhere = probe_of("/elsewhere", &[], &[]);

        assert!(probes.begin(&work, now, false));
        // Another runs: nothing else starts, forced or not.
        assert!(!probes.begin(&elsewhere, now, false));
        assert!(!probes.begin(&elsewhere, now, true));
        probes.end();
        assert!(!probes.begin(&work, now + PROBE_EVERY / 2, false));
        assert!(probes.begin(&elsewhere, now, false));
        probes.end();
        assert!(probes.begin(&work, now + PROBE_EVERY, false));
        probes.end();
        assert!(probes.begin(&work, now + PROBE_EVERY, true));
        probes.end();

        assert!(!CatalogProbes::new(false).begin(&work, now, true));
    }

    #[test]
    fn a_probe_after_a_launch_starts_what_it_hosted_even_if_the_defaults_turn_it_off() {
        let probe = probe_of("/work", &["linear", "rea"], &["rea"]);

        assert_eq!(probe.denied, [name("linear")]);
        assert_eq!(
            listing_settings(&probe.directory, &probe.denied)
                .settings
                .as_deref(),
            Some(r#"{"deniedMcpServers":[{"serverName":"linear"}]}"#)
        );
    }

    #[test]
    fn a_recent_probe_that_left_a_hosted_program_out_doesnt_hold_the_next_back() {
        let probes = CatalogProbes::new(true);
        let now = Instant::now();

        assert!(probes.begin(&probe_of("/work", &["rea"], &[]), now, true));
        probes.end();
        // It started linear, so a launch that hosted linear waits.
        assert!(!probes.begin(&probe_of("/work", &["rea"], &["linear"]), now, false));
        // It left rea out, so a launch that hosted rea probes again.
        assert!(probes.begin(&probe_of("/work", &["rea"], &["rea"]), now, false));
        probes.end();
        assert!(!probes.begin(&probe_of("/work", &["rea"], &["rea"]), now, false));
    }

    #[test]
    fn only_the_probes_of_the_last_while_are_kept() {
        let probes = CatalogProbes::new(true);
        let now = Instant::now();
        for index in 0..50 {
            assert!(probes.begin(&probe_of(&format!("/work/{index}"), &[], &[]), now, false));
            probes.end();
        }

        assert!(probes.begin(&probe_of("/home", &[], &[]), now + PROBE_EVERY, false));
        probes.end();

        let state = probes.state.lock().unwrap();
        assert_eq!(state.last.len(), 1);
    }

    #[test]
    fn the_probe_after_start_waits_for_sign_in_once() {
        let probes = CatalogProbes::new(true);

        assert!(!probes.take_waiting_for_sign_in());
        probes.skipped_for_sign_in();
        assert!(probes.take_waiting_for_sign_in());
        assert!(!probes.take_waiting_for_sign_in());
    }

    #[test]
    fn a_probes_claude_leaves_out_what_the_defaults_turn_off_and_nothing_else() {
        let probing = listing_settings(Path::new("/home/ada"), &[name("linear")]);

        assert_eq!(
            probing.settings.as_deref(),
            Some(r#"{"deniedMcpServers":[{"serverName":"linear"}]}"#)
        );
        assert_eq!(probing.working_directory, Path::new("/home/ada"));
        assert!(probing.mcp_configs.is_empty() && probing.wrapper.is_none());
        assert_eq!(probing.append_system_prompt, None);
        assert_eq!(listing_settings(Path::new("/home/ada"), &[]).settings, None);
    }
}
