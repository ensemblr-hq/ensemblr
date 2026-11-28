//! What `ensemblr-bench` hands the app, and what the app hands back
//! (phase 7 §3.3). `ensemblr-bench` keeps its own copy of both
//! (`apps/ensemblr/crates/ensemblr-bench/src/app.rs`, phase 7 Q11); each side
//! refuses fields it doesn't know, so the two can't drift apart quietly,
//! and each side's test reads the same JSON.

use ensemblr_core::setup::SettingsPane;
use ensemblr_core::{SessionId, WorkspaceId};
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
    /// How many other Environments are connected for the run: the app
    /// isn't ready until each is Ready (phase 19).
    #[serde(default)]
    pub(crate) environments: usize,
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
    /// Opens a long Session's tab cold `repeat` times, measuring each to
    /// the first frame whose rows in view all show their content (phase 8).
    OpenTranscript {
        /// The Session, in the visible Workspace.
        session: SessionId,
        /// How many opens.
        repeat: u32,
    },
    /// Flings up through a long Session's timeline from its newest entry,
    /// a synthetic wheel event a frame (phase 8).
    Fling {
        /// The Session, in the visible Workspace.
        session: SessionId,
        /// How fast.
        px_per_s: u32,
        /// For how long.
        ms: u64,
    },
    /// Types into the composer of the visible Workspace's open tab while
    /// its Sessions stream, measuring each key to the frame that shows it
    /// (phase 8).
    ComposerTyping {
        /// What the report calls it.
        label: String,
        /// For how long.
        ms: u64,
        /// How fast.
        keys_per_s: u32,
        /// Characters put in the draft first.
        prefill_chars: u32,
    },
    /// Opens or closes the dock on `tab` (phase 9).
    Dock {
        /// Open it, or close it.
        open: bool,
        /// The tab it shows.
        tab: DockTabName,
    },
    /// Counts the terminal frames the app receives for `ms`, the dock
    /// closed and the run terminal printing (phase 9).
    TerminalsHidden {
        /// For how long.
        ms: u64,
    },
    /// Opens the diffs of `files`, in turn, `count` times in a preview tab,
    /// measuring each to the first frame drawn once its rows are in; cold,
    /// each file's last line is rewritten first (phase 10).
    DiffOpen {
        /// What the report calls it.
        label: String,
        /// The files, in the visible Workspace.
        files: Vec<String>,
        /// How many opens.
        count: u32,
        /// New to every cache.
        cold: bool,
    },
    /// Scrolls down `file`'s diff, a wheel event a frame and a page every
    /// second, unified or split (phase 10).
    DiffScroll {
        /// What the report calls it.
        label: String,
        /// The file, in the visible Workspace.
        file: String,
        /// For how long.
        ms: u64,
        /// How fast.
        px_per_s: u32,
        /// Old and new side by side.
        split: bool,
    },
    /// Opens Settings `count` times, round `panes`, each from the command
    /// to the first frame that shows the pane, and leaves it between two,
    /// so every open builds its pane cold (phase 15).
    OpenSettings {
        /// How many opens.
        count: u32,
        /// Which panes, in turn.
        panes: Vec<SettingsPane>,
    },
    /// Opens the command palette and types `keys` keys at `keys_per_s`,
    /// measuring each key to the frame that shows it (phase 15; B's
    /// palette).
    PaletteTyping {
        /// Keys sent.
        keys: u32,
        /// How fast.
        keys_per_s: u32,
        /// The Workspace selected first: the one with the large file index.
        workspace: Option<WorkspaceId>,
    },
}

/// The dock's tab a step shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum DockTabName {
    /// The run script's: the bench's printer.
    Run,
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
    /// A long transcript opened cold, again and again (phase 8).
    OpenTranscript {
        /// When it started.
        from_ns: u64,
        /// When it ended.
        to_ns: u64,
        /// Opens made.
        repeats: u64,
        /// From the select to the end of presenting the first frame whose
        /// rows in view all show their content: no skeleton, no older page
        /// loading in view, every parse committed.
        first_paint_ms: Stats,
        /// From the select to the end of the first present after it.
        any_paint_ms: Stats,
    },
    /// Flinging up through the long transcript (phase 8).
    Fling {
        /// When it started.
        from_ns: u64,
        /// When it ended.
        to_ns: u64,
        /// Frames drawn and presented.
        frames: u64,
        /// Each frame's draw and present.
        frame_ms: Stats,
        /// Frames that showed a row still parsing or a page still loading.
        skeleton_frames: u64,
        /// Older pages read.
        pages_fetched: u64,
        /// From asking for a page to having it, where any was read.
        page_ms: Option<Stats>,
        /// The most entries the tab held at once.
        cached_entries_max: u64,
    },
    /// Keys into the composer (phase 8).
    ComposerTyping {
        /// The step's label.
        label: String,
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
        /// From the open to the end of presenting the first frame drawn once
        /// its rows were in.
        first_paint_ms: Stats,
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
        /// Each frame's draw and present.
        frame_ms: Stats,
        /// The surface showed old and new side by side.
        split: bool,
    },
    /// Settings opened cold (phase 15).
    OpenSettings {
        /// When it started.
        from_ns: u64,
        /// When it ended.
        to_ns: u64,
        /// Opens made.
        opens: u64,
        /// From the command to the end of presenting the first frame drawn
        /// after it.
        open_ms: Stats,
    },
    /// Keys into the command palette (phase 15).
    PaletteTyping {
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
    const SCENARIO: &str = r#"{"window":{"width":1920.0,"height":1080.0},"refresh_hz":60.0,"visible_workspace":"0192f2a0-7c1e-7d3a-9b4e-000000000001","warmup_ms":3000,"steps":[{"step":"stream","label":"stream","ms":60000},{"step":"dock","open":true,"tab":"run"},{"step":"stream","label":"dock-open","ms":30000},{"step":"dock","open":false,"tab":"run"},{"step":"terminals_hidden","ms":15000},{"step":"typing","ms":20000,"keys_per_s":12},{"step":"composer_typing","label":"typing-composer","ms":20000,"keys_per_s":12,"prefill_chars":0},{"step":"composer_typing","label":"typing-long-draft","ms":10000,"keys_per_s":12,"prefill_chars":4000},{"step":"switch","count":60,"every_ms":500,"workspaces":["0192f2a0-7c1e-7d3a-9b4e-000000000001","0192f2a0-7c1e-7d3a-9b4e-000000000002"]},{"step":"view","view":"board"},{"step":"stream","label":"board","ms":30000},{"step":"view","view":"workspace"}],"stay_open":true,"environments":0}"#;
    const REPORT: &str = r#"{"interactive_at_monotonic_ns":1200000000,"window":{"width":1920.0,"height":1080.0,"scale":1.0},"phases":[{"measure":"stream","label":"stream","from_ns":1,"to_ns":2,"frames":3600,"frame_ms":{"p50":1.5,"p99":4.0,"max":9.0},"dirty_to_present_ms":{"p50":2.0,"p99":5.0,"max":11.0},"dropped":0},{"measure":"typing","from_ns":3,"to_ns":4,"keys":240,"input_ms":{"p50":3.0,"p99":7.5,"max":12.0}},{"measure":"switch","from_ns":5,"to_ns":6,"switches":60,"switch_ms":{"p50":12.0,"p99":30.0,"max":41.0}}]}"#;

    #[test]
    fn the_scenario_and_the_report_are_the_json_the_bench_writes_and_reads() {
        let scenario: Scenario = serde_json::from_str(SCENARIO).unwrap();
        let report: Report = serde_json::from_str(REPORT).unwrap();

        assert_eq!(serde_json::to_string(&scenario).unwrap(), SCENARIO);
        assert_eq!(serde_json::to_string(&report).unwrap(), REPORT);
        assert_eq!(scenario.steps.len(), 12);
    }

    #[test]
    fn a_field_either_side_doesnt_know_is_refused() {
        let extra_step = SCENARIO.replace(r#""keys_per_s":12"#, r#""keys_per_s":12,"target":"x""#);
        let extra_phase = REPORT.replace(r#""dropped":0"#, r#""dropped":0,"jank":1"#);

        assert!(serde_json::from_str::<Scenario>(&extra_step).is_err());
        assert!(serde_json::from_str::<Report>(&extra_phase).is_err());
    }

    /// Phase 8's steps and phases; keep `PHASE_8` the same as
    /// `ensemblr-bench`'s (`src/app.rs`).
    const STEPS_8: &str = r#"[{"step":"open_transcript","session":"0192f2a0-7c1e-7d3a-9b4e-0000000000c1","repeat":20},{"step":"fling","session":"0192f2a0-7c1e-7d3a-9b4e-0000000000c1","px_per_s":6000,"ms":10000}]"#;
    const PHASE_8: &str = r#"[{"measure":"open_transcript","from_ns":7,"to_ns":8,"repeats":20,"first_paint_ms":{"p50":60.0,"p99":120.0,"max":130.0},"any_paint_ms":{"p50":8.0,"p99":12.0,"max":14.0}},{"measure":"fling","from_ns":9,"to_ns":10,"frames":600,"frame_ms":{"p50":2.0,"p99":6.0,"max":12.0},"skeleton_frames":3,"pages_fetched":19,"page_ms":{"p50":3.0,"p99":5.0,"max":6.0},"cached_entries_max":600},{"measure":"composer_typing","label":"typing-long-draft","from_ns":11,"to_ns":12,"keys":120,"input_ms":{"p50":4.0,"p99":9.0,"max":13.0}}]"#;

    #[test]
    fn phase_8_s_steps_and_phases_are_the_json_the_bench_writes_and_reads() {
        let steps: Vec<Step> = serde_json::from_str(STEPS_8).unwrap();
        let phases: Vec<Phase> = serde_json::from_str(PHASE_8).unwrap();

        assert_eq!(serde_json::to_string(&steps).unwrap(), STEPS_8);
        assert_eq!(serde_json::to_string(&phases).unwrap(), PHASE_8);
    }

    /// Phase 9's phase; keep it the same as `ensemblr-bench`'s `PHASE_9`
    /// (`src/app.rs`).
    const PHASE_9: &str =
        r#"[{"measure":"terminals_hidden","from_ns":13,"to_ns":15000000013,"terminal_frames":0}]"#;

    #[test]
    fn phase_9_s_phase_is_the_json_the_bench_reads() {
        let phases: Vec<Phase> = serde_json::from_str(PHASE_9).unwrap();

        assert_eq!(serde_json::to_string(&phases).unwrap(), PHASE_9);
    }

    /// Phase 10's steps and phases; keep `PHASE_10` the same as
    /// `ensemblr-bench`'s (`src/app.rs`), and the steps as its
    /// `diff_steps` writes them (`src/app/run.rs`).
    const STEPS_10: &str = r#"[{"step":"diff_open","label":"diff-open","files":["big.rs","big.ts"],"count":30,"cold":true},{"step":"diff_open","label":"diff-open-warm","files":["big.rs","big.ts"],"count":30,"cold":false},{"step":"diff_scroll","label":"diff-scroll","file":"big.rs","ms":30000,"px_per_s":3000,"split":false},{"step":"diff_scroll","label":"diff-scroll-split","file":"big.rs","ms":15000,"px_per_s":3000,"split":true}]"#;
    const PHASE_10: &str = r#"[{"measure":"diff_open","label":"diff-open","from_ns":16,"to_ns":17,"opens":30,"cold":true,"rows_max":13200,"first_paint_ms":{"p50":40.0,"p99":90.0,"max":95.0}},{"measure":"diff_scroll","label":"diff-scroll-split","from_ns":18,"to_ns":19,"frames":2000,"frame_ms":{"p50":3.0,"p99":6.5,"max":9.0},"split":true}]"#;

    #[test]
    fn phase_10_s_steps_and_phases_are_the_json_the_bench_writes_and_reads() {
        let steps: Vec<Step> = serde_json::from_str(STEPS_10).unwrap();
        let phases: Vec<Phase> = serde_json::from_str(PHASE_10).unwrap();

        assert_eq!(serde_json::to_string(&steps).unwrap(), STEPS_10);
        assert_eq!(serde_json::to_string(&phases).unwrap(), PHASE_10);
    }

    /// Phase 15's steps and phases; `ensemblr-bench`'s copy needs the same.
    const STEPS_15: &str = r#"[{"step":"open_settings","count":30,"panes":["general","models","harnesses"]},{"step":"palette_typing","keys":200,"keys_per_s":12,"workspace":"0192f2a0-7c1e-7d3a-9b4e-000000000001"}]"#;
    const PHASE_15: &str = r#"[{"measure":"open_settings","from_ns":13,"to_ns":14,"opens":30,"open_ms":{"p50":30.0,"p99":60.0,"max":70.0}},{"measure":"palette_typing","from_ns":15,"to_ns":16,"keys":200,"input_ms":{"p50":4.0,"p99":9.0,"max":13.0}}]"#;

    #[test]
    fn phase_15_s_steps_and_phases_are_the_json_the_bench_writes_and_reads() {
        let steps: Vec<Step> = serde_json::from_str(STEPS_15).unwrap();
        let phases: Vec<Phase> = serde_json::from_str(PHASE_15).unwrap();

        assert_eq!(serde_json::to_string(&steps).unwrap(), STEPS_15);
        assert_eq!(serde_json::to_string(&phases).unwrap(), PHASE_15);
    }

    #[test]
    fn stats_take_the_nearest_rank() {
        let stats = Stats::of((1..=100).map(f64::from).collect()).unwrap();

        assert_eq!((stats.p50, stats.p99, stats.max), (50.0, 99.0, 100.0));
        assert_eq!(Stats::of(Vec::new()), None);
    }
}
