//! What `ensemblr-bench` hands the app, and what the app hands back
//! (phase 7 §3.3). `ensemblr-bench` keeps its own copy of both
//! (`apps/ensemblr/crates/ensemblr-bench/src/app.rs`, phase 7 Q11); each side
//! refuses fields it doesn't know, so the two can't drift apart quietly,
//! and each side's test reads the same JSON.

use ensemblr_core::WorkspaceId;
use serde::{Deserialize, Serialize};

/// What to play.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Scenario {
    /// The window's size, in logical pixels.
    pub(crate) window: Size,
    /// The display's refresh rate, which says when an animation frame was
    /// dropped.
    pub(crate) refresh_hz: f64,
    /// The Workspace on screen.
    pub(crate) visible_workspace: WorkspaceId,
    /// How long to wait once the window is interactive, before the steps.
    pub(crate) warmup_ms: u64,
    /// The steps, in order.
    pub(crate) steps: Vec<Step>,
    /// After the steps, keep the window open, for the bench to measure the
    /// app idle; otherwise quit.
    pub(crate) stay_open: bool,
}

/// A window's size.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Size {
    /// Its width.
    pub(crate) width: f32,
    /// Its height.
    pub(crate) height: f32,
}

/// One step.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "step", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Step {
    /// Measures every frame while the agents stream.
    Stream {
        /// What the report calls it.
        label: String,
        /// For how long.
        ms: u64,
    },
    /// Types into the sidebar's filter, measuring each key to the frame
    /// that shows it.
    Typing {
        /// For how long.
        ms: u64,
        /// How fast.
        keys_per_s: u32,
    },
    /// Switches Workspace `count` times, round the list, measuring each
    /// switch to the frame that shows it.
    Switch {
        /// How many switches.
        count: u32,
        /// Between two.
        every_ms: u64,
        /// Where to, in turn.
        workspaces: Vec<WorkspaceId>,
    },
    /// Shows another view in the centre.
    View {
        /// `workspace`, `board` or `history`.
        view: ViewName,
    },
}

/// A view a step shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ViewName {
    /// The selected Workspace.
    Workspace,
    /// The Board.
    Board,
    /// History.
    History,
}

/// What the app measured.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Report {
    /// `CLOCK_MONOTONIC`, in nanoseconds, at the end of presenting the
    /// first frame drawn once the app was connected, its summaries applied
    /// and its window open.
    pub(crate) interactive_at_monotonic_ns: u64,
    /// The window the steps ran in.
    pub(crate) window: Window,
    /// One per measured step, in order.
    pub(crate) phases: Vec<Phase>,
}

/// The window the steps ran in.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Window {
    /// Its width, in logical pixels.
    pub(crate) width: f32,
    /// Its height.
    pub(crate) height: f32,
    /// Device pixels per logical pixel.
    pub(crate) scale: f32,
}

/// One measured step, from `from_ns` to `to_ns` on `CLOCK_MONOTONIC`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "measure", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Phase {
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
        /// Each frame's draw and present, the UI thread's work.
        frame_ms: Stats,
        /// From a frame's first invalidation to its present.
        dirty_to_present_ms: Stats,
        /// Animation frames presented over 1.5 refresh periods after the
        /// last.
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
        /// From a key's dispatch to the end of presenting the frame that
        /// shows it.
        input_ms: Stats,
    },
    /// Workspace switches.
    Switch {
        /// When it started.
        from_ns: u64,
        /// When it ended.
        to_ns: u64,
        /// Switches made.
        switches: u64,
        /// From the switch to the end of presenting the first frame drawn
        /// after it.
        switch_ms: Stats,
    },
}

/// A distribution, in milliseconds.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Stats {
    /// Its median.
    pub(crate) p50: f64,
    /// Its 99th percentile.
    pub(crate) p99: f64,
    /// Its largest.
    pub(crate) max: f64,
}

impl Stats {
    /// `samples`' stats, nearest rank; `None` when there are none.
    pub(crate) fn of(mut samples: Vec<f64>) -> Option<Self> {
        samples.sort_by(f64::total_cmp);
        let max = *samples.last()?;
        let rank =
            |per_mille: usize| samples[(samples.len() * per_mille).div_ceil(1000).max(1) - 1];
        Some(Self {
            p50: rank(500),
            p99: rank(990),
            max,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The JSON both sides' tests read: a full run's scenario and report.
    /// Keep it the same as `ensemblr-bench`'s.
    const SCENARIO: &str = r#"{"window":{"width":1920.0,"height":1080.0},"refresh_hz":60.0,"visible_workspace":"0192f2a0-7c1e-7d3a-9b4e-000000000001","warmup_ms":3000,"steps":[{"step":"stream","label":"stream","ms":60000},{"step":"typing","ms":20000,"keys_per_s":12},{"step":"switch","count":60,"every_ms":500,"workspaces":["0192f2a0-7c1e-7d3a-9b4e-000000000001","0192f2a0-7c1e-7d3a-9b4e-000000000002"]},{"step":"view","view":"board"},{"step":"stream","label":"board","ms":30000}],"stay_open":true}"#;
    const REPORT: &str = r#"{"interactive_at_monotonic_ns":1200000000,"window":{"width":1920.0,"height":1080.0,"scale":1.0},"phases":[{"measure":"stream","label":"stream","from_ns":1,"to_ns":2,"frames":3600,"frame_ms":{"p50":1.5,"p99":4.0,"max":9.0},"dirty_to_present_ms":{"p50":2.0,"p99":5.0,"max":11.0},"dropped":0},{"measure":"typing","from_ns":3,"to_ns":4,"keys":240,"input_ms":{"p50":3.0,"p99":7.5,"max":12.0}},{"measure":"switch","from_ns":5,"to_ns":6,"switches":60,"switch_ms":{"p50":12.0,"p99":30.0,"max":41.0}}]}"#;

    #[test]
    fn the_scenario_and_the_report_are_the_json_the_bench_writes_and_reads() {
        let scenario: Scenario = serde_json::from_str(SCENARIO).unwrap();
        let report: Report = serde_json::from_str(REPORT).unwrap();

        assert_eq!(serde_json::to_string(&scenario).unwrap(), SCENARIO);
        assert_eq!(serde_json::to_string(&report).unwrap(), REPORT);
        assert_eq!(scenario.steps.len(), 5);
    }

    #[test]
    fn a_field_either_side_doesnt_know_is_refused() {
        let extra_step = SCENARIO.replace(r#""keys_per_s":12"#, r#""keys_per_s":12,"target":"x""#);
        let extra_phase = REPORT.replace(r#""dropped":0"#, r#""dropped":0,"jank":1"#);

        assert!(serde_json::from_str::<Scenario>(&extra_step).is_err());
        assert!(serde_json::from_str::<Report>(&extra_phase).is_err());
    }

    #[test]
    fn stats_take_the_nearest_rank() {
        let stats = Stats::of((1..=100).map(f64::from).collect()).unwrap();

        assert_eq!((stats.p50, stats.p99, stats.max), (50.0, 99.0, 100.0));
        assert_eq!(Stats::of(Vec::new()), None);
    }
}
