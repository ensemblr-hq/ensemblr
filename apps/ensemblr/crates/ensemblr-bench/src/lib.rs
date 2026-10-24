//! `ensemblr-bench`: ADR 0108's scenario against a real daemon, with the
//! fake Harness, measured against the ADR's daemon-side budgets.
//!
//! [`run`] makes a temporary root (under `/var/tmp`: the daemon refuses
//! anything under `~/Ensemblr`, this checkout included), starts the daemon
//! there with every inherited `ENSEMBLR_*` removed (ADR 0106), creates the
//! [`Scenario`]'s Projects and Workspaces in temporary git repos, starts its
//! fake Sessions, follows them the way the app does (full detail for the
//! visible Workspace, summaries for the rest), samples the daemon's CPU and
//! RSS from `/proc`, and answers a [`Report`]. [`Report::misses`] are the
//! budgets it missed; `main` exits 1 on any.
//!
//! Linux only for now; the parts that read `/proc` are
//! `#[cfg(target_os = "linux")]`, so the workspace still builds on macOS.

use std::fmt;
use std::path::PathBuf;
use std::time::Duration;

use serde::Serialize;

/// What to run, and where.
#[derive(Debug, Clone)]
pub struct Options {
    /// The `ensemblr-daemon` binary.
    pub daemon: PathBuf,
    /// The fake's scripts: `apps/ensemblr/bench/scripts`, absolute.
    pub scripts: PathBuf,
    /// The scenario.
    pub scenario: Scenario,
    /// Overrides the scenario's load window.
    pub load: Option<Duration>,
    /// Overrides the scenario's idle window.
    pub idle: Option<Duration>,
    /// The 30-minute soak: [`Scenario::soak`].
    pub soak: bool,
    /// The fake's rate.
    pub rate: f64,
    /// The fake's seed.
    pub seed: u64,
    /// The fake's slow mode (`ENSEMBLR_NEXT_FAKE_STALL_MS=5`), which must
    /// miss the latency budget.
    pub slow: bool,
    /// Where to write a flamegraph of the daemon under load.
    pub flamegraph: Option<PathBuf>,
    /// The directory the temporary root goes in; `/var/tmp` when `None`.
    pub root: Option<PathBuf>,
    /// Keeps the temporary root after a pass too.
    pub keep: bool,
    /// Where `report.json` and `report.md` go.
    pub out: PathBuf,
    /// The display's refresh rate, when the machine can't say.
    pub refresh_hz: Option<f64>,
}

impl Default for Options {
    /// The full scenario at real time, seed 1, reporting to `target/bench`;
    /// `daemon` and `scripts` still to be set.
    fn default() -> Self {
        Self {
            daemon: PathBuf::new(),
            scripts: PathBuf::new(),
            scenario: Scenario::FULL,
            load: None,
            idle: None,
            soak: false,
            rate: 1.0,
            seed: 1,
            slow: false,
            flamegraph: None,
            root: None,
            keep: false,
            out: PathBuf::from("target/bench"),
            refresh_hz: None,
        }
    }
}

/// The shape and timing of a run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Scenario {
    /// Projects, each its own git repo.
    pub projects: u32,
    /// Workspaces per Project.
    pub workspaces_per_project: u32,
    /// Sessions per Workspace.
    pub sessions_per_workspace: u32,
    /// The scripts the Sessions play, round-robin.
    pub scripts: &'static [&'static str],
    /// Between two Session starts.
    pub start_every: Duration,
    /// After the last start, before measuring.
    pub warm_up: Duration,
    /// The measured load.
    pub load: Duration,
    /// How many Workspace switches the switch probe times.
    pub switches: u32,
    /// After the streams stop, before the idle window.
    pub settle: Duration,
    /// The measured idle window.
    pub idle: Duration,
}

impl Scenario {
    /// ADR 0108's: 2 Projects × 5 Workspaces × 5 Sessions, the first
    /// Workspace on screen.
    pub const FULL: Self = Self {
        projects: 2,
        workspaces_per_project: 5,
        sessions_per_workspace: 5,
        scripts: &["mix-a", "mix-b", "mix-c"],
        start_every: Duration::from_millis(20),
        warm_up: Duration::from_secs(5),
        load: Duration::from_secs(60),
        switches: 20,
        settle: Duration::from_secs(2),
        idle: Duration::from_secs(10),
    };

    /// The short one the gate test runs: 1 Project × 2 Workspaces × 5
    /// Sessions.
    pub const GATE: Self = Self {
        projects: 1,
        workspaces_per_project: 2,
        warm_up: Duration::from_secs(1),
        load: Duration::from_secs(3),
        switches: 0,
        settle: Duration::from_secs(1),
        idle: Duration::from_secs(1),
        ..Self::FULL
    };

    /// The soak's warm-up, whose last minute is the baseline.
    pub const SOAK_WARM_UP: Duration = Duration::from_mins(5);

    /// The soak's load.
    pub const SOAK_LOAD: Duration = Duration::from_mins(30);

    /// This scenario as the soak runs it.
    #[must_use]
    pub const fn soak(self) -> Self {
        Self {
            warm_up: Self::SOAK_WARM_UP,
            load: Self::SOAK_LOAD,
            ..self
        }
    }
}

/// A daemon-side budget of ADR 0108.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Budget {
    /// Spawn to `Status` answered, on a fresh root: at most 200 ms.
    DaemonReady,
    /// The same on the run's root afterwards: at most 200 ms.
    DaemonReadyLoaded,
    /// A stamped delta to the bench's client, visible Sessions, p99: at
    /// most 20 ms.
    UpdateLatencyP99,
    /// The daemon's mean CPU over the load, % of one core: at most 50.
    DaemonCpuLoad,
    /// The daemon's peak RSS over the load: at most 250 MB (10^6 bytes).
    DaemonRssLoad,
    /// The daemon's mean CPU over the idle window: at most 1%.
    DaemonCpuIdle,
    /// The soak's RSS growth after warm-up: at most 5%.
    SoakRssGrowth,
}

impl Budget {
    /// Its id in the report and on stderr: `update_latency_p99`.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::DaemonReady => "daemon_ready",
            Self::DaemonReadyLoaded => "daemon_ready_loaded",
            Self::UpdateLatencyP99 => "update_latency_p99",
            Self::DaemonCpuLoad => "daemon_cpu_load",
            Self::DaemonRssLoad => "daemon_rss_load",
            Self::DaemonCpuIdle => "daemon_cpu_idle",
            Self::SoakRssGrowth => "soak_rss_growth",
        }
    }
}

/// One budget, measured.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Measure {
    /// The budget.
    pub budget: Budget,
    /// What was measured, in `unit`.
    pub value: f64,
    /// The budget's limit, in `unit`.
    pub limit: f64,
    /// `ms`, `%` or `MB`.
    pub unit: &'static str,
}

impl Measure {
    /// Whether it is within its budget.
    #[must_use]
    pub fn passes(&self) -> bool {
        self.value <= self.limit
    }
}

/// A budget missed.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Miss {
    /// The budget.
    pub budget: Budget,
    /// What was measured.
    pub measured: f64,
    /// The limit.
    pub limit: f64,
    /// The unit of both.
    pub unit: &'static str,
}

/// `bench: update_latency_p99: measured 412.7 ms, limit 20 ms`, the line
/// `main` prints on stderr.
impl fmt::Display for Miss {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "bench: {}: measured {:.1} {unit}, limit {} {unit}",
            self.budget.id(),
            self.measured,
            self.limit,
            unit = self.unit
        )
    }
}

/// What a run found. Part C adds the machine, the scenario, the info
/// table and the RSS series.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Report {
    /// The report's format; phase 7 appends the app's measures under it.
    pub schema: u32,
    /// Each gated budget, measured.
    pub measures: Vec<Measure>,
}

impl Report {
    /// The budgets it missed, in the order measured.
    #[must_use]
    pub fn misses(&self) -> Vec<Miss> {
        self.measures
            .iter()
            .filter(|measure| !measure.passes())
            .map(|measure| Miss {
                budget: measure.budget,
                measured: measure.value,
                limit: measure.limit,
                unit: measure.unit,
            })
            .collect()
    }
}

/// Why a run couldn't measure.
#[derive(Debug, thiserror::Error)]
pub enum BenchError {
    /// Setting up the root, the repos or the daemon failed.
    #[error("setup: {0}")]
    Setup(String),
    /// The daemon or the client failed mid-run.
    #[error("run: {0}")]
    Run(String),
}

/// Runs `options`' scenario and measures it.
///
/// # Errors
///
/// A [`BenchError`] when it couldn't measure; a missed budget is a
/// [`Report::misses`] entry, not an error.
#[expect(clippy::unimplemented, reason = "step 0: part C implements it")]
pub async fn run(options: Options) -> Result<Report, BenchError> {
    drop(options);
    unimplemented!("part C: the bench")
}

#[cfg(test)]
mod tests {
    use super::{Budget, Measure, Report};

    #[test]
    fn a_measure_over_its_limit_is_a_miss() {
        let report = Report {
            schema: 1,
            measures: vec![
                Measure {
                    budget: Budget::DaemonCpuLoad,
                    value: 12.0,
                    limit: 50.0,
                    unit: "%",
                },
                Measure {
                    budget: Budget::UpdateLatencyP99,
                    value: 412.7,
                    limit: 20.0,
                    unit: "ms",
                },
            ],
        };

        let misses = report.misses();

        assert_eq!(misses.len(), 1);
        assert_eq!(
            misses[0].to_string(),
            "bench: update_latency_p99: measured 412.7 ms, limit 20 ms"
        );
    }
}
