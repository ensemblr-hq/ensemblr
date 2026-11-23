//! What a [`Report`] holds besides its measures, and `report.md`.

use std::fmt::Write as _;

use serde::Serialize;

use crate::Report;

/// The JSON report's schema version.
pub(crate) const REPORT_SCHEMA: u32 = 4;

/// The machine a run measured on. A field the machine doesn't tell is
/// `unknown` or 0.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Machine {
    /// The operating system, `Linux` or `macOS`.
    pub platform: String,
    /// The machine architecture, such as `x86_64` or `arm64`.
    pub architecture: String,
    /// The operating system's release version.
    pub os_version: String,
    /// The CPU's model name.
    pub cpu: String,
    /// Its hardware threads.
    pub threads: u32,
    /// Installed RAM, in bytes.
    pub ram_bytes: u64,
    /// Every display controller, vendor and device.
    pub gpu: String,
    /// The kernel's release.
    pub kernel: String,
    /// The enabled displays.
    pub displays: Vec<Screen>,
    /// `rustc -V`.
    pub rustc: String,
}

/// One enabled display.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Screen {
    /// Its output's name, `DP-1`.
    pub name: String,
    /// Its mode's width, in pixels; 0 when unknown.
    pub width: u32,
    /// Its mode's height, in pixels; 0 when unknown.
    pub height: u32,
    /// Its refresh rate, in Hz.
    pub refresh_hz: f64,
}

/// The scenario as it ran.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct ScenarioInfo {
    /// Sessions in all.
    pub sessions: u32,
    /// Workspaces in all.
    pub workspaces: u32,
    /// Projects.
    pub projects: u32,
    /// Child worktrees in each Workspace (phase 21).
    #[serde(default)]
    pub children_per_workspace: u32,
    /// Sessions of the Workspace on screen, followed in full.
    pub visible_sessions: u32,
    /// The scripts, round-robin.
    pub scripts: Vec<String>,
    /// The fake's rate.
    pub rate: f64,
    /// The fake's seed.
    pub seed: u64,
    /// Whether the fake's slow mode was on.
    pub slow: bool,
    /// Whether it was the soak.
    pub soak: bool,
    /// The warm-up before the load, in seconds.
    pub warm_up_seconds: u64,
    /// The measured load, in seconds.
    pub load_seconds: u64,
    /// The measured idle window, in seconds.
    pub idle_seconds: u64,
    /// Terminals printing, one per Workspace (phase 9).
    pub terminals: u32,
    /// The lines they print a second, in all.
    pub terminal_lines_per_s: u32,
    /// The hidden window, in seconds.
    pub hidden_seconds: u64,
}

/// What a run measured without a budget. Rates are per second of the
/// load window, from the daemon's counters (`Request::Metrics`).
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Info {
    /// Update latency p50, ms.
    pub latency_p50_ms: Option<f64>,
    /// Update latency p95, ms.
    pub latency_p95_ms: Option<f64>,
    /// The slowest update, ms.
    pub latency_max_ms: Option<f64>,
    /// Stamps the latency is measured from.
    pub latency_samples: u64,
    /// Stamps that arrived before they were made: a clock fault.
    pub latency_negative: u64,
    /// Events the daemon read from its Harnesses.
    pub events_in_per_s: f64,
    /// Of those, deltas.
    pub deltas_in_per_s: f64,
    /// Timeline entries stored.
    pub entries_stored_per_s: f64,
    /// Store transactions.
    pub store_commits_per_s: f64,
    /// Store transactions that failed during the run.
    pub store_failures: u64,
    /// Update frames written to clients.
    pub frames_out_per_s: f64,
    /// Bytes of those frames.
    pub bytes_out_per_s: f64,
    /// Session subscribers resynced during the load.
    pub resyncs: u64,
    /// Sessions with a Harness running at the end of the load.
    pub sessions_running: u64,
    /// Updates the bench's client read, every feed.
    pub client_updates_per_s: f64,
    /// Times one of the client's feeds lost the daemon.
    pub client_disconnects: u64,
    /// Requests the daemon refused while the bench drove its Sessions.
    pub failed_requests: u64,
    /// Opening another Workspace and its Sessions, p50, ms.
    pub switch_p50_ms: Option<f64>,
    /// The same, p99, ms.
    pub switch_p99_ms: Option<f64>,
    /// Words a visible Session wrote per second; ADR 0108 expects about
    /// 60 tokens.
    pub words_per_s_per_session: f64,
    /// Tool calls a visible Session made per minute; ADR 0108 expects
    /// about 12.
    pub tool_calls_per_min_per_session: f64,
    /// The daemon's CPU over 1-second windows of the load, p95, % of one
    /// core.
    pub daemon_cpu_load_p95_1s: Option<f64>,
    /// The bench's own CPU over the load, % of one core.
    pub bench_cpu_load: Option<f64>,
    /// Terminal latency p50, ms (phase 9).
    pub terminal_latency_p50_ms: Option<f64>,
    /// The slowest terminal line, ms.
    pub terminal_latency_max_ms: Option<f64>,
    /// Stamped lines the terminal latency is measured from.
    pub terminal_latency_samples: u64,
    /// The daemon's PTY threads' CPU over the load, per terminal, % of one
    /// core.
    pub daemon_cpu_per_terminal: Option<f64>,
    /// The daemon's RSS 5 s after the printers started less just before,
    /// per terminal, MB.
    pub daemon_rss_per_terminal: Option<f64>,
    /// Frames of the visible terminal the client received over the load.
    pub terminal_frames_out_per_s: f64,
    /// Their bytes as JSON.
    pub terminal_bytes_out_per_s: f64,
    /// The Concierge load's, with `--concierge` (phase 13).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub concierge: Option<ConciergeInfo>,
}

/// What the Concierge load measured (phase 13, ADR 0124).
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct ConciergeInfo {
    /// A `message_concierge` call to its answer, p50, ms.
    pub delivery_p50_ms: Option<f64>,
    /// The same, p99, ms.
    pub delivery_p99_ms: Option<f64>,
    /// The calls answered.
    pub deliveries: u64,
    /// `tools/list` for a Concierge Task token, round trip, p99, ms.
    pub tools_list_p99_ms: Option<f64>,
    /// Polls with nothing to hand over that answered before their wait
    /// ran out: none, if nothing wakes an idle poll.
    pub idle_poll_wakeups: u64,
}

/// What `report.md` ends with: the fake's cost is the daemon's.
const FAKE_NOTE: &str = "The fake Harness runs inside the daemon: its timers and text count as \
the daemon's CPU, and no Harness output is parsed.";

impl Report {
    /// `report.md`: the machine, the scenario, each budget against its
    /// measure, then what was measured without one.
    #[must_use]
    pub fn markdown(&self) -> String {
        let mut md = String::from("# Ensemblr bench\n\n");
        // Writing into a String can't fail.
        let _infallible = writeln!(md, "{}", self.headline());
        md.push_str("\n| Measure | Budget | Measured | Result |\n|---|---|---|---|\n");
        for measure in &self.measures {
            let unit = measure.unit;
            let _infallible = writeln!(
                md,
                "| {} | ≤ {} {unit} | {:.1} {unit} | {} |",
                measure.budget.id(),
                measure.limit,
                measure.value,
                if measure.passes() { "pass" } else { "MISS" },
            );
        }
        md.push_str("\n| Info | Value |\n|---|---|\n");
        for (label, value) in info_rows(&self.info) {
            let _infallible = writeln!(md, "| {label} | {value} |");
        }
        if let Some(app) = &self.app {
            app.markdown(&mut md);
        }
        self.tail(&mut md);
        md
    }

    /// The machine, scenario and run lines.
    fn headline(&self) -> String {
        let machine = &self.machine;
        let scenario = &self.scenario;
        let mut modes = String::new();
        if scenario.slow {
            modes.push_str(", slow mode");
        }
        if scenario.soak {
            modes.push_str(", soak");
        }
        format!(
            "- Machine: {} ({} threads), {:.0} GiB RAM, {}, {} {} ({}, kernel {}), {}.\n\
             - Scenario: {} Sessions in {} Workspaces of {} Projects, {} on screen, {} Child worktrees in each Workspace; \
             scripts {}; rate {}, seed {}; {} terminals at {} lines/s in all; \
             warm-up {} s, load {} s, hidden {} s, idle {} s{modes}.\n\
             - Run: {}{}, {} build, {}, started {}.",
            machine.cpu,
            machine.threads,
            bytes_in(machine.ram_bytes, GIB),
            machine.gpu,
            machine.platform,
            machine.os_version,
            machine.architecture,
            machine.kernel,
            screens(&machine.displays),
            scenario.sessions,
            scenario.workspaces,
            scenario.projects,
            scenario.visible_sessions,
            scenario.children_per_workspace,
            scenario.scripts.join(", "),
            scenario.rate,
            scenario.seed,
            scenario.terminals,
            scenario.terminal_lines_per_s,
            scenario.warm_up_seconds,
            scenario.load_seconds,
            scenario.hidden_seconds,
            scenario.idle_seconds,
            self.commit,
            if self.dirty { " (dirty)" } else { "" },
            self.profile,
            machine.rustc,
            self.started_at,
        )
    }

    /// The soak's curve, the flamegraph, a miss's hint and the notes.
    fn tail(&self, md: &mut String) {
        if self.scenario.soak {
            md.push_str("\n| Minute | Daemon RSS |\n|---|---|\n");
            for (second, bytes) in self
                .rss_series
                .iter()
                .filter(|(second, _)| second % 60 == 0)
            {
                let _infallible =
                    writeln!(md, "| {} | {:.1} MB |", second / 60, bytes_in(*bytes, MB));
            }
        }
        md.push('\n');
        if let Some(svg) = &self.flamegraph {
            let _infallible = writeln!(md, "Flamegraph: `{}`.\n", svg.display());
        }
        if !self.misses().is_empty() {
            md.push_str("Profile the miss: `just bench-profile`.\n\n");
        }
        if let Some(root) = &self.root {
            let _infallible = writeln!(md, "The temporary root was kept: `{}`.\n", root.display());
        }
        md.push_str(FAKE_NOTE);
        md.push('\n');
    }
}

/// The info table's rows.
fn info_rows(info: &Info) -> Vec<(&'static str, String)> {
    let count = |value: u64| value.to_string();
    let rate = |value: f64| format!("{value:.1}");
    let mut rows = vec![
        ("Latency p50", optional(info.latency_p50_ms, "ms")),
        ("Latency p95", optional(info.latency_p95_ms, "ms")),
        ("Latency max", optional(info.latency_max_ms, "ms")),
        ("Latency samples", count(info.latency_samples)),
        (
            "Latency samples before their stamp",
            count(info.latency_negative),
        ),
        ("Events in/s", rate(info.events_in_per_s)),
        ("Deltas in/s", rate(info.deltas_in_per_s)),
        ("Entries stored/s", rate(info.entries_stored_per_s)),
        ("Store commits/s", rate(info.store_commits_per_s)),
        ("Store failures", count(info.store_failures)),
        ("Frames out/s", rate(info.frames_out_per_s)),
        ("Bytes out/s", rate(info.bytes_out_per_s)),
        ("Resyncs", count(info.resyncs)),
        ("Sessions running", count(info.sessions_running)),
        ("Client updates/s", rate(info.client_updates_per_s)),
        ("Client disconnects", count(info.client_disconnects)),
        ("Requests refused", count(info.failed_requests)),
        ("Workspace switch p50", optional(info.switch_p50_ms, "ms")),
        ("Workspace switch p99", optional(info.switch_p99_ms, "ms")),
        (
            "Words/s per visible Session",
            rate(info.words_per_s_per_session),
        ),
        (
            "Tool calls/min per visible Session",
            rate(info.tool_calls_per_min_per_session),
        ),
        (
            "Daemon CPU p95 of 1 s",
            optional(info.daemon_cpu_load_p95_1s, "%"),
        ),
        ("Bench client CPU", optional(info.bench_cpu_load, "%")),
        (
            "Terminal latency p50",
            optional(info.terminal_latency_p50_ms, "ms"),
        ),
        (
            "Terminal latency max",
            optional(info.terminal_latency_max_ms, "ms"),
        ),
        (
            "Terminal latency samples",
            count(info.terminal_latency_samples),
        ),
        (
            "Daemon CPU per terminal",
            optional(info.daemon_cpu_per_terminal, "%"),
        ),
        (
            "Daemon RSS per terminal",
            optional(info.daemon_rss_per_terminal, "MB"),
        ),
        (
            "Visible terminal frames out/s",
            rate(info.terminal_frames_out_per_s),
        ),
        (
            "Visible terminal bytes out/s",
            rate(info.terminal_bytes_out_per_s),
        ),
    ];
    if let Some(concierge) = &info.concierge {
        rows.extend([
            (
                "Concierge delivery p50",
                optional(concierge.delivery_p50_ms, "ms"),
            ),
            (
                "Concierge delivery p99",
                optional(concierge.delivery_p99_ms, "ms"),
            ),
            ("Concierge deliveries", count(concierge.deliveries)),
            (
                "Concierge tools/list p99",
                optional(concierge.tools_list_p99_ms, "ms"),
            ),
            (
                "Concierge idle poll wakeups",
                count(concierge.idle_poll_wakeups),
            ),
        ]);
    }
    rows
}

/// `3.1 ms`, or `–` when it wasn't measured.
fn optional(value: Option<f64>, unit: &str) -> String {
    value.map_or_else(|| "–".to_owned(), |value| format!("{value:.1} {unit}"))
}

/// `DP-1 3840×2160 @ 144 Hz`, each display's.
fn screens(screens: &[Screen]) -> String {
    if screens.is_empty() {
        return "display unknown".to_owned();
    }
    let each: Vec<_> = screens
        .iter()
        .map(|screen| {
            let size = if screen.width == 0 || screen.height == 0 {
                "resolution unknown".to_owned()
            } else {
                format!("{}×{}", screen.width, screen.height)
            };
            let refresh = if screen.refresh_hz > 0.0 {
                format!("{:.0} Hz", screen.refresh_hz)
            } else {
                "refresh unknown".to_owned()
            };
            format!("{} {size} @ {refresh}", screen.name)
        })
        .collect();
    each.join(", ")
}

/// A GiB.
const GIB: f64 = 1_073_741_824.0;

/// A MB, 10^6 bytes, as ADR 0108's budgets count.
const MB: f64 = 1e6;

/// `bytes` in `unit`s.
#[expect(clippy::cast_precision_loss, reason = "a measurement, not money")]
fn bytes_in(bytes: u64, unit: f64) -> f64 {
    bytes as f64 / unit
}

#[cfg(test)]
pub(crate) mod tests {
    use super::{Info, Machine, REPORT_SCHEMA, ScenarioInfo, Screen};
    use crate::{Budget, Measure, Report};

    /// A report of `measures` on a made-up machine.
    pub(crate) fn report(measures: Vec<Measure>) -> Report {
        Report {
            schema: REPORT_SCHEMA,
            commit: "abc123".to_owned(),
            dirty: false,
            started_at: "2026-10-24T08:00:00+00:00".to_owned(),
            profile: "release".to_owned(),
            machine: Machine {
                platform: "macOS".to_owned(),
                architecture: "arm64".to_owned(),
                os_version: "27.0.1".to_owned(),
                cpu: "Some CPU".to_owned(),
                threads: 24,
                ram_bytes: 64 << 30,
                gpu: "Some GPU".to_owned(),
                kernel: "27.0.0".to_owned(),
                displays: vec![Screen {
                    name: "DP-1".to_owned(),
                    width: 3840,
                    height: 2160,
                    refresh_hz: 143.999,
                }],
                rustc: "rustc 1.95.0".to_owned(),
            },
            scenario: ScenarioInfo {
                sessions: 50,
                workspaces: 10,
                projects: 2,
                children_per_workspace: 2,
                visible_sessions: 5,
                scripts: vec!["mix-a".to_owned(), "mix-b".to_owned()],
                rate: 1.0,
                seed: 1,
                load_seconds: 60,
                terminals: 10,
                terminal_lines_per_s: 200,
                ..ScenarioInfo::default()
            },
            measures,
            info: Info {
                latency_p50_ms: Some(2.5),
                ..Info::default()
            },
            rss_series: vec![(0, 30_000_000), (1, 31_000_000)],
            root: None,
            flamegraph: None,
            app: None,
        }
    }

    #[test]
    fn the_markdown_tables_each_budget_against_its_measure() {
        let md = report(vec![
            Measure::new(Budget::DaemonReady, 31.25),
            Measure::new(Budget::UpdateLatencyP99, 412.7),
        ])
        .markdown();

        assert!(
            md.contains(
                "Some CPU (24 threads), 64 GiB RAM, Some GPU, macOS 27.0.1 (arm64, kernel 27.0.0), DP-1 3840×2160 @ 144 Hz."
            ),
            "{md}"
        );
        assert!(
            md.contains(
                "50 Sessions in 10 Workspaces of 2 Projects, 5 on screen, 2 Child worktrees in each Workspace; scripts mix-a, mix-b"
            ),
            "{md}"
        );
        assert!(
            md.contains("| daemon_ready | ≤ 200 ms | 31.2 ms | pass |"),
            "{md}"
        );
        assert!(
            md.contains("| update_latency_p99 | ≤ 20 ms | 412.7 ms | MISS |"),
            "{md}"
        );
        assert!(md.contains("| Latency p50 | 2.5 ms |"), "{md}");
        assert!(md.contains("; 10 terminals at 200 lines/s in all;"), "{md}");
        assert!(md.contains("| Terminal latency p50 | – |"), "{md}");
        assert!(md.contains("| Daemon CPU per terminal | – |"), "{md}");
        assert!(md.contains("| Latency p95 | – |"), "{md}");
        assert!(
            md.contains("Profile the miss: `just bench-profile`."),
            "{md}"
        );
        assert!(!md.contains("| Minute |"), "{md}");
    }

    #[test]
    fn a_passing_soak_lists_rss_by_the_minute_and_no_hint() {
        let mut soak = report(vec![Measure::new(Budget::SoakRssGrowth, 1.5)]);
        soak.scenario.soak = true;
        soak.rss_series = (0..=120).map(|second| (second, 40_000_000)).collect();

        let md = soak.markdown();

        assert!(
            md.contains("| 0 | 40.0 MB |\n| 1 | 40.0 MB |\n| 2 | 40.0 MB |\n"),
            "{md}"
        );
        assert!(!md.contains("Profile the miss"), "{md}");
        assert!(md.contains(", soak."), "{md}");
    }

    #[test]
    fn an_unknown_display_mode_is_never_reported_as_zero() {
        let mut report = report(Vec::new());
        report.machine.displays[0].width = 0;
        report.machine.displays[0].height = 0;
        report.machine.displays[0].refresh_hz = 0.0;

        let md = report.markdown();

        assert!(
            md.contains("DP-1 resolution unknown @ refresh unknown"),
            "{md}"
        );
        assert!(!md.contains("0×0 @ 0 Hz"), "{md}");
    }

    #[test]
    fn the_machine_headline_uses_the_platform_the_report_names() {
        let mut report = report(Vec::new());
        report.machine.platform = "Linux".to_owned();
        report.machine.architecture = "x86_64".to_owned();
        report.machine.os_version = "NixOS 26.11".to_owned();
        report.machine.kernel = "6.18.57".to_owned();

        let md = report.markdown();

        assert!(
            md.contains("Linux NixOS 26.11 (x86_64, kernel 6.18.57)"),
            "{md}"
        );
        assert!(!md.contains("macOS 27.0.1"), "{md}");
    }
}
