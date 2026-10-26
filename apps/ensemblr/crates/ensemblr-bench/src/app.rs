//! The app's side of the bench (phase 7 §3.3; ADR 0108's frame, input and
//! switch budgets): `ensemblr-app`, built with `--features bench`, plays a
//! scenario in its real window against the bench's daemon while the
//! agents stream, and reports what GPUI's profiler saw. The bench times
//! its cold starts and samples its CPU and RSS from `/proc`.
//!
//! The scenario and the report are the app's types, copied
//! (`ensemblr-app/src/app/bench/report.rs`, phase 7 Q11): each side refuses
//! a field it doesn't know, and each side's test reads the same JSON.

#[cfg(target_os = "linux")]
pub(crate) mod run;

use std::fmt::Write as _;

use serde::{Deserialize, Serialize};

/// What the app measured, as the report keeps it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AppInfo {
    /// Each cold start but the first, in ms: from just before the bench
    /// spawned the app to the end of presenting its first interactive
    /// frame.
    pub cold_starts_ms: Vec<f64>,
    /// What the measured run reported.
    pub report: AppReport,
    /// The app's mean CPU over each stream step, % of one core, by label.
    pub cpu_by_stream: Vec<(String, f64)>,
    /// Its peak RSS over the measured run, MB.
    pub rss_peak_mb: f64,
    /// Its mean CPU over the bench's idle window, % of one core.
    pub cpu_idle: f64,
    /// Its mean CPU over the bench's hidden window, the printers printing
    /// and none of them shown, % of one core (phase 9).
    pub cpu_hidden_terminals: f64,
    /// In the soak, how much its median RSS in the last minute exceeds
    /// that in the minute before its warm-up ended, in % (phase 10).
    pub rss_growth: Option<f64>,
    /// Its RSS once a second over the measured run: seconds since its
    /// first step, and bytes.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub rss_series: Vec<(u64, u64)>,
}

impl AppInfo {
    /// The app's lines in `report.md`.
    pub(crate) fn markdown(&self, md: &mut String) {
        md.push_str("\n| App | Value |\n|---|---|\n");
        let window = self.report.window;
        let mut row = |label: &str, value: String| {
            // Writing into a String can't fail.
            let _infallible = writeln!(md, "| {label} | {value} |");
        };
        row(
            "Window",
            format!("{} × {} at {}×", window.width, window.height, window.scale),
        );
        let starts: Vec<String> = self
            .cold_starts_ms
            .iter()
            .map(|ms| format!("{ms:.0}"))
            .collect();
        row("Cold starts", format!("{} ms", starts.join(", ")));
        for phase in &self.report.phases {
            let (label, value) = phase_row(phase);
            row(label, value);
        }
        for (label, cpu) in &self.cpu_by_stream {
            row(&format!("App CPU, {label}"), format!("{cpu:.1} %"));
        }
        row("App RSS peak", format!("{:.1} MB", self.rss_peak_mb));
        if let Some(growth) = self.rss_growth {
            row("App RSS growth in the soak", format!("{growth:.1} %"));
        }
        row("App CPU idle", format!("{:.2} %", self.cpu_idle));
        row(
            "App CPU, terminals hidden",
            format!("{:.2} %", self.cpu_hidden_terminals),
        );
        md.push_str(
            "\nFrame time is the UI thread's draw and present, not the GPU's or the \
             compositor's. Keys are synthetic, sent at `dispatch_keystroke`, so the OS's \
             delivery isn't counted.\n",
        );
    }
}

/// A measured step's line in `report.md`: its label and what it saw.
fn phase_row(phase: &AppPhase) -> (&str, String) {
    match phase {
        AppPhase::Stream {
            label,
            frames,
            frame_ms,
            dirty_to_present_ms,
            dropped,
            ..
        } => (
            label.as_str(),
            format!(
                "{frames} frames, frame {} ms, dirty to present p99 {:.1} ms, {dropped} dropped",
                stats(frame_ms),
                dirty_to_present_ms.p99
            ),
        ),
        AppPhase::Typing { keys, input_ms, .. } => {
            ("Typing", format!("{keys} keys, {} ms", stats(input_ms)))
        }
        AppPhase::Switch {
            switches,
            switch_ms,
            ..
        } => (
            "Switch",
            format!("{switches} switches, {} ms", stats(switch_ms)),
        ),
        AppPhase::OpenTranscript {
            repeats,
            first_paint_ms,
            any_paint_ms,
            ..
        } => (
            "Open transcript",
            format!(
                "{repeats} opens, first paint {} ms, any paint p99 {:.1} ms",
                stats(first_paint_ms),
                any_paint_ms.p99
            ),
        ),
        AppPhase::Fling {
            frames,
            frame_ms,
            skeleton_frames,
            pages_fetched,
            cached_entries_max,
            ..
        } => (
            "Fling",
            format!(
                "{frames} frames, frame {} ms, {skeleton_frames} with a skeleton, \
                 {pages_fetched} pages, at most {cached_entries_max} entries held",
                stats(frame_ms)
            ),
        ),
        AppPhase::ComposerTyping {
            label,
            keys,
            input_ms,
            ..
        } => (
            label.as_str(),
            format!("{keys} keys, {} ms", stats(input_ms)),
        ),
        AppPhase::DiffOpen {
            label,
            opens,
            rows_max,
            first_paint_ms,
            ..
        } => (label.as_str(), diff_open(*opens, *rows_max, first_paint_ms)),
        AppPhase::DiffScroll {
            label,
            frames,
            frame_ms,
            split,
            ..
        } => (label.as_str(), diff_scroll(*frames, frame_ms, *split)),
        AppPhase::OpenSettings { opens, open_ms, .. } => (
            "Open Settings",
            format!("{opens} opens, open {} ms", stats(open_ms)),
        ),
        AppPhase::PaletteTyping { keys, input_ms, .. } => (
            "Palette typing",
            format!("{keys} keys, {} ms", stats(input_ms)),
        ),
        AppPhase::TerminalsHidden {
            from_ns,
            to_ns,
            terminal_frames,
        } => (
            "Terminals hidden",
            format!(
                "{terminal_frames} terminal frames received in {:.0} s",
                std::time::Duration::from_nanos(to_ns.saturating_sub(*from_ns)).as_secs_f64()
            ),
        ),
    }
}

/// A diff open step's line (phase 10).
fn diff_open(opens: u64, rows_max: u64, first_paint_ms: &AppStats) -> String {
    format!(
        "{opens} opens of up to {rows_max} rows, first paint {} ms",
        stats(first_paint_ms)
    )
}

/// A diff scroll step's line (phase 10).
fn diff_scroll(frames: u64, frame_ms: &AppStats, split: bool) -> String {
    let layout = if split { "split" } else { "unified" };
    format!("{frames} frames, frame {} ms, {layout}", stats(frame_ms))
}

/// `p50 / p99 / max`.
fn stats(stats: &AppStats) -> String {
    format!(
        "p50 {:.1} / p99 {:.1} / max {:.1}",
        stats.p50, stats.p99, stats.max
    )
}

/// What the app reported.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AppReport {
    /// `CLOCK_MONOTONIC`, ns, at the end of presenting its first
    /// interactive frame.
    pub interactive_at_monotonic_ns: u64,
    /// The window the steps ran in.
    pub window: AppWindow,
    /// One per measured step.
    pub phases: Vec<AppPhase>,
}

/// The window the steps ran in.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AppWindow {
    /// Its width, logical pixels.
    pub width: f32,
    /// Its height.
    pub height: f32,
    /// Device pixels per logical pixel.
    pub scale: f32,
}

/// One measured step, `from_ns` to `to_ns` on `CLOCK_MONOTONIC`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "measure", rename_all = "snake_case", deny_unknown_fields)]
pub enum AppPhase {
    /// Frames while the agents streamed.
    Stream {
        /// The step's label.
        label: String,
        /// When it started.
        from_ns: u64,
        /// When it ended.
        to_ns: u64,
        /// Frames drawn and presented.
        frames: u64,
        /// Draw plus present per frame.
        frame_ms: AppStats,
        /// First invalidation to present.
        dirty_to_present_ms: AppStats,
        /// Animation frames late by over half a refresh period.
        dropped: u64,
    },
    /// Keys into the sidebar's filter.
    Typing {
        /// When it started.
        from_ns: u64,
        /// When it ended.
        to_ns: u64,
        /// Keys sent.
        keys: u64,
        /// Dispatch to present.
        input_ms: AppStats,
    },
    /// Workspace switches.
    Switch {
        /// When it started.
        from_ns: u64,
        /// When it ended.
        to_ns: u64,
        /// Switches made.
        switches: u64,
        /// Switch to the present of the first frame drawn after it.
        switch_ms: AppStats,
    },
    /// A long transcript opened cold, again and again (phase 8).
    OpenTranscript {
        /// When it started.
        from_ns: u64,
        /// When it ended.
        to_ns: u64,
        /// Opens made.
        repeats: u64,
        /// Select to the present of the first frame whose rows in view all
        /// show their content.
        first_paint_ms: AppStats,
        /// Select to the first present after it.
        any_paint_ms: AppStats,
    },
    /// Flinging up through the long transcript (phase 8).
    Fling {
        /// When it started.
        from_ns: u64,
        /// When it ended.
        to_ns: u64,
        /// Frames drawn and presented.
        frames: u64,
        /// Draw plus present per frame.
        frame_ms: AppStats,
        /// Frames that showed a row still parsing or a page still loading.
        skeleton_frames: u64,
        /// Older pages read.
        pages_fetched: u64,
        /// Asking for a page to having it, where any was read.
        page_ms: Option<AppStats>,
        /// The most entries the tab held at once.
        cached_entries_max: u64,
    },
    /// Keys into the composer while the visible Workspace's Sessions
    /// stream (phase 8).
    ComposerTyping {
        /// The step's label.
        label: String,
        /// When it started.
        from_ns: u64,
        /// When it ended.
        to_ns: u64,
        /// Keys sent.
        keys: u64,
        /// Dispatch to present.
        input_ms: AppStats,
    },
    /// The dock closed in the visible Workspace, its run terminal still
    /// printing (phase 9).
    TerminalsHidden {
        /// When it started.
        from_ns: u64,
        /// When it ended.
        to_ns: u64,
        /// Terminal frames the app received meanwhile.
        terminal_frames: u64,
    },
    /// Big files' diffs opened in a preview tab, again and again (phase 10).
    DiffOpen {
        /// The step's label.
        label: String,
        /// When it started.
        from_ns: u64,
        /// When it ended.
        to_ns: u64,
        /// Opens made.
        opens: u64,
        /// Each open's file was new to every cache.
        cold: bool,
        /// The most rows a diff had.
        rows_max: u64,
        /// Open to the present of the first frame drawn once its rows were
        /// in.
        first_paint_ms: AppStats,
    },
    /// Scrolling down a big diff (phase 10).
    DiffScroll {
        /// The step's label.
        label: String,
        /// When it started.
        from_ns: u64,
        /// When it ended.
        to_ns: u64,
        /// Frames drawn and presented.
        frames: u64,
        /// Draw plus present per frame.
        frame_ms: AppStats,
        /// The surface showed old and new side by side.
        split: bool,
    },
    /// Settings opened cold, again and again (phase 15).
    OpenSettings {
        /// When it started.
        from_ns: u64,
        /// When it ended.
        to_ns: u64,
        /// Opens made.
        opens: u64,
        /// The command to the present of the first frame showing the pane.
        open_ms: AppStats,
    },
    /// Keys into the command palette over the 10,000-file Workspace
    /// (phase 15).
    PaletteTyping {
        /// When it started.
        from_ns: u64,
        /// When it ended.
        to_ns: u64,
        /// Keys sent.
        keys: u64,
        /// A key's dispatch to the present of the frame that shows it.
        input_ms: AppStats,
    },
}

/// A distribution, ms.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AppStats {
    /// Median.
    pub p50: f64,
    /// 99th percentile.
    pub p99: f64,
    /// Largest.
    pub max: f64,
}

// serde_json, like the rest of the run, is a Linux dependency.
#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;

    /// The JSON both sides' tests read; keep it the same as `ensemblr-app`'s
    /// (`src/app/bench/report.rs`).
    const REPORT: &str = r#"{"interactive_at_monotonic_ns":1200000000,"window":{"width":1920.0,"height":1080.0,"scale":1.0},"phases":[{"measure":"stream","label":"stream","from_ns":1,"to_ns":2,"frames":3600,"frame_ms":{"p50":1.5,"p99":4.0,"max":9.0},"dirty_to_present_ms":{"p50":2.0,"p99":5.0,"max":11.0},"dropped":0},{"measure":"typing","from_ns":3,"to_ns":4,"keys":240,"input_ms":{"p50":3.0,"p99":7.5,"max":12.0}},{"measure":"switch","from_ns":5,"to_ns":6,"switches":60,"switch_ms":{"p50":12.0,"p99":30.0,"max":41.0}}]}"#;

    #[test]
    fn the_report_is_the_json_the_app_writes() {
        let report: AppReport = serde_json::from_str(REPORT).unwrap();

        assert_eq!(serde_json::to_string(&report).unwrap(), REPORT);
    }

    #[test]
    fn a_field_the_bench_doesnt_know_is_refused() {
        let extra = REPORT.replace(r#""dropped":0"#, r#""dropped":0,"jank":1"#);

        assert!(serde_json::from_str::<AppReport>(&extra).is_err());
    }

    fn info(report: AppReport) -> AppInfo {
        AppInfo {
            cold_starts_ms: vec![312.0, 298.4],
            report,
            cpu_by_stream: vec![("stream".to_owned(), 21.5)],
            rss_peak_mb: 182.25,
            cpu_idle: 0.12,
            cpu_hidden_terminals: 0.15,
            rss_growth: None,
            rss_series: Vec::new(),
        }
    }

    #[test]
    fn the_markdown_lists_each_phase_and_says_what_isnt_counted() {
        let info = info(serde_json::from_str(REPORT).unwrap());
        let mut md = String::new();

        info.markdown(&mut md);

        assert!(md.contains("| Cold starts | 312, 298 ms |"), "{md}");
        assert!(
            md.contains("| stream | 3600 frames, frame p50 1.5 / p99 4.0 / max 9.0 ms"),
            "{md}"
        );
        assert!(md.contains("| App CPU, stream | 21.5 % |"), "{md}");
        assert!(md.contains("synthetic"), "{md}");
    }

    /// Phase 8's phases, as the app writes them; keep them the same as
    /// `ensemblr-app`'s `PHASE_8` (`src/app/bench/report.rs`).
    const PHASE_8: &str = r#"[{"measure":"open_transcript","from_ns":7,"to_ns":8,"repeats":20,"first_paint_ms":{"p50":60.0,"p99":120.0,"max":130.0},"any_paint_ms":{"p50":8.0,"p99":12.0,"max":14.0}},{"measure":"fling","from_ns":9,"to_ns":10,"frames":600,"frame_ms":{"p50":2.0,"p99":6.0,"max":12.0},"skeleton_frames":3,"pages_fetched":19,"page_ms":{"p50":3.0,"p99":5.0,"max":6.0},"cached_entries_max":600},{"measure":"composer_typing","label":"typing-long-draft","from_ns":11,"to_ns":12,"keys":120,"input_ms":{"p50":4.0,"p99":9.0,"max":13.0}}]"#;

    #[test]
    fn phase_8_s_phases_read_back_and_show_in_the_markdown() {
        let phases: Vec<AppPhase> = serde_json::from_str(PHASE_8).unwrap();
        let mut info = info(serde_json::from_str(REPORT).unwrap());
        info.report.phases = phases;
        let mut md = String::new();

        info.markdown(&mut md);

        assert_eq!(serde_json::to_string(&info.report.phases).unwrap(), PHASE_8);
        assert!(
            md.contains("| Open transcript | 20 opens, first paint p50 60.0"),
            "{md}"
        );
        assert!(md.contains("19 pages, at most 600 entries held |"), "{md}");
        assert!(md.contains("| typing-long-draft | 120 keys,"), "{md}");
    }

    /// Phase 9's phase, as the app writes it; keep it the same as
    /// `ensemblr-app`'s `PHASE_9` (`src/app/bench/report.rs`).
    const PHASE_9: &str =
        r#"[{"measure":"terminals_hidden","from_ns":13,"to_ns":15000000013,"terminal_frames":0}]"#;

    #[test]
    fn phase_9_s_phase_reads_back_and_shows_in_the_markdown() {
        let phases: Vec<AppPhase> = serde_json::from_str(PHASE_9).unwrap();
        let mut info = info(serde_json::from_str(REPORT).unwrap());
        info.report.phases = phases;
        let mut md = String::new();

        info.markdown(&mut md);

        assert_eq!(serde_json::to_string(&info.report.phases).unwrap(), PHASE_9);
        assert!(
            md.contains("| Terminals hidden | 0 terminal frames received in 15 s |"),
            "{md}"
        );
        assert!(
            md.contains("| App CPU, terminals hidden | 0.15 % |"),
            "{md}"
        );
    }

    /// Phase 10's phases, as the app writes them; keep them the same as
    /// `ensemblr-app`'s `PHASE_10` (`src/app/bench/report.rs`).
    const PHASE_10: &str = r#"[{"measure":"diff_open","label":"diff-open","from_ns":16,"to_ns":17,"opens":30,"cold":true,"rows_max":13200,"first_paint_ms":{"p50":40.0,"p99":90.0,"max":95.0}},{"measure":"diff_scroll","label":"diff-scroll-split","from_ns":18,"to_ns":19,"frames":2000,"frame_ms":{"p50":3.0,"p99":6.5,"max":9.0},"split":true}]"#;

    #[test]
    fn phase_10_s_phases_read_back_and_show_in_the_markdown() {
        let phases: Vec<AppPhase> = serde_json::from_str(PHASE_10).unwrap();
        let mut info = info(serde_json::from_str(REPORT).unwrap());
        info.report.phases = phases;
        let mut md = String::new();

        info.markdown(&mut md);

        assert_eq!(
            serde_json::to_string(&info.report.phases).unwrap(),
            PHASE_10
        );
        assert!(
            md.contains("| diff-open | 30 opens of up to 13200 rows, first paint p50 40.0"),
            "{md}"
        );
        assert!(
            md.contains(
                "| diff-scroll-split | 2000 frames, frame p50 3.0 / p99 6.5 / max 9.0 ms, split |"
            ),
            "{md}"
        );
    }

    /// Phase 15's phases, as the app writes them; keep them the same as
    /// `ensemblr-app`'s `PHASE_15` (`src/app/bench/report.rs`).
    const PHASE_15: &str = r#"[{"measure":"open_settings","from_ns":13,"to_ns":14,"opens":30,"open_ms":{"p50":30.0,"p99":60.0,"max":70.0}},{"measure":"palette_typing","from_ns":15,"to_ns":16,"keys":200,"input_ms":{"p50":4.0,"p99":9.0,"max":13.0}}]"#;

    #[test]
    fn phase_15_s_phases_read_back_and_show_in_the_markdown() {
        let phases: Vec<AppPhase> = serde_json::from_str(PHASE_15).unwrap();
        let mut info = info(serde_json::from_str(REPORT).unwrap());
        info.report.phases = phases;
        let mut md = String::new();

        info.markdown(&mut md);

        assert_eq!(
            serde_json::to_string(&info.report.phases).unwrap(),
            PHASE_15
        );
        assert!(
            md.contains("| Open Settings | 30 opens, open p50 30.0 / p99 60.0 / max 70.0 ms |"),
            "{md}"
        );
        assert!(
            md.contains("| Palette typing | 200 keys, p50 4.0 / p99 9.0 / max 13.0 ms |"),
            "{md}"
        );
    }
}
