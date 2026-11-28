//! `ensemblr-bench`: ADR 0108's scenario against a real daemon, with the
//! fake Harness, measured against the ADR's daemon-side budgets.
//!
//! [`run`] makes a temporary root (under `/var/tmp`: the daemon refuses
//! anything under `~/Ensemblr`, this checkout included), starts the daemon
//! there with every inherited `ENSEMBLR_*` removed (ADR 0106), creates the
//! [`Scenario`]'s Projects and Workspaces in temporary git repos, starts its
//! fake Sessions, follows them the way the app does (full detail for the
//! visible Workspace, summaries for the rest), samples the daemon's CPU and
//! RSS from the operating system, and answers a [`Report`]. [`Report::misses`] are the
//! budgets it missed; `main` exits 1 on any.
//!
//! With [`Options::app`] (phase 7) it also runs `ensemblr-app`, built with
//! `--features bench`, in a real window on this desktop while the agents
//! stream: its cold starts, frame times, input latency and switch time,
//! and its CPU and RSS, under the app's budgets ([`AppInfo`]).
//!
//! Each Workspace also runs a terminal (phase 9): the `printer` run script,
//! this binary's `print-lines` ([`print_lines`]), about 200 lines a second
//! in all. The client follows the visible Workspace's, timing the stamps
//! in its rows; before the idle window comes a hidden one, the printers
//! still running and nobody watching them, which the app's CPU must not
//! notice.
//!
//! The same scenario and budgets run on Linux and macOS. Platform modules
//! only collect the process and machine facts that differ between them.

mod app;
mod bench;
// Phase 12, A: the control layer's budget, its agents beside the load.
mod concierge;
mod control;
mod diff;
mod gate;
mod integrations;
mod latency;
mod load;
mod machine;
mod printer;
mod proc;
#[cfg(target_os = "linux")]
mod profile;
mod report;
mod second;
mod setup;
mod stats;
mod terminals;

use std::fmt;
use std::path::PathBuf;
use std::time::Duration;

use serde::Serialize;

pub use app::{AppInfo, AppPhase, AppReport, AppStats, AppWindow};
pub use printer::print_lines;
pub use report::{ConciergeInfo, Info, Machine, ScenarioInfo, Screen};
/// For the checkpoint binary, which drops the same variables.
#[doc(hidden)]
pub use setup::GIT_ELSEWHERE;

/// What to run, and where.
#[derive(Debug, Clone)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is one independent switch of the command line"
)]
pub struct Options {
    /// The `ensemblr-daemon` binary.
    pub daemon: PathBuf,
    /// The fake's scripts: `apps/ensemblr/bench/scripts`, absolute.
    pub scripts: PathBuf,
    /// The scenario.
    pub scenario: Scenario,
    /// Overrides the scenario's warm-up window.
    pub warm_up: Option<Duration>,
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
    /// `ensemblr-app` built with `--features bench`, whose measures the run
    /// adds; `None` measures the daemon alone.
    pub app: Option<PathBuf>,
    /// The binary whose `print-lines` each Workspace's run script runs
    /// (phase 9): `ensemblr-bench` itself from the command line. `None`
    /// starts no terminals, as the daemon's gate test, which has no such
    /// binary, runs it.
    pub printer: Option<PathBuf>,
    /// Phase 13's Concierge load beside the load window: a poller on the
    /// Bridge token and 50 agents messaging it once a minute.
    pub concierge: bool,
    /// Leaves out the second Environment the app is connected to (phase 19,
    /// B9), to tell what it costs from what the app costs alone.
    pub no_second: bool,
}

impl Default for Options {
    /// The full scenario at real time, seed 1, reporting to `target/bench`;
    /// `daemon` and `scripts` still to be set.
    fn default() -> Self {
        Self {
            daemon: PathBuf::new(),
            scripts: PathBuf::new(),
            scenario: Scenario::FULL,
            warm_up: None,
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
            app: None,
            printer: None,
            concierge: false,
            no_second: false,
        }
    }
}

/// The phase 23 fixture that should fail with `ContextFull`.
const CONTEXT_FULL_SCRIPT: &str = "phase23-context-full";

/// The shape and timing of a run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Scenario {
    /// Projects, each its own git repo.
    pub projects: u32,
    /// Workspaces per Project.
    pub workspaces_per_project: u32,
    /// Sessions per Workspace.
    pub sessions_per_workspace: u32,
    /// Child worktrees cut in each Workspace before its Sessions start
    /// (phase 21). The Sessions spread round-robin over the root worktree
    /// and the children, so with 5 Sessions and 2 children each child
    /// holds at least one.
    pub children_per_workspace: u32,
    /// The scripts the Sessions play, round-robin.
    pub scripts: &'static [&'static str],
    /// Extra scripts each played once in the visible Workspace.
    pub extra_scripts: &'static [&'static str],
    /// Between two Session starts.
    pub start_every: Duration,
    /// After the last start, before measuring.
    pub warm_up: Duration,
    /// The measured load.
    pub load: Duration,
    /// How many Workspace switches the switch probe times.
    pub switches: u32,
    /// After the streams stop, before the hidden window, and after the
    /// printers stop, before the idle window.
    pub settle: Duration,
    /// The hidden window: the Sessions idle, the printers printing, no
    /// terminal followed (phase 9).
    pub hidden: Duration,
    /// The measured idle window, which is also the hidden window's
    /// baseline: nothing runs.
    pub idle: Duration,
}

impl Scenario {
    /// ADR 0108's: 2 Projects × 5 Workspaces × 5 Sessions, the first
    /// Workspace on screen, and since phase 21 2 Child worktrees in each
    /// Workspace, and two extra error fixtures in the visible Workspace.
    pub const FULL: Self = Self {
        projects: 2,
        workspaces_per_project: 5,
        sessions_per_workspace: 5,
        children_per_workspace: 2,
        scripts: &["mix-a", "mix-b", "mix-c"],
        extra_scripts: &["phase23-retrying", CONTEXT_FULL_SCRIPT],
        start_every: Duration::from_millis(20),
        warm_up: Duration::from_secs(5),
        load: Duration::from_secs(60),
        switches: 20,
        settle: Duration::from_secs(2),
        hidden: Duration::from_secs(15),
        idle: Duration::from_secs(10),
    };

    /// The short one the gate test runs: 1 Project × 2 Workspaces × 5
    /// Sessions.
    pub const GATE: Self = Self {
        projects: 1,
        extra_scripts: &[],
        workspaces_per_project: 2,
        warm_up: Duration::from_secs(1),
        load: Duration::from_secs(3),
        switches: 0,
        settle: Duration::from_secs(1),
        hidden: Duration::from_secs(1),
        idle: Duration::from_secs(1),
        ..Self::FULL
    };

    /// Counts extra Sessions in the visible Workspace.
    pub(crate) fn extra_sessions(&self) -> u32 {
        u32::try_from(self.extra_scripts.len()).unwrap_or(u32::MAX)
    }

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
    /// A stamped line printed to its row reaching the bench's client, the
    /// visible terminal, p99: at most 20 ms (phase 9).
    TerminalLatencyP99,
    /// The daemon's mean CPU over the load, % of one core: at most 50.
    DaemonCpuLoad,
    /// The daemon's peak RSS over the load: at most 250 MB (10^6 bytes).
    DaemonRssLoad,
    /// The daemon's mean CPU over the idle window: at most 1%.
    DaemonCpuIdle,
    /// The soak's RSS growth after warm-up: at most 5%.
    SoakRssGrowth,
    /// The app's slowest of five cold starts, spawn to its first
    /// interactive frame, with the daemon running: at most 500 ms.
    AppColdStart,
    /// The app's frame time p99 in its worst stream step: at most 8.3 ms.
    AppFrameP99,
    /// Its slowest frame in a stream step: at most 16.7 ms.
    AppFrameMax,
    /// A key to the frame that shows it, p99: at most 16 ms.
    AppInputP99,
    /// A Workspace switch to the frame that shows it, p99: at most 100 ms.
    AppSwitchP99,
    /// The app's mean CPU in its busiest stream step: at most 60%.
    AppCpuLoad,
    /// The app's peak RSS over its run: at most 600 MB (ADR 0151).
    AppRssLoad,
    /// The app and the daemon together over the idle window: at most 1%.
    AppDaemonCpuIdle,
    /// Opening the 10,000-entry transcript cold to the first frame whose
    /// rows in view all show their content, worst of the repeats: at most
    /// 150 ms (phase 8).
    AppTranscriptFirstPaint,
    /// Frame time p99 while flinging through it: at most 8.3 ms.
    AppFlingFrameP99,
    /// Its slowest frame while flinging: at most 16.7 ms.
    AppFlingFrameMax,
    /// A key into the composer to the frame that shows it, p99, while the
    /// visible Workspace's Sessions stream, the worst composer step: at
    /// most 16 ms.
    AppComposerInputP99,
    /// Terminal frames the app received with the dock closed, every
    /// printer printing: none (phase 9).
    AppTerminalFramesHidden,
    /// The app's CPU in the hidden window less its CPU in the idle window,
    /// percentage points of one core: at most 0.3 (phase 9).
    AppCpuHiddenTerminals,
    /// Opening a big file's diff cold to the first frame showing its rows,
    /// worst of the opens: at most 150 ms (phase 10).
    AppDiffOpenFirstPaint,
    /// Frame time p99 while scrolling a big diff, unified or split: at most
    /// 8.3 ms (phase 10).
    AppDiffScrollFrameP99,
    /// Its slowest frame while scrolling: at most 16.7 ms (phase 10).
    AppDiffScrollFrameMax,
    /// The app's RSS growth over the soak after its 5-minute warm-up: at
    /// most 5% (ADR 0108; phase 10).
    AppSoakRssGrowth,
    /// Opening Settings cold to the first frame showing its pane, p99:
    /// under 100 ms (phase 15).
    AppSettingsOpenP99,
    /// A key into the command palette over the 10,000-file Workspace to
    /// the frame that shows it, p99: at most 16 ms (phase 15).
    AppPaletteInputP99,
    /// A tool call's gate, from its request's dequeue to its answer, p99,
    /// with the 50 fake Sessions' calls all gated: at most 1 ms (phase 11,
    /// Builder B).
    GateP99,
    /// One checkpoint of a clone of this checkout with 20 files dirty and
    /// 5 untracked, p99 of 200: at most 50 ms (phase 11, Builder C).
    CheckpointP99,
    /// A guarded read through the control server, from its request read
    /// to its answer written, p99, with 50 fake agents each calling one a
    /// second: at most 5 ms (phase 12, Builder A).
    ControlP99,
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
            Self::TerminalLatencyP99 => "terminal_latency_p99",
            Self::GateP99 => "gate_p99",
            Self::CheckpointP99 => "checkpoint_p99",
            Self::ControlP99 => "control_p99",
            Self::AppColdStart
            | Self::AppFrameP99
            | Self::AppFrameMax
            | Self::AppInputP99
            | Self::AppSwitchP99
            | Self::AppCpuLoad
            | Self::AppRssLoad
            | Self::AppDaemonCpuIdle
            | Self::AppTranscriptFirstPaint
            | Self::AppFlingFrameP99
            | Self::AppFlingFrameMax
            | Self::AppComposerInputP99
            | Self::AppTerminalFramesHidden
            | Self::AppCpuHiddenTerminals
            | Self::AppDiffOpenFirstPaint
            | Self::AppDiffScrollFrameP99
            | Self::AppDiffScrollFrameMax
            | Self::AppSoakRssGrowth
            | Self::AppSettingsOpenP99
            | Self::AppPaletteInputP99 => self.app_id(),
        }
    }

    /// [`Budget::id`] of the app's budgets, split off so neither match
    /// grows past rust-doctor's complexity limit.
    const fn app_id(self) -> &'static str {
        match self {
            Self::AppColdStart => "app_cold_start",
            Self::AppFrameP99 => "app_frame_p99",
            Self::AppFrameMax => "app_frame_max",
            Self::AppInputP99 => "app_input_p99",
            Self::AppSwitchP99 => "app_switch_p99",
            Self::AppCpuLoad => "app_cpu_load",
            Self::AppRssLoad => "app_rss_load",
            Self::AppDaemonCpuIdle => "app_daemon_cpu_idle",
            Self::AppTranscriptFirstPaint => "app_transcript_first_paint",
            Self::AppFlingFrameP99 => "app_fling_frame_p99",
            Self::AppFlingFrameMax => "app_fling_frame_max",
            Self::AppComposerInputP99 => "app_composer_input_p99",
            Self::AppTerminalFramesHidden
            | Self::AppCpuHiddenTerminals
            | Self::AppDiffOpenFirstPaint
            | Self::AppDiffScrollFrameP99
            | Self::AppDiffScrollFrameMax
            | Self::AppSoakRssGrowth
            | Self::AppSettingsOpenP99
            | Self::AppPaletteInputP99 => self.later_app_id(),
            Self::DaemonReady
            | Self::DaemonReadyLoaded
            | Self::UpdateLatencyP99
            | Self::TerminalLatencyP99
            | Self::DaemonCpuLoad
            | Self::DaemonRssLoad
            | Self::DaemonCpuIdle
            | Self::SoakRssGrowth
            | Self::GateP99
            | Self::CheckpointP99
            | Self::ControlP99 => self.id(),
        }
    }

    /// [`Budget::app_id`] of the budgets phases 9, 10 and 15 added.
    const fn later_app_id(self) -> &'static str {
        match self {
            Self::AppTerminalFramesHidden => "app_terminal_frames_hidden",
            Self::AppCpuHiddenTerminals => "app_cpu_hidden_terminals",
            Self::AppDiffOpenFirstPaint => "app_diff_open_first_paint",
            Self::AppDiffScrollFrameP99 => "app_diff_scroll_frame_p99",
            Self::AppDiffScrollFrameMax => "app_diff_scroll_frame_max",
            Self::AppSoakRssGrowth => "app_soak_rss_growth",
            Self::AppSettingsOpenP99 => "app_settings_open_p99",
            Self::AppPaletteInputP99 => "app_palette_input_p99",
            _ => self.app_id(),
        }
    }

    /// Its limit, in [`Budget::unit`]s (ADR 0108).
    #[must_use]
    pub const fn limit(self) -> f64 {
        match self {
            Self::DaemonReady | Self::DaemonReadyLoaded => 200.0,
            Self::UpdateLatencyP99 | Self::TerminalLatencyP99 => 20.0,
            Self::DaemonCpuLoad | Self::CheckpointP99 => 50.0,
            Self::DaemonRssLoad => 250.0,
            Self::DaemonCpuIdle | Self::AppDaemonCpuIdle | Self::GateP99 => 1.0,
            Self::SoakRssGrowth | Self::AppSoakRssGrowth | Self::ControlP99 => 5.0,
            Self::AppColdStart => 500.0,
            Self::AppFrameP99 | Self::AppFlingFrameP99 | Self::AppDiffScrollFrameP99 => 8.3,
            Self::AppFrameMax | Self::AppFlingFrameMax | Self::AppDiffScrollFrameMax => 16.7,
            Self::AppInputP99 | Self::AppComposerInputP99 | Self::AppPaletteInputP99 => 16.0,
            Self::AppTranscriptFirstPaint | Self::AppDiffOpenFirstPaint => 150.0,
            Self::AppSwitchP99 | Self::AppSettingsOpenP99 => 100.0,
            Self::AppCpuLoad => 60.0,
            Self::AppRssLoad => 600.0,
            Self::AppTerminalFramesHidden => 0.0,
            Self::AppCpuHiddenTerminals => 0.3,
        }
    }

    /// `ms`, `%` (of one core, or of growth), `MB` (10^6 bytes) or
    /// `frames`.
    #[must_use]
    pub const fn unit(self) -> &'static str {
        match self {
            Self::DaemonReady
            | Self::DaemonReadyLoaded
            | Self::UpdateLatencyP99
            | Self::TerminalLatencyP99
            | Self::AppColdStart
            | Self::AppFrameP99
            | Self::AppFrameMax
            | Self::AppInputP99
            | Self::AppSwitchP99
            | Self::AppTranscriptFirstPaint
            | Self::AppFlingFrameP99
            | Self::AppFlingFrameMax
            | Self::AppComposerInputP99
            | Self::AppDiffOpenFirstPaint
            | Self::AppDiffScrollFrameP99
            | Self::AppDiffScrollFrameMax
            | Self::AppSettingsOpenP99
            | Self::AppPaletteInputP99
            | Self::GateP99
            | Self::CheckpointP99
            | Self::ControlP99 => "ms",
            Self::DaemonCpuLoad
            | Self::DaemonCpuIdle
            | Self::SoakRssGrowth
            | Self::AppSoakRssGrowth
            | Self::AppCpuLoad
            | Self::AppDaemonCpuIdle
            | Self::AppCpuHiddenTerminals => "%",
            Self::DaemonRssLoad | Self::AppRssLoad => "MB",
            Self::AppTerminalFramesHidden => "frames",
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
    /// `budget`, measured at `value` of its unit.
    #[must_use]
    pub const fn new(budget: Budget, value: f64) -> Self {
        Self {
            budget,
            value,
            limit: budget.limit(),
            unit: budget.unit(),
        }
    }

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

/// What a run found. `report.json` is this, with [`Report::misses`]
/// added; `report.md` is [`Report::markdown`].
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Report {
    /// The report's format: 2 since phase 7 added the app's measures, 3
    /// since phase 9 added the terminals', 4 since phase 18 added the
    /// platform, architecture and OS version.
    pub schema: u32,
    /// The checkout's commit, or `unknown`.
    pub commit: String,
    /// Whether the checkout had changes the commit doesn't hold.
    pub dirty: bool,
    /// When the run started, RFC 3339 in UTC.
    pub started_at: String,
    /// The daemon's build profile: the name of the folder it is in.
    pub profile: String,
    /// The machine it ran on.
    pub machine: Machine,
    /// What ran.
    pub scenario: ScenarioInfo,
    /// Each gated budget, measured.
    pub measures: Vec<Measure>,
    /// What was measured without a budget.
    pub info: Info,
    /// The daemon's RSS once a second: seconds since the daemon was
    /// ready, and bytes.
    pub rss_series: Vec<(u64, u64)>,
    /// The temporary root, when it was kept: after a miss, or with
    /// [`Options::keep`].
    pub root: Option<PathBuf>,
    /// The flamegraph, when one was asked for.
    pub flamegraph: Option<PathBuf>,
    /// What the app measured, when [`Options::app`] ran it.
    pub app: Option<AppInfo>,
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

/// Runs `options`' scenario, measures it, and writes `report.json` and
/// `report.md` into [`Options::out`].
///
/// # Errors
///
/// A [`BenchError`] when it couldn't measure; a missed budget is a
/// [`Report::misses`] entry, not an error.
pub async fn run(options: Options) -> Result<Report, BenchError> {
    bench::run(options).await
}

#[cfg(test)]
mod tests {
    use super::{Budget, Measure};
    use crate::report::tests::report;

    #[test]
    fn a_measure_over_its_limit_is_a_miss() {
        let report = report(vec![
            Measure::new(Budget::DaemonCpuLoad, 12.0),
            Measure::new(Budget::UpdateLatencyP99, 412.7),
        ]);

        let misses = report.misses();

        assert_eq!(misses.len(), 1);
        assert_eq!(
            misses[0].to_string(),
            "bench: update_latency_p99: measured 412.7 ms, limit 20 ms"
        );
    }
}
