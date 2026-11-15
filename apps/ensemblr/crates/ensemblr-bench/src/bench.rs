//! [`crate::run`] on Linux and macOS: the root, the daemon and its load,
//! the hidden and idle windows, the daemon's restart, then the verdict and
//! the report files.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use ensemblr_client::{Client, DaemonMetrics};
use ensemblr_core::WorkspaceId;
use serde::Serialize;
use tokio::time::sleep;

use crate::app::run::{self as app, Quiet};
use crate::load::{self, Load, Seen};
use crate::proc::{self as process, Sample, Sampler};
#[cfg(target_os = "linux")]
use crate::profile::{self, Recording};
use crate::report::REPORT_SCHEMA;
use crate::setup::{self, Daemon, Root};
use crate::stats::{self, float, percentile};
use crate::terminals::{self, Printers};
use crate::{
    AppInfo, AppPhase, BenchError, Budget, ConciergeInfo, Info, Machine, Measure, Miss, Options,
    Report, Scenario, ScenarioInfo, concierge, control, gate, machine,
};

#[cfg(target_os = "macos")]
type Recording = ();

/// The checkout whose binaries a run measures.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Source {
    commit: String,
    dirty: bool,
}

impl Source {
    fn capture() -> Self {
        let (commit, dirty) = machine::commit();
        Self { commit, dirty }
    }
}

/// How far back the soak's medians reach.
const SOAK_MEDIAN: Duration = Duration::from_mins(1);

/// After the printers start, when their RSS is read.
const PRINTERS_GROWN: Duration = Duration::from_secs(5);

/// What an app run says when the display did not expose its refresh rate.
const MISSING_REFRESH: &str = "no display refresh rate was measured; pass --refresh-hz";

/// See [`crate::run`].
pub(crate) async fn run(options: Options) -> Result<Report, BenchError> {
    let scenario = scenario(&options)?;
    fs::create_dir_all(&options.out)
        .map_err(|error| BenchError::Setup(format!("{}: {error}", options.out.display())))?;
    let root = Root::create(options.root.as_deref())?;
    let mut report = match measure_and_report(&options, &scenario, &root).await {
        Ok(report) => report,
        Err(error) => return Err(kept(error, &root.keep())),
    };
    if !report.misses().is_empty() || options.keep {
        report.root = Some(root.keep());
    }
    write(&report, &options.out)?;
    Ok(report)
}

/// Measures, draws the flamegraph, and judges.
async fn measure_and_report(
    options: &Options,
    scenario: &Scenario,
    root: &Root,
) -> Result<Report, BenchError> {
    let source = Source::capture();
    let started_at = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
    let machine = machine::gather(options.refresh_hz);
    let refresh_hz = app_refresh_hz(options, &machine)?;
    let Measured { daemon, mut load } = measure(options, scenario, root, refresh_hz).await?;
    #[cfg(target_os = "linux")]
    let flamegraph = draw_flamegraph(&mut load, options).await?;
    #[cfg(target_os = "macos")]
    let flamegraph = {
        debug_assert!(load.recording.take().is_none());
        None
    };
    let source = source_is_stable(source, &Source::capture())?;
    let mut report = report(
        options, scenario, &daemon, &load, machine, source, started_at,
    )?;
    report.flamegraph = flamegraph;
    Ok(report)
}

fn source_is_stable(start: Source, finish: &Source) -> Result<Source, BenchError> {
    if &start == finish {
        return Ok(start);
    }
    Err(BenchError::Run(format!(
        "checkout changed while measuring: {start:?} -> {finish:?}"
    )))
}

#[cfg(target_os = "linux")]
async fn draw_flamegraph(
    load: &mut Loaded,
    options: &Options,
) -> Result<Option<PathBuf>, BenchError> {
    match (load.recording.take(), &options.flamegraph) {
        (Some(recording), Some(svg)) => {
            recording.draw(svg).await?;
            Ok(Some(svg.clone()))
        }
        _ => Ok(None),
    }
}

/// The scenario `options` ask for, checked.
fn scenario(options: &Options) -> Result<Scenario, BenchError> {
    let refuse = |why: &str| Err(BenchError::Setup(why.to_owned()));
    if !options.scripts.is_absolute() {
        return refuse("the scripts' directory must be absolute");
    }
    if !(options.rate.is_finite() && options.rate > 0.0) {
        return refuse("the rate must be above 0");
    }
    #[cfg(target_os = "macos")]
    if options.flamegraph.is_some() {
        return refuse("flamegraph profiling is available on Linux only");
    }
    let base = if options.soak {
        options.scenario.soak()
    } else {
        options.scenario
    };
    let scenario = Scenario {
        warm_up: options.warm_up.unwrap_or(base.warm_up),
        load: options.load.unwrap_or(base.load),
        idle: options.idle.unwrap_or(base.idle),
        ..base
    };
    if scenario.scripts.is_empty()
        || scenario.projects * scenario.workspaces_per_project * scenario.sessions_per_workspace
            == 0
    {
        return refuse("the scenario has no Sessions");
    }
    if scenario.warm_up.is_zero()
        || scenario.load.is_zero()
        || scenario.hidden.is_zero()
        || scenario.idle.is_zero()
    {
        return refuse("the warm-up, load, hidden and idle windows can't be empty");
    }
    Ok(scenario)
}

/// `error`, saying where its root was kept.
fn kept(error: BenchError, root: &Path) -> BenchError {
    let note = |message: String| format!("{message} (its root is kept: {})", root.display());
    match error {
        BenchError::Setup(message) => BenchError::Setup(note(message)),
        BenchError::Run(message) => BenchError::Run(note(message)),
    }
}

/// What the daemon's process showed.
#[derive(Debug)]
struct DaemonSide {
    ready: Duration,
    ready_loaded: Duration,
    /// When it was first ready, the RSS series' zero.
    epoch: Instant,
    samples: Vec<Sample>,
}

/// What a run measured.
#[derive(Debug)]
struct Measured {
    daemon: DaemonSide,
    load: Loaded,
}

/// Sets up, runs the load and the idle window, and restarts the daemon
/// on the root it left.
async fn measure(
    options: &Options,
    scenario: &Scenario,
    root: &Root,
    refresh_hz: Option<f64>,
) -> Result<Measured, BenchError> {
    let repos = setup::repos(
        root,
        scenario.projects,
        options.printer.as_deref(),
        options.app.is_some(),
    )
    .await?;
    let integrations = if options.app.is_some() {
        Some(crate::integrations::Fixture::start().await?)
    } else {
        None
    };
    let variables = integrations
        .as_ref()
        .map_or_else(Vec::new, crate::integrations::Fixture::variables);
    let borrowed: Vec<(&str, &str)> = variables
        .iter()
        .map(|(name, value)| (name.as_str(), value.as_str()))
        .collect();
    let daemon = Daemon::start_with(options, root.path(), &borrowed).await?;
    let second = crate::second::Second::start(options, root.path()).await?;
    if let Some(integrations) = &integrations {
        integrations.sign_in(&daemon.client).await?;
    }
    let sampling = Sampler::start(daemon.pid)?;
    let epoch = Instant::now();
    let loaded = drive(
        options,
        scenario,
        &daemon,
        &repos,
        (root.path(), refresh_hz, usize::from(second.is_some())),
    )
    .await;
    let samples = sampling.finish();
    let loaded = loaded?;
    if let Some(second) = second {
        second.stop().await?;
    }
    let ready = daemon.ready;
    daemon.stop().await?;
    let again = Daemon::start_with(options, root.path(), &borrowed).await?;
    let ready_loaded = again.ready;
    again.stop().await?;
    Ok(Measured {
        daemon: DaemonSide {
            ready,
            ready_loaded,
            epoch,
            samples,
        },
        load: loaded,
    })
}

/// What the load and idle windows saw.
#[derive(Debug)]
struct Loaded {
    load: (Instant, Instant),
    /// The hidden and idle windows.
    quiet: Quiet,
    before: DaemonMetrics,
    after: DaemonMetrics,
    seen: Seen,
    switches: Vec<u64>,
    recording: Option<Recording>,
    /// What the app measured, when it ran.
    app: Option<AppInfo>,
    /// What the visible terminal showed.
    terminal: terminals::Seen,
    /// How many terminals printed.
    terminals: usize,
    /// When the printers started.
    printers_started: Instant,
    /// The daemon's PTY threads' CPU nanoseconds as the load started and
    /// ended; unavailable on macOS.
    pty_cpu_ns: (Option<u64>, Option<u64>),
    /// The control agents' calls, as the daemon timed them (phase 12).
    control: Measure,
    /// The Concierge load's, with `--concierge` (phase 13).
    concierge: Option<ConciergeInfo>,
}

async fn metrics(client: &Client) -> Result<DaemonMetrics, BenchError> {
    client
        .metrics()
        .await
        .map_err(|error| BenchError::Run(format!("reading the daemon's counters: {error}")))
}

/// Creates the Workspaces, starts the Sessions, warms up, measures the
/// load, runs the app while they still stream, then winds down with the
/// app open.
async fn drive(
    options: &Options,
    scenario: &Scenario,
    daemon: &Daemon,
    repos: &[PathBuf],
    (root, refresh_hz, environments): (&Path, Option<f64>, usize),
) -> Result<Loaded, BenchError> {
    let client = &daemon.client;
    let Underway {
        workspaces,
        mut load,
        printers,
        printers_started,
        control_agents,
    } = start(options, scenario, client, repos, root).await?;
    sleep(scenario.warm_up).await;
    let before = metrics(client).await?;
    #[cfg(target_os = "linux")]
    let recording = start_recording(options, daemon.pid, scenario.load)?;
    #[cfg(target_os = "macos")]
    let recording = None;
    let pty_before = process::pty_cpu_ns(daemon.pid);
    load.measure(true);
    printers.measure(true);
    let started = Instant::now();
    let concierge = async {
        if options.concierge {
            concierge::alongside(client, &workspaces, scenario, root)
                .await
                .map(Some)
        } else {
            Ok(None)
        }
    };
    let (control, concierge) = tokio::join!(
        control::alongside(client, &workspaces, scenario, control_agents),
        concierge
    );
    let (control, concierge) = (control?, concierge?);
    load.measure(false);
    printers.measure(false);
    let ended = Instant::now();
    let pty_after = process::pty_cpu_ns(daemon.pid);
    let after = metrics(client).await?;
    let switches = load.switch_probe(&workspaces, scenario.switches).await?;
    let app = match &options.app {
        Some(binary) => {
            let refresh_hz =
                refresh_hz.ok_or_else(|| BenchError::Setup(MISSING_REFRESH.to_owned()))?;
            Some(
                app::start(
                    binary,
                    root,
                    &workspaces,
                    (refresh_hz, options.soak),
                    environments,
                )
                .await?,
            )
        }
        None => None,
    };
    let terminals = printers.count();
    let (quiet, terminal) = wind_down(&load, printers, scenario).await?;
    let app = match app {
        Some(running) => Some(running.finish(quiet).await?),
        None => None,
    };
    Ok(Loaded {
        load: (started, ended),
        quiet,
        before,
        after,
        seen: load.finish().await,
        switches,
        recording,
        app,
        terminal,
        terminals,
        printers_started,
        pty_cpu_ns: (pty_before, pty_after),
        control,
        concierge,
    })
}

#[cfg(target_os = "linux")]
fn start_recording(
    options: &Options,
    pid: u32,
    load: Duration,
) -> Result<Option<Recording>, BenchError> {
    options
        .flamegraph
        .as_ref()
        .map(|_| profile::record(pid, load, &options.out))
        .transpose()
}

/// What [`start`] started.
struct Underway {
    /// The Workspaces, the visible one first.
    workspaces: Vec<WorkspaceId>,
    load: Load,
    printers: Printers,
    /// When the printers started.
    printers_started: Instant,
    /// The control Sessions a soak prepared before its warm-up.
    control_agents: Option<control::Agents>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ControlTiming {
    BeforeWarmUp,
    AtLoad,
}

const fn control_timing(soak: bool) -> ControlTiming {
    if soak {
        ControlTiming::BeforeWarmUp
    } else {
        ControlTiming::AtLoad
    }
}

/// Creates the Workspaces, with the diff fixture in the visible one when
/// the app is measured, starts their Sessions and, given a printer, their
/// printers.
async fn start(
    options: &Options,
    scenario: &Scenario,
    client: &Client,
    repos: &[PathBuf],
    root: &Path,
) -> Result<Underway, BenchError> {
    crate::integrations::seed_if_app(options.app.is_some(), client, repos, root).await?;
    let workspaces = load::workspaces(client, repos, scenario.workspaces_per_project).await?;
    let visible = *workspaces
        .first()
        .ok_or_else(|| BenchError::Setup("no Workspace".to_owned()))?;
    if options.app.is_some() {
        diff_fixture(client, visible, root).await?;
    }
    let mut load = Load::open(client, visible).await?;
    load.start_sessions(&workspaces, scenario).await?;
    let printers_started = Instant::now();
    let printing = if options.printer.is_some() {
        &workspaces[..]
    } else {
        &[]
    };
    let printers = Printers::start(client, printing).await?;
    let control_agents = match control_timing(options.soak) {
        ControlTiming::BeforeWarmUp => Some(control::prepare(client, &workspaces, scenario).await?),
        ControlTiming::AtLoad => None,
    };
    Ok(Underway {
        workspaces,
        load,
        printers,
        printers_started,
        control_agents,
    })
}

/// Changes the diff fixture in `visible`'s worktree (phase 10), which the
/// daemon names.
async fn diff_fixture(
    client: &Client,
    visible: WorkspaceId,
    root: &Path,
) -> Result<(), BenchError> {
    let detail = client
        .subscribe_workspace(visible)
        .await
        .map_err(|error| BenchError::Setup(format!("reading the visible Workspace: {error}")))?;
    crate::diff::change(&detail.detail().path, root)
        .map_err(|error| BenchError::Setup(format!("changing the diff fixture: {error}")))
}

/// The display refresh rate the app measures against. A daemon-only run
/// does not need one; an app run fails before its long scenario when the
/// machine and `--refresh-hz` supplied none.
fn app_refresh_hz(options: &Options, machine: &Machine) -> Result<Option<f64>, BenchError> {
    if options.app.is_none() {
        return Ok(None);
    }
    machine
        .displays
        .iter()
        .map(|screen| screen.refresh_hz)
        .find(|refresh| refresh.is_finite() && *refresh > 0.0)
        .map(Some)
        .ok_or_else(|| BenchError::Setup(MISSING_REFRESH.to_owned()))
}

/// Stops the streams, lets the daemon settle, stops following the visible
/// terminal and times the hidden window, then stops the printers, lets it
/// settle again and times the idle window.
async fn wind_down(
    load: &Load,
    mut printers: Printers,
    scenario: &Scenario,
) -> Result<(Quiet, terminals::Seen), BenchError> {
    load.stop_streams().await?;
    printers.hide().await;
    sleep(scenario.settle).await;
    load.ensure_settled()?;
    let hidden = timed(scenario.hidden).await;
    let terminal = printers.stop().await?;
    sleep(scenario.settle).await;
    let idle = timed(scenario.idle).await;
    load.ensure_settled()?;
    Ok((Quiet { hidden, idle }, terminal))
}

/// A window of `length`, waited out.
async fn timed(length: Duration) -> (Instant, Instant) {
    let started = Instant::now();
    sleep(length).await;
    (started, Instant::now())
}

/// The run's report.
fn report(
    options: &Options,
    scenario: &Scenario,
    daemon: &DaemonSide,
    loaded: &Loaded,
    machine: Machine,
    source: Source,
    started_at: String,
) -> Result<Report, BenchError> {
    Ok(Report {
        schema: REPORT_SCHEMA,
        commit: source.commit,
        dirty: source.dirty,
        started_at,
        profile: profile_of(&options.daemon),
        machine,
        scenario: scenario_info(options, scenario),
        measures: measures(options.soak, daemon, loaded)?,
        info: info(scenario, daemon, loaded),
        rss_series: stats::rss_series(&daemon.samples, daemon.epoch),
        root: None,
        flamegraph: None,
        app: loaded.app.clone(),
    })
}

/// The build profile a binary is from: the folder it is in.
fn profile_of(binary: &Path) -> String {
    binary.parent().and_then(Path::file_name).map_or_else(
        || "unknown".to_owned(),
        |name| name.to_string_lossy().into_owned(),
    )
}

fn scenario_info(options: &Options, scenario: &Scenario) -> ScenarioInfo {
    let workspaces = scenario.projects * scenario.workspaces_per_project;
    ScenarioInfo {
        sessions: workspaces * scenario.sessions_per_workspace,
        workspaces,
        projects: scenario.projects,
        visible_sessions: scenario.sessions_per_workspace,
        scripts: scenario.scripts.iter().map(ToString::to_string).collect(),
        rate: options.rate,
        seed: options.seed,
        slow: options.slow,
        soak: options.soak,
        warm_up_seconds: scenario.warm_up.as_secs(),
        load_seconds: scenario.load.as_secs(),
        idle_seconds: scenario.idle.as_secs(),
        terminals: workspaces,
        terminal_lines_per_s: workspaces * terminals::LINES_PER_S,
        hidden_seconds: scenario.hidden.as_secs(),
    }
}

/// Milliseconds of `nanos`.
fn ms(nanos: u64) -> f64 {
    float(nanos) / 1e6
}

/// Milliseconds of `duration`.
fn duration_ms(duration: Duration) -> f64 {
    duration.as_secs_f64() * 1e3
}

/// Each gated budget, measured.
fn measures(soak: bool, daemon: &DaemonSide, loaded: &Loaded) -> Result<Vec<Measure>, BenchError> {
    let unmeasured = |what: &str| BenchError::Run(format!("no {what} was measured"));
    let (load_start, load_end) = loaded.load;
    let load = stats::window(&daemon.samples, load_start, load_end);
    let (idle_start, idle_end) = loaded.quiet.idle;
    let idle = stats::window(&daemon.samples, idle_start, idle_end);
    let mut latency = loaded.seen.latency.samples.clone();
    latency.sort_unstable();
    let p99 = percentile(&latency, 990).ok_or_else(|| unmeasured("stamped delta"))?;
    let mut lines = loaded.terminal.samples.clone();
    lines.sort_unstable();
    let lines_p99 = match loaded.terminals {
        0 => None,
        _ => Some(percentile(&lines, 990).ok_or_else(|| unmeasured("stamped terminal line"))?),
    };
    let cpu = |window: &[Sample]| {
        stats::mean_cpu(window, |sample| sample.daemon_cpu_ns).ok_or_else(|| unmeasured("CPU"))
    };
    let rss = stats::max_rss(load).ok_or_else(|| unmeasured("RSS"))?;
    let mut measures = vec![
        Measure::new(Budget::DaemonReady, duration_ms(daemon.ready)),
        Measure::new(Budget::UpdateLatencyP99, ms(p99)),
    ];
    measures.extend(lines_p99.map(|p99| Measure::new(Budget::TerminalLatencyP99, ms(p99))));
    measures.extend([
        Measure::new(Budget::DaemonCpuLoad, cpu(load)?),
        Measure::new(Budget::DaemonRssLoad, float(rss) / 1e6),
        Measure::new(Budget::DaemonCpuIdle, cpu(idle)?),
    ]);
    if soak {
        let minute_before = |end: Instant| end.checked_sub(SOAK_MEDIAN).unwrap_or(end);
        let baseline = stats::window(&daemon.samples, minute_before(load_start), load_start);
        let last = stats::window(&daemon.samples, minute_before(load_end), load_end);
        let growth = stats::rss_growth(baseline, last).ok_or_else(|| unmeasured("RSS growth"))?;
        measures.push(Measure::new(Budget::SoakRssGrowth, growth));
    }
    measures.push(Measure::new(
        Budget::DaemonReadyLoaded,
        duration_ms(daemon.ready_loaded),
    ));
    measures.push(gate::measure());
    measures.push(loaded.control);
    if let Some(app) = &loaded.app {
        measures.extend(app_measures(app, cpu(idle)?));
    }
    Ok(measures)
}

/// The app's budgets, measured; `daemon_idle` is the daemon's CPU over the
/// same idle window.
fn app_measures(app: &AppInfo, daemon_idle: f64) -> Vec<Measure> {
    let worst = |values: &mut dyn Iterator<Item = f64>| values.fold(0.0, f64::max);
    let streams = || {
        app.report.phases.iter().filter_map(|phase| match phase {
            AppPhase::Stream { frame_ms, .. } => Some(*frame_ms),
            _ => None,
        })
    };
    let mut measures = vec![
        Measure::new(
            Budget::AppColdStart,
            worst(&mut app.cold_starts_ms.iter().copied()),
        ),
        Measure::new(
            Budget::AppFrameP99,
            worst(&mut streams().map(|frames| frames.p99)),
        ),
        Measure::new(
            Budget::AppFrameMax,
            worst(&mut streams().map(|frames| frames.max)),
        ),
    ];
    for phase in &app.report.phases {
        match phase {
            AppPhase::Typing { input_ms, .. } => {
                measures.push(Measure::new(Budget::AppInputP99, input_ms.p99));
            }
            AppPhase::Switch { switch_ms, .. } => {
                measures.push(Measure::new(Budget::AppSwitchP99, switch_ms.p99));
            }
            AppPhase::OpenTranscript { first_paint_ms, .. } => {
                measures.push(Measure::new(
                    Budget::AppTranscriptFirstPaint,
                    first_paint_ms.max,
                ));
            }
            AppPhase::Fling { frame_ms, .. } => {
                measures.push(Measure::new(Budget::AppFlingFrameP99, frame_ms.p99));
                measures.push(Measure::new(Budget::AppFlingFrameMax, frame_ms.max));
            }
            AppPhase::TerminalsHidden {
                terminal_frames, ..
            } => measures.push(Measure::new(
                Budget::AppTerminalFramesHidden,
                float(*terminal_frames),
            )),
            AppPhase::DiffOpen {
                cold: true,
                first_paint_ms,
                ..
            } => measures.push(Measure::new(
                Budget::AppDiffOpenFirstPaint,
                first_paint_ms.max,
            )),
            AppPhase::OpenSettings { open_ms, .. } => {
                measures.push(Measure::new(Budget::AppSettingsOpenP99, open_ms.p99));
            }
            AppPhase::PaletteTyping { input_ms, .. } => {
                measures.push(Measure::new(Budget::AppPaletteInputP99, input_ms.p99));
            }
            AppPhase::Stream { .. }
            | AppPhase::DiffScroll { .. }
            | AppPhase::ComposerTyping { .. }
            | AppPhase::DiffOpen { cold: false, .. } => {}
        }
    }
    measures.extend(worst_of_steps(app));
    measures.extend(
        app.rss_growth
            .map(|growth| Measure::new(Budget::AppSoakRssGrowth, growth)),
    );
    measures.extend([
        Measure::new(
            Budget::AppCpuLoad,
            worst(&mut app.cpu_by_stream.iter().map(|(_, cpu)| *cpu)),
        ),
        Measure::new(Budget::AppRssLoad, app.rss_peak_mb),
        Measure::new(Budget::AppDaemonCpuIdle, app.cpu_idle + daemon_idle),
        Measure::new(
            Budget::AppCpuHiddenTerminals,
            app.cpu_hidden_terminals - app.cpu_idle,
        ),
    ]);
    measures
}

/// The budgets the app measures more than once, at their worst: the
/// unified and the split diff scroll, and the composer's typing steps.
fn worst_of_steps(app: &AppInfo) -> Vec<Measure> {
    let worst = |values: &mut dyn Iterator<Item = f64>| values.fold(0.0, f64::max);
    let mut measures = Vec::new();
    // The worst of the unified and the split scroll, as of the streams.
    let scrolls = || {
        app.report.phases.iter().filter_map(|phase| match phase {
            AppPhase::DiffScroll { frame_ms, .. } => Some(*frame_ms),
            _ => None,
        })
    };
    if scrolls().next().is_some() {
        measures.extend([
            Measure::new(
                Budget::AppDiffScrollFrameP99,
                worst(&mut scrolls().map(|frames| frames.p99)),
            ),
            Measure::new(
                Budget::AppDiffScrollFrameMax,
                worst(&mut scrolls().map(|frames| frames.max)),
            ),
        ]);
    }
    let composing = app.report.phases.iter().filter_map(|phase| match phase {
        AppPhase::ComposerTyping { input_ms, .. } => Some(input_ms.p99),
        _ => None,
    });
    if let Some(p99) = composing.reduce(f64::max) {
        measures.push(Measure::new(Budget::AppComposerInputP99, p99));
    }
    measures
}

/// What was measured without a budget.
fn info(scenario: &Scenario, daemon: &DaemonSide, loaded: &Loaded) -> Info {
    let load = stats::window(&daemon.samples, loaded.load.0, loaded.load.1);
    let seconds = loaded.load.1.duration_since(loaded.load.0).as_secs_f64();
    let per_second = |count: u64| float(count) / seconds;
    let (before, after) = (&loaded.before, &loaded.after);
    let rate =
        |count: fn(&DaemonMetrics) -> u64| per_second(count(after).saturating_sub(count(before)));
    let seen = &loaded.seen;
    let mut latency = seen.latency.samples.clone();
    latency.sort_unstable();
    let mut switches = loaded.switches.clone();
    switches.sort_unstable();
    let visible = f64::from(scenario.sessions_per_workspace);
    Info {
        latency_p50_ms: percentile(&latency, 500).map(ms),
        latency_p95_ms: percentile(&latency, 950).map(ms),
        latency_max_ms: latency.last().copied().map(ms),
        latency_samples: u64::try_from(latency.len()).unwrap_or(u64::MAX),
        latency_negative: seen.latency.negative,
        events_in_per_s: rate(|metrics| metrics.events_in),
        deltas_in_per_s: rate(|metrics| metrics.deltas_in),
        entries_stored_per_s: rate(|metrics| metrics.entries_stored),
        store_commits_per_s: rate(|metrics| metrics.store_commits),
        store_failures: after.store_failures,
        frames_out_per_s: rate(|metrics| metrics.frames_out),
        bytes_out_per_s: rate(|metrics| metrics.bytes_out),
        resyncs: after.resyncs.saturating_sub(before.resyncs),
        sessions_running: after.sessions,
        client_updates_per_s: per_second(seen.updates),
        client_disconnects: seen.disconnects + loaded.terminal.disconnects,
        failed_requests: seen.refused,
        switch_p50_ms: percentile(&switches, 500).map(ms),
        switch_p99_ms: percentile(&switches, 990).map(ms),
        words_per_s_per_session: per_second(seen.latency.words) / visible,
        tool_calls_per_min_per_session: per_second(seen.latency.tool_calls) * 60.0 / visible,
        daemon_cpu_load_p95_1s: stats::daemon_cpu_p95_of_seconds(load),
        bench_cpu_load: stats::mean_cpu(load, |sample| sample.bench_cpu_ns),
        concierge: loaded.concierge.clone(),
        ..terminal_info(daemon, loaded, seconds)
    }
}

/// What the terminals showed, without a budget.
fn terminal_info(daemon: &DaemonSide, loaded: &Loaded, seconds: f64) -> Info {
    let mut lines = loaded.terminal.samples.clone();
    lines.sort_unstable();
    let terminals = u32::try_from(loaded.terminals).unwrap_or(u32::MAX);
    let per_terminal = |value: f64| (terminals > 0).then(|| value / f64::from(terminals));
    let (pty_before, pty_after) = loaded.pty_cpu_ns;
    let pty_cpu = pty_before
        .zip(pty_after)
        .map(|(before, after)| float(after.saturating_sub(before)) / 1e9 / seconds * 100.0);
    let rss = |at| stats::rss_at(&daemon.samples, at);
    let grown = match (
        rss(loaded.printers_started),
        rss(loaded.printers_started + PRINTERS_GROWN),
    ) {
        (Some(before), Some(after)) => per_terminal(float(after.saturating_sub(before)) / 1e6),
        _ => None,
    };
    Info {
        terminal_latency_p50_ms: percentile(&lines, 500).map(ms),
        terminal_latency_max_ms: lines.last().copied().map(ms),
        terminal_latency_samples: u64::try_from(lines.len()).unwrap_or(u64::MAX),
        daemon_cpu_per_terminal: pty_cpu.and_then(per_terminal),
        daemon_rss_per_terminal: grown,
        terminal_frames_out_per_s: float(loaded.terminal.frames) / seconds,
        terminal_bytes_out_per_s: float(loaded.terminal.bytes) / seconds,
        ..Info::default()
    }
}

/// `report.json`: the report with its misses.
#[derive(Serialize)]
struct ReportFile<'a> {
    #[serde(flatten)]
    report: &'a Report,
    misses: Vec<Miss>,
}

/// Writes `report.json` and `report.md` into `out`.
fn write(report: &Report, out: &Path) -> Result<(), BenchError> {
    let file = ReportFile {
        report,
        misses: report.misses(),
    };
    let unwritable = |name: &str, error: &dyn std::fmt::Display| {
        BenchError::Run(format!("{}: {error}", out.join(name).display()))
    };
    let mut json =
        serde_json::to_string_pretty(&file).map_err(|error| unwritable("report.json", &error))?;
    json.push('\n');
    fs::write(out.join("report.json"), json).map_err(|error| unwritable("report.json", &error))?;
    fs::write(out.join("report.md"), report.markdown())
        .map_err(|error| unwritable("report.md", &error))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::time::Duration;

    use super::{
        ControlTiming, Source, app_refresh_hz, control_timing, profile_of, scenario,
        source_is_stable,
    };
    use crate::{Machine, Options, Scenario, Screen};

    fn options() -> Options {
        Options {
            scripts: "/x/scripts".into(),
            ..Options::default()
        }
    }

    #[test]
    fn the_soak_and_the_window_overrides_reshape_the_scenario() {
        let soak = scenario(&Options {
            soak: true,
            warm_up: Some(Duration::from_secs(2)),
            idle: Some(Duration::from_secs(3)),
            ..options()
        })
        .unwrap();

        assert_eq!(soak.warm_up, Duration::from_secs(2));
        assert_eq!(soak.load, Scenario::SOAK_LOAD);
        assert_eq!(soak.idle, Duration::from_secs(3));
        assert_eq!(scenario(&options()).unwrap(), Scenario::FULL);
    }

    #[test]
    fn the_soak_keeps_its_warm_up_without_an_override() {
        let soak = scenario(&Options {
            soak: true,
            ..options()
        })
        .unwrap();

        assert_eq!(soak.warm_up, Scenario::SOAK_WARM_UP);
    }

    #[test]
    fn a_soak_prepares_control_agents_before_warm_up() {
        assert_eq!(control_timing(true), ControlTiming::BeforeWarmUp);
    }

    #[test]
    fn a_regular_run_starts_control_agents_at_load() {
        assert_eq!(control_timing(false), ControlTiming::AtLoad);
    }

    #[test]
    fn a_run_that_could_measure_nothing_is_refused() {
        assert!(scenario(&Options::default()).is_err(), "relative scripts");
        assert!(
            scenario(&Options {
                rate: 0.0,
                ..options()
            })
            .is_err()
        );
        assert!(
            scenario(&Options {
                rate: f64::NAN,
                ..options()
            })
            .is_err()
        );
        let empty = Scenario {
            sessions_per_workspace: 0,
            ..Scenario::GATE
        };
        assert!(
            scenario(&Options {
                scenario: empty,
                ..options()
            })
            .is_err()
        );
        assert!(
            scenario(&Options {
                load: Some(Duration::ZERO),
                ..options()
            })
            .is_err()
        );
        assert!(
            scenario(&Options {
                warm_up: Some(Duration::ZERO),
                ..options()
            })
            .is_err()
        );
    }

    #[test]
    fn an_app_requires_a_real_display_refresh_rate() {
        let with_app = Options {
            app: Some("/x/ensemblr-app".into()),
            ..options()
        };

        let error = app_refresh_hz(&with_app, &Machine::default()).unwrap_err();
        assert!(error.to_string().contains("pass --refresh-hz"), "{error}");

        let machine = Machine {
            displays: vec![Screen {
                name: "Built-in Display".to_owned(),
                width: 3024,
                height: 1964,
                refresh_hz: 120.0,
            }],
            ..Machine::default()
        };
        assert_eq!(app_refresh_hz(&with_app, &machine).unwrap(), Some(120.0));
        assert_eq!(
            app_refresh_hz(&options(), &Machine::default()).unwrap(),
            None
        );
    }

    #[test]
    fn the_profile_is_the_binarys_folder() {
        assert_eq!(
            profile_of(Path::new("target/release/ensemblr-daemon")),
            "release"
        );
        assert_eq!(profile_of(Path::new("ensemblr-daemon")), "unknown");
    }

    #[test]
    fn a_run_refuses_a_checkout_that_changes_while_measured() {
        let clean = Source {
            commit: "before".to_owned(),
            dirty: false,
        };
        assert_eq!(source_is_stable(clean.clone(), &clean).unwrap(), clean);

        for changed in [
            Source {
                commit: "after".to_owned(),
                dirty: false,
            },
            Source {
                commit: "before".to_owned(),
                dirty: true,
            },
        ] {
            let error = source_is_stable(clean.clone(), &changed).unwrap_err();
            assert!(
                error
                    .to_string()
                    .contains("checkout changed while measuring"),
                "{error}"
            );
        }
    }
}
