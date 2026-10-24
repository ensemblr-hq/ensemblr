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
            match phase {
                AppPhase::Stream {
                    label,
                    frames,
                    frame_ms,
                    dirty_to_present_ms,
                    dropped,
                    ..
                } => row(
                    label,
                    format!(
                        "{frames} frames, frame {} ms, dirty to present p99 {:.1} ms, {dropped} dropped",
                        stats(frame_ms),
                        dirty_to_present_ms.p99
                    ),
                ),
                AppPhase::Typing { keys, input_ms, .. } => {
                    row("Typing", format!("{keys} keys, {} ms", stats(input_ms)));
                }
                AppPhase::Switch {
                    switches,
                    switch_ms,
                    ..
                } => row(
                    "Switch",
                    format!("{switches} switches, {} ms", stats(switch_ms)),
                ),
            }
        }
        for (label, cpu) in &self.cpu_by_stream {
            row(&format!("App CPU, {label}"), format!("{cpu:.1} %"));
        }
        row("App RSS peak", format!("{:.1} MB", self.rss_peak_mb));
        row("App CPU idle", format!("{:.2} %", self.cpu_idle));
        md.push_str(
            "\nFrame time is the UI thread's draw and present, not the GPU's or the \
             compositor's. Keys are synthetic, sent at `dispatch_keystroke`, so the OS's \
             delivery isn't counted.\n",
        );
    }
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

    #[test]
    fn the_markdown_lists_each_phase_and_says_what_isnt_counted() {
        let info = AppInfo {
            cold_starts_ms: vec![312.0, 298.4],
            report: serde_json::from_str(REPORT).unwrap(),
            cpu_by_stream: vec![("stream".to_owned(), 21.5)],
            rss_peak_mb: 182.25,
            cpu_idle: 0.12,
        };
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
}
