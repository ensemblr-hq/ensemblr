//! Running the app: its cold starts, then the measured run in its
//! real window, sampled through the operating system, left open idle until the bench's
//! idle window ends. The display must be this desktop's, visible and
//! uncovered: a compositor sends a hidden window no frame callbacks, so
//! its frames would vanish and look cheap.

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, Instant};

use ensemblr_core::product::Product;
use ensemblr_core::{SessionId, WorkspaceId};
use ensemblr_fake_harness::monotonic_nanos;
use serde::{Deserialize, Serialize};
use tokio::process::Child;
use tokio::time::sleep;

use super::{AppInfo, AppPhase, AppReport};
use crate::BenchError;
use crate::proc::{Sample, Sampler};
use crate::setup;
use crate::stats::{self, float};

/// Cold starts, the first of which warms the caches and isn't counted.
const COLD_STARTS: usize = 6;

/// How long one cold start may take to report.
const COLD_PATIENCE: Duration = Duration::from_secs(60);

/// How much longer than its steps the measured run may take to report.
const RUN_SLACK: Duration = Duration::from_secs(60);

/// How often the report file is looked for.
const LOOK_EVERY: Duration = Duration::from_millis(250);

/// The fewest frames a second a stream step may draw: well under the
/// Working mark's 30 fps (ADR 0161), which runs whenever an agent works.
/// Fewer means the window wasn't on screen.
const FEWEST_FRAMES_PER_S: f64 = 4.0;

/// What the app plays.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct AppScenario {
    pub(crate) window: AppSize,
    pub(crate) refresh_hz: f64,
    pub(crate) visible_workspace: String,
    pub(crate) warmup_ms: u64,
    pub(crate) steps: Vec<AppStep>,
    pub(crate) stay_open: bool,
    /// Other Environments the app is connected to; it isn't ready until each
    /// is (phase 19).
    #[serde(default)]
    pub(crate) environments: usize,
}

/// A window's size, in logical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct AppSize {
    pub(crate) width: f32,
    pub(crate) height: f32,
}

/// One step of the app's scenario.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "step", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum AppStep {
    Stream {
        label: String,
        ms: u64,
    },
    Typing {
        ms: u64,
        keys_per_s: u32,
    },
    Switch {
        count: u32,
        every_ms: u64,
        workspaces: Vec<String>,
    },
    View {
        view: AppView,
    },
    /// Opens the long Session's tab cold `repeat` times (phase 8).
    OpenTranscript {
        session: String,
        repeat: u32,
    },
    /// Flings up through the long Session's timeline (phase 8).
    Fling {
        session: String,
        px_per_s: u32,
        ms: u64,
    },
    /// Types into the composer of the visible Workspace's tab while its
    /// Sessions stream, with `prefill_chars` in the draft first (phase 8).
    ComposerTyping {
        label: String,
        ms: u64,
        keys_per_s: u32,
        prefill_chars: u32,
    },
    /// Opens or closes the dock on `tab` (phase 9).
    Dock {
        open: bool,
        tab: AppDockTab,
    },
    /// Counts the terminal frames the app receives for `ms`, the dock
    /// closed and the run terminal printing (phase 9).
    TerminalsHidden {
        ms: u64,
    },
    /// Opens the diffs of `files`, in turn, `count` times, cold or warm
    /// (phase 10).
    DiffOpen {
        label: String,
        files: Vec<String>,
        count: u32,
        cold: bool,
    },
    /// Scrolls down `file`'s diff for `ms`, unified or split (phase 10).
    DiffScroll {
        label: String,
        file: String,
        ms: u64,
        px_per_s: u32,
        split: bool,
    },
    /// Opens Settings `count` times, round `panes`, leaving it between two
    /// (phase 15).
    OpenSettings {
        count: u32,
        panes: Vec<String>,
    },
    /// Opens the command palette over `workspace` and types `keys` keys
    /// (phase 15).
    PaletteTyping {
        keys: u32,
        keys_per_s: u32,
        workspace: Option<String>,
    },
}

/// The dock's tab a step shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum AppDockTab {
    /// The run script's: the bench's printer.
    Run,
}

/// A view a step shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum AppView {
    Workspace,
    Board,
    History,
}

/// The measured run's scenario: ADR 0108's 50 agents streaming at
/// 1920 × 1080, `visible` on screen, its dock open on the printing run
/// terminal and then closed (phase 9), then typing into the sidebar's
/// filter and the composer, the `long` transcript opened and flung
/// through where setup made one (phase 8), the big diffs opened and
/// scrolled through where setup made them (phase 10), switching round
/// `workspaces`, Settings opened and the palette typed into over the
/// 10,000 files (phase 15), and the Board; then back to the Workspace,
/// whose collapsed dock the hidden window measures.
fn measured(
    visible: WorkspaceId,
    workspaces: &[WorkspaceId],
    (long, diff): (Option<SessionId>, bool),
    refresh_hz: f64,
) -> AppScenario {
    let transcript = long.into_iter().flat_map(|long| {
        [
            AppStep::OpenTranscript {
                session: long.to_string(),
                repeat: 20,
            },
            AppStep::Fling {
                session: long.to_string(),
                px_per_s: 6000,
                ms: 10_000,
            },
        ]
    });
    let diffs = diff.then(diff_steps).into_iter().flatten();
    let settings = diff.then(|| settings_steps(visible)).into_iter().flatten();
    AppScenario {
        window: AppSize {
            width: 1920.,
            height: 1080.,
        },
        refresh_hz,
        visible_workspace: visible.to_string(),
        warmup_ms: 3000,
        steps: vec![
            AppStep::Stream {
                label: "stream".to_owned(),
                ms: 60_000,
            },
            AppStep::Dock {
                open: true,
                tab: AppDockTab::Run,
            },
            AppStep::Stream {
                label: "dock-open".to_owned(),
                ms: 30_000,
            },
            AppStep::Dock {
                open: false,
                tab: AppDockTab::Run,
            },
            AppStep::TerminalsHidden { ms: 15_000 },
            AppStep::Typing {
                ms: 20_000,
                keys_per_s: 12,
            },
            AppStep::ComposerTyping {
                label: "typing-composer".to_owned(),
                ms: 20_000,
                keys_per_s: 12,
                prefill_chars: 0,
            },
            AppStep::ComposerTyping {
                label: "typing-long-draft".to_owned(),
                ms: 10_000,
                keys_per_s: 12,
                prefill_chars: 4000,
            },
        ]
        .into_iter()
        .chain(transcript)
        .chain(diffs)
        .chain(settings)
        .chain([
            AppStep::Switch {
                count: 60,
                every_ms: 500,
                workspaces: workspaces.iter().map(ToString::to_string).collect(),
            },
            AppStep::View {
                view: AppView::Board,
            },
            AppStep::Stream {
                label: "board".to_owned(),
                ms: 30_000,
            },
            AppStep::View {
                view: AppView::Workspace,
            },
        ])
        .collect(),
        stay_open: true,
        environments: 0,
    }
}

/// Phase 10's steps: 30 cold opens round the big files, 30 warm ones,
/// then scrolling `big.rs` unified and split.
fn diff_steps() -> [AppStep; 4] {
    let files = || crate::diff::BIG.map(str::to_owned).to_vec();
    let scroll = |label: &str, ms, split| AppStep::DiffScroll {
        label: label.to_owned(),
        file: crate::diff::BIG[0].to_owned(),
        ms,
        px_per_s: 3000,
        split,
    };
    [
        AppStep::DiffOpen {
            label: "diff-open".to_owned(),
            files: files(),
            count: 30,
            cold: true,
        },
        AppStep::DiffOpen {
            label: "diff-open-warm".to_owned(),
            files: files(),
            count: 30,
            cold: false,
        },
        scroll("diff-scroll", 30_000, false),
        scroll("diff-scroll-split", 15_000, true),
    ]
}

/// Phase 15's steps: 30 cold opens of Settings round three panes, then
/// 200 keys into the palette over `visible`, which holds the 10,000 files.
fn settings_steps(visible: WorkspaceId) -> [AppStep; 2] {
    [
        AppStep::OpenSettings {
            count: 30,
            panes: ["general", "models", "harnesses"]
                .map(str::to_owned)
                .to_vec(),
        },
        AppStep::PaletteTyping {
            keys: 200,
            keys_per_s: 12,
            workspace: Some(visible.to_string()),
        },
    ]
}

/// How many times the soak plays [`soak_cycle`], about 45 s each, so its
/// 30 minutes after the warm-up are covered with room to spare.
const SOAK_CYCLES: usize = 48;

/// The app's soak warm-up, whose last minute is the baseline.
const SOAK_WARM_UP: Duration = Duration::from_mins(5);

/// How far back the soak's medians reach.
const SOAK_MEDIAN: Duration = Duration::from_mins(1);

/// The soak's run (`--soak`): [`soak_cycle`] again and again for about 36
/// minutes, so what each step holds either comes back or shows as growth.
fn soaked(
    visible: WorkspaceId,
    workspaces: &[WorkspaceId],
    fixtures: (Option<SessionId>, bool),
    refresh_hz: f64,
) -> AppScenario {
    let cycle = soak_cycle(visible, workspaces, fixtures);
    AppScenario {
        steps: (0..SOAK_CYCLES).flat_map(|_| cycle.clone()).collect(),
        ..measured(visible, workspaces, fixtures, refresh_hz)
    }
}

/// Under a minute of use: stream, the dock, the composer, the long transcript
/// and the big diffs where setup made them, a round of switches that ends
/// on `visible`, and the Board.
fn soak_cycle(
    visible: WorkspaceId,
    workspaces: &[WorkspaceId],
    (long, diff): (Option<SessionId>, bool),
) -> Vec<AppStep> {
    let stream = |label: &str, ms| AppStep::Stream {
        label: label.to_owned(),
        ms,
    };
    let dock = |open| AppStep::Dock {
        open,
        tab: AppDockTab::Run,
    };
    let view = |view| AppStep::View { view };
    let mut round: Vec<String> = workspaces
        .iter()
        .filter(|workspace| **workspace != visible)
        .map(ToString::to_string)
        .collect();
    round.push(visible.to_string());
    let mut steps = vec![
        stream("soak-stream", 10_000),
        dock(true),
        stream("soak-dock-open", 5_000),
        dock(false),
        AppStep::ComposerTyping {
            label: "soak-composer".to_owned(),
            ms: 5_000,
            keys_per_s: 12,
            prefill_chars: 0,
        },
    ];
    steps.extend(long.into_iter().flat_map(|long| {
        [
            AppStep::OpenTranscript {
                session: long.to_string(),
                repeat: 5,
            },
            AppStep::Fling {
                session: long.to_string(),
                px_per_s: 6000,
                ms: 3_000,
            },
        ]
    }));
    steps.extend(
        diff.then(|| {
            [
                AppStep::DiffOpen {
                    label: "soak-diff-open".to_owned(),
                    files: crate::diff::BIG.map(str::to_owned).to_vec(),
                    count: 4,
                    cold: true,
                },
                AppStep::DiffScroll {
                    label: "soak-diff-scroll".to_owned(),
                    file: crate::diff::BIG[0].to_owned(),
                    ms: 5_000,
                    px_per_s: 3000,
                    split: false,
                },
            ]
        })
        .into_iter()
        .flatten(),
    );
    steps.extend([
        AppStep::Switch {
            count: u32::try_from(round.len() * 2).unwrap_or(u32::MAX),
            every_ms: 500,
            workspaces: round,
        },
        view(AppView::Board),
        stream("soak-board", 5_000),
        view(AppView::Workspace),
    ]);
    steps
}

/// A cold start's scenario: interactive, then quit.
fn cold(visible: WorkspaceId, refresh_hz: f64) -> AppScenario {
    AppScenario {
        warmup_ms: 0,
        steps: Vec::new(),
        stay_open: false,
        ..measured(visible, &[], (None, false), refresh_hz)
    }
}

/// How long `scenario`'s steps take.
fn length(scenario: &AppScenario) -> Duration {
    let ms = scenario.warmup_ms
        + scenario
            .steps
            .iter()
            .map(|step| match step {
                AppStep::Stream { ms, .. }
                | AppStep::Typing { ms, .. }
                | AppStep::Fling { ms, .. }
                | AppStep::ComposerTyping { ms, .. }
                | AppStep::DiffScroll { ms, .. }
                | AppStep::TerminalsHidden { ms } => *ms,
                AppStep::Switch {
                    count, every_ms, ..
                } => u64::from(*count) * every_ms,
                // Each open waits for its first paint, well under a second.
                AppStep::OpenTranscript { repeat, .. } => u64::from(*repeat) * 1000,
                AppStep::DiffOpen { count, .. } | AppStep::OpenSettings { count, .. } => {
                    u64::from(*count) * 1000
                }
                AppStep::PaletteTyping {
                    keys, keys_per_s, ..
                } => u64::from(*keys) * 1000 / u64::from((*keys_per_s).max(1)),
                AppStep::View { .. } | AppStep::Dock { .. } => 0,
            })
            .sum::<u64>();
    Duration::from_millis(ms)
}

/// The app, measured, running idle until the bench's idle window ends.
#[derive(Debug)]
pub(crate) struct Running {
    child: Child,
    sampler: Sampler,
    report: AppReport,
    cold_starts_ms: Vec<f64>,
    /// It played the soak.
    soak: bool,
}

/// Times the cold starts of the app at `binary` on `root`'s daemon, each of
/// which quits once it reported, then plays the measured run, or the soak's
/// with `soak`, with the agents streaming. Each scenario shows the first of
/// `workspaces`, assumes a screen of `refresh_hz` and waits for `environments`
/// other Environments to be connected; the run also switches round
/// `workspaces`. Returns the app
/// still running, with its resource sampler and its report.
///
/// # Errors
///
/// No graphical session, no Workspace, or an app that doesn't start, quits
/// early or doesn't report in time.
pub(crate) async fn start(
    binary: &Path,
    root: &Path,
    workspaces: &[WorkspaceId],
    (refresh_hz, soak): (f64, bool),
    environments: usize,
) -> Result<Running, BenchError> {
    graphical_session()?;
    let visible = *workspaces
        .first()
        .ok_or_else(|| BenchError::Setup("no Workspace".to_owned()))?;
    let mut cold_starts_ms = Vec::new();
    for run in 0..COLD_STARTS {
        let started = monotonic_nanos();
        let scenario = AppScenario {
            environments,
            ..cold(visible, refresh_hz)
        };
        let (mut child, report) = launch(binary, root, &scenario, run)?;
        let report = wait_for(&report, COLD_PATIENCE, &mut child).await?;
        let _quit = child.wait().await;
        let ms = float(report.interactive_at_monotonic_ns.saturating_sub(started)) / 1e6;
        if run > 0 {
            cold_starts_ms.push(ms);
        }
    }
    let fixtures = (setup::long_session(root), crate::diff::present(root));
    let scenario = if soak {
        soaked(visible, workspaces, fixtures, refresh_hz)
    } else {
        measured(visible, workspaces, fixtures, refresh_hz)
    };
    let scenario = AppScenario {
        environments,
        ..scenario
    };
    let (mut child, file) = launch(binary, root, &scenario, COLD_STARTS)?;
    let pid = child
        .id()
        .ok_or_else(|| BenchError::Run("the app quit as it started".to_owned()))?;
    let sampler = Sampler::start(pid)?;
    let report = wait_for(&file, length(&scenario) + RUN_SLACK, &mut child).await?;
    Ok(Running {
        child,
        sampler,
        report,
        cold_starts_ms,
        soak,
    })
}

/// Refuses an app measurement before its long setup when this process has
/// no graphical login to put the real window in.
#[cfg(target_os = "linux")]
fn graphical_session() -> Result<(), BenchError> {
    if std::env::var_os("WAYLAND_DISPLAY").is_some() || std::env::var_os("DISPLAY").is_some() {
        return Ok(());
    }
    Err(BenchError::Setup(
        "the app's measures need a graphical session: no WAYLAND_DISPLAY or DISPLAY".to_owned(),
    ))
}

/// Refuses an SSH-only session with no logged-in Aqua domain. `launchctl`
/// is the system's source of truth for whether this user's GUI session exists.
#[cfg(target_os = "macos")]
fn graphical_session() -> Result<(), BenchError> {
    let uid = std::process::Command::new("/usr/bin/id")
        .arg("-u")
        .output()
        .ok()
        .filter(|output| output.status.success())
        .map(|output| String::from_utf8_lossy(&output.stdout).trim().to_owned())
        .filter(|uid| !uid.is_empty())
        .ok_or_else(|| BenchError::Setup("couldn't determine the macOS user id".to_owned()))?;
    let status = std::process::Command::new("/bin/launchctl")
        .args(["print", &format!("gui/{uid}")])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|error| BenchError::Setup(format!("couldn't check the Aqua session: {error}")))?;
    if status.success() {
        return Ok(());
    }
    Err(BenchError::Setup(format!(
        "the app's measures need the logged-in macOS graphical session gui/{uid}"
    )))
}

/// The bench's windows after the load: the hidden one, the printers
/// printing with nobody watching, and the idle one, nothing running.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Quiet {
    pub(crate) hidden: (Instant, Instant),
    pub(crate) idle: (Instant, Instant),
}

impl Running {
    /// Quits the app once the bench's idle window is over, and works out
    /// what its samples show.
    pub(crate) async fn finish(mut self, quiet: Quiet) -> Result<AppInfo, BenchError> {
        let _killed = self.child.start_kill();
        let _quit = self.child.wait().await;
        let samples = self.sampler.finish();
        let cpu = |window: &[Sample], what: &str| {
            stats::mean_cpu(window, |sample| sample.daemon_cpu_ns)
                .ok_or_else(|| BenchError::Run(format!("no app CPU was measured {what}")))
        };
        let mut cpu_by_stream = Vec::new();
        for phase in &self.report.phases {
            if let AppPhase::Stream {
                label,
                from_ns,
                to_ns,
                frames,
                ..
            } = phase
            {
                let (from, to) = (instant_of(*from_ns), instant_of(*to_ns));
                let seconds = to.saturating_duration_since(from).as_secs_f64();
                if float(*frames) < FEWEST_FRAMES_PER_S * seconds {
                    return Err(BenchError::Run(format!(
                        "the app drew {frames} frames in {seconds:.0} s of {label}: was its window hidden or covered?"
                    )));
                }
                let window = stats::window(&samples, from, to);
                cpu_by_stream.push((label.clone(), cpu(window, label)?));
            }
        }
        let rss = stats::max_rss(&samples)
            .ok_or_else(|| BenchError::Run("no app RSS was measured".to_owned()))?;
        let (idle, hidden) = (quiet.idle, quiet.hidden);
        let cpu_idle = cpu(stats::window(&samples, idle.0, idle.1), "idle")?;
        let cpu_hidden_terminals = cpu(
            stats::window(&samples, hidden.0, hidden.1),
            "with the terminals hidden",
        )?;
        let (growth, rss_series) = soak_growth(&self.report, &samples);
        let rss_growth = growth.filter(|_| self.soak);
        Ok(AppInfo {
            cold_starts_ms: self.cold_starts_ms,
            report: self.report,
            cpu_by_stream,
            rss_peak_mb: float(rss) / 1e6,
            cpu_idle,
            cpu_hidden_terminals,
            rss_growth,
            rss_series,
        })
    }
}

/// The RSS growth, the last minute of the steps against the minute before
/// the soak's warm-up would end, and the RSS once a second; none without
/// steps.
fn soak_growth(report: &AppReport, samples: &[Sample]) -> (Option<f64>, Vec<(u64, u64)>) {
    let bounds = |phase: &AppPhase| match phase {
        AppPhase::Stream { from_ns, to_ns, .. }
        | AppPhase::Typing { from_ns, to_ns, .. }
        | AppPhase::Switch { from_ns, to_ns, .. }
        | AppPhase::OpenTranscript { from_ns, to_ns, .. }
        | AppPhase::Fling { from_ns, to_ns, .. }
        | AppPhase::ComposerTyping { from_ns, to_ns, .. }
        | AppPhase::TerminalsHidden { from_ns, to_ns, .. }
        | AppPhase::DiffOpen { from_ns, to_ns, .. }
        | AppPhase::DiffScroll { from_ns, to_ns, .. }
        | AppPhase::OpenSettings { from_ns, to_ns, .. }
        | AppPhase::PaletteTyping { from_ns, to_ns, .. } => (*from_ns, *to_ns),
    };
    let (Some(first), Some(last)) = (
        report.phases.first().map(bounds),
        report.phases.last().map(bounds),
    ) else {
        return (None, Vec::new());
    };
    let (from, to) = (instant_of(first.0), instant_of(last.1));
    let warm = from + SOAK_WARM_UP;
    let before = |end: Instant| end.checked_sub(SOAK_MEDIAN).unwrap_or(end);
    let growth = stats::rss_growth(
        stats::window(samples, before(warm), warm),
        stats::window(samples, before(to), to),
    );
    (growth, stats::rss_series(samples, from))
}

/// Spawns the app on `root`'s daemon to play `scenario`, the `run`th
/// launch: no inherited `ENSEMBLR_*` (ADR 0106), the display kept, its log
/// in `root`. Answers it and the report file it will write.
fn launch(
    binary: &Path,
    root: &Path,
    scenario: &AppScenario,
    run: usize,
) -> Result<(Child, PathBuf), BenchError> {
    let scenario_file = root.join(format!("app-scenario-{run}.json"));
    let report = root.join(format!("app-report-{run}.json"));
    let json = serde_json::to_string(scenario)
        .map_err(|error| setup::setup_failed("the app's scenario", &error))?;
    std::fs::write(&scenario_file, json)
        .map_err(|error| setup::setup_failed("the app's scenario", &error))?;
    let log = std::fs::File::create(root.join(format!("app-{run}.log")))
        .map_err(|error| setup::setup_failed("the app's log", &error))?;
    let errors = log
        .try_clone()
        .map_err(|error| setup::setup_failed("the app's log", &error))?;
    let mut command = setup::command(binary);
    command
        .env(Product::built().channel.spec().environment.dirs, root)
        .arg("--bench")
        .arg(&scenario_file)
        .arg("--bench-report")
        .arg(&report)
        .stdin(Stdio::null())
        .stdout(log)
        .stderr(errors);
    if let Some(shim) = crate::second::shim_path(root) {
        command.env("PATH", shim);
    }
    let child = tokio::process::Command::from(command)
        .kill_on_drop(true)
        .spawn()
        .map_err(|error| setup::setup_failed(&binary.display().to_string(), &error))?;
    Ok((child, report))
}

/// The report the app writes to `file`, within `patience`; an error when
/// the app quits without one. `child` is asked whether it quit before `file`
/// is read, so a report written just before quitting is never missed.
async fn wait_for(
    file: &Path,
    patience: Duration,
    child: &mut Child,
) -> Result<AppReport, BenchError> {
    let deadline = Instant::now() + patience;
    loop {
        let quit = child.try_wait();
        if let Ok(text) = std::fs::read_to_string(file) {
            return serde_json::from_str(&text).map_err(|error| {
                BenchError::Run(format!("the app's report {}: {error}", file.display()))
            });
        }
        if let Ok(Some(status)) = quit {
            return Err(BenchError::Run(format!(
                "the app quit ({status}) without a report; its log is beside {}",
                file.display()
            )));
        }
        if Instant::now() > deadline {
            return Err(BenchError::Run(format!(
                "the app didn't report within {} s",
                patience.as_secs()
            )));
        }
        sleep(LOOK_EVERY).await;
    }
}

/// The `Instant` of `ns` on `CLOCK_MONOTONIC`.
fn instant_of(ns: u64) -> Instant {
    let (now, clock) = (Instant::now(), monotonic_nanos());
    if ns <= clock {
        now.checked_sub(Duration::from_nanos(clock - ns))
            .unwrap_or(now)
    } else {
        now + Duration::from_nanos(ns - clock)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The JSON both sides' tests read; keep it the same as `ensemblr-app`'s
    /// (`src/app/bench/report.rs`).
    const SCENARIO: &str = r#"{"window":{"width":1920.0,"height":1080.0},"refresh_hz":60.0,"visible_workspace":"0192f2a0-7c1e-7d3a-9b4e-000000000001","warmup_ms":3000,"steps":[{"step":"stream","label":"stream","ms":60000},{"step":"dock","open":true,"tab":"run"},{"step":"stream","label":"dock-open","ms":30000},{"step":"dock","open":false,"tab":"run"},{"step":"terminals_hidden","ms":15000},{"step":"typing","ms":20000,"keys_per_s":12},{"step":"composer_typing","label":"typing-composer","ms":20000,"keys_per_s":12,"prefill_chars":0},{"step":"composer_typing","label":"typing-long-draft","ms":10000,"keys_per_s":12,"prefill_chars":4000},{"step":"switch","count":60,"every_ms":500,"workspaces":["0192f2a0-7c1e-7d3a-9b4e-000000000001","0192f2a0-7c1e-7d3a-9b4e-000000000002"]},{"step":"view","view":"board"},{"step":"stream","label":"board","ms":30000},{"step":"view","view":"workspace"}],"stay_open":true,"environments":0}"#;

    fn workspaces() -> [WorkspaceId; 2] {
        [
            "0192f2a0-7c1e-7d3a-9b4e-000000000001".parse().unwrap(),
            "0192f2a0-7c1e-7d3a-9b4e-000000000002".parse().unwrap(),
        ]
    }

    #[test]
    fn the_measured_run_is_the_scenario_the_app_reads() {
        let [visible, _] = workspaces();
        let scenario = measured(visible, &workspaces(), (None, false), 60.0);

        assert_eq!(serde_json::to_string(&scenario).unwrap(), SCENARIO);
        assert_eq!(
            serde_json::from_str::<AppScenario>(SCENARIO).unwrap(),
            scenario
        );
        assert_eq!(
            length(&scenario),
            Duration::from_secs(3 + 60 + 30 + 15 + 20 + 20 + 10 + 30 + 30)
        );
    }

    #[test]
    fn the_app_fixtures_add_phase_10_s_and_15_s_steps_before_the_switches() {
        let [visible, _] = workspaces();
        let scenario = measured(visible, &workspaces(), (None, true), 60.0);
        let json = serde_json::to_string(&scenario).unwrap();

        assert!(
            json.contains(r#"{"step":"diff_open","label":"diff-open","files":["big.rs","big.ts"],"count":30,"cold":true},{"step":"diff_open","label":"diff-open-warm","files":["big.rs","big.ts"],"count":30,"cold":false},{"step":"diff_scroll","label":"diff-scroll","file":"big.rs","ms":30000,"px_per_s":3000,"split":false},{"step":"diff_scroll","label":"diff-scroll-split","file":"big.rs","ms":15000,"px_per_s":3000,"split":true},{"step":"open_settings","count":30,"panes":["general","models","harnesses"]},{"step":"palette_typing","keys":200,"keys_per_s":12,"workspace":"0192f2a0-7c1e-7d3a-9b4e-000000000001"},{"step":"switch""#),
            "{json}"
        );
        let before = 3 + 60 + 30 + 15 + 20 + 20 + 10 + 30 + 30 + 30 + 30 + 30 + 15;
        // 30 opens at a second each, 200 keys at 12 a second.
        assert_eq!(
            length(&scenario),
            Duration::from_millis((before + 30) * 1000 + 16_666)
        );
    }

    #[test]
    fn the_soak_repeats_a_minute_of_use_that_ends_on_the_visible_workspace() {
        let [visible, other] = workspaces();
        let long: SessionId = "0192f2a0-7c1e-7d3a-9b4e-0000000000c1".parse().unwrap();
        let scenario = soaked(visible, &[visible, other], (Some(long), true), 60.0);
        let cycle = soak_cycle(visible, &[visible, other], (Some(long), true));

        assert_eq!(scenario.steps.len(), cycle.len() * SOAK_CYCLES);
        let Some(AppStep::Switch {
            count, workspaces, ..
        }) = cycle
            .iter()
            .find(|step| matches!(step, AppStep::Switch { .. }))
        else {
            panic!("no switches");
        };
        assert_eq!(workspaces, &[other.to_string(), visible.to_string()]);
        assert_eq!(*count, 4, "twice round, ending on the visible one");
        let minutes = length(&scenario).as_secs_f64() / 60.0;
        assert!((30.0..45.0).contains(&minutes), "{minutes}");
    }

    #[test]
    fn a_cold_start_only_waits_to_be_interactive() {
        let [visible, _] = workspaces();
        let scenario = cold(visible, 144.0);

        assert!(scenario.steps.is_empty() && !scenario.stay_open);
        assert_eq!(length(&scenario), Duration::ZERO);
    }

    #[test]
    fn report_times_come_back_as_instants() {
        let now = Instant::now();
        let back = instant_of(monotonic_nanos());

        assert!(back.saturating_duration_since(now) < Duration::from_secs(1));
    }
}
