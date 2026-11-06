//! What differs between the apps' timelines: words and density, never a
//! layout rule (ADR 0131). `docs/timeline.md`'s preset table has a row for
//! each field; a new difference gets a new field and a new row.

/// The knobs an app sets on the timeline.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each switch is a row of its own in the preset table"
)]
pub struct Preset {
    /// How a tool call's line reads.
    pub tool_line: ToolLine,
    /// How a call's target names a file.
    pub target: Target,
    /// When a call's raw input shows.
    pub input_shown: InputShown,
    /// Whether an edit's line ends in its +/− counts.
    pub edit_counts: bool,
    /// What a result opens to beyond text.
    pub rich_results: RichResults,
    /// How a turn's changes show under its answer.
    pub changes: ChangesShown,
    /// When a call's duration shows.
    pub durations: Durations,
    /// How a sub-agent's card starts.
    pub sub_agents: SubAgents,
    /// Where a prompt on its way says so.
    pub sending: Sending,
    /// Whether an answer's pictures show inline (ADR 0132).
    pub images: bool,
    /// Whether an answer's videos show as a poster or a tile.
    pub video: bool,
    /// Whether a link alone on its line to a known host shows as a card.
    pub link_cards: bool,
    /// Whether a fenced `chart` block shows as its chart.
    pub charts: bool,
}

impl Preset {
    /// Concierge's: everyday work for people who don't write code. Calls
    /// read as plain sentences, files by their Folder-relative names, raw
    /// input behind Details, a turn's Outputs as tiles.
    #[must_use]
    pub const fn concierge() -> Self {
        Self {
            tool_line: ToolLine::Plain,
            target: Target::FolderName,
            input_shown: InputShown::BehindDetails,
            edit_counts: false,
            rich_results: RichResults::None,
            changes: ChangesShown::Files,
            durations: Durations::Hover,
            sub_agents: SubAgents::Folded,
            sending: Sending::WorkingRow,
            images: true,
            video: true,
            link_cards: true,
            charts: true,
        }
    }

    /// Ensemblr's: coding work. Calls show the verb and the target in
    /// mono, paths with their line ranges, +/− counts, diffs and test
    /// results, and every line ends in its duration.
    #[must_use]
    pub const fn ensemblr() -> Self {
        Self {
            tool_line: ToolLine::Technical,
            target: Target::Path,
            input_shown: InputShown::UpFront,
            edit_counts: true,
            rich_results: RichResults::DiffsAndTests,
            changes: ChangesShown::Diff,
            durations: Durations::Always,
            sub_agents: SubAgents::OpenWhileRunning,
            sending: Sending::Under,
            images: true,
            video: true,
            link_cards: false,
            charts: true,
        }
    }

    /// The rich pieces an answer shows, for the Markdown plugin.
    #[must_use]
    pub const fn shown(&self) -> crate::markdown::Shown {
        crate::markdown::Shown {
            images: self.images,
            video: self.video,
            link_cards: self.link_cards,
            charts: self.charts,
        }
    }
}

/// How a tool call's line reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolLine {
    /// One sentence: "Read march.pdf", "Searched Gmail for invoices".
    Plain,
    /// The verb in ink, then the target in mono: "Bash cargo test -p core".
    Technical,
}

/// How a call's target names a file. The app shortens the path; the
/// preset says which way it asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    /// The Folder-relative name, the full path in the tooltip.
    FolderName,
    /// The workspace-relative path and its line range.
    Path,
}

/// When a call's raw input shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputShown {
    /// Only once the line is opened, under a Details label.
    BehindDetails,
    /// Up front: opened, the line shows its input and output at once.
    UpFront,
}

/// What a call's result opens to beyond text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RichResults {
    /// Every result opens as text.
    None,
    /// An edit opens as a −/+ diff, a test run as its counts and failures.
    DiffsAndTests,
}

/// How a turn's changes show.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChangesShown {
    /// Files as tiles.
    Files,
    /// A diff summary.
    Diff,
}

/// When a call's duration shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Durations {
    /// On hover, and on the working row.
    Hover,
    /// On every line: the ledger's right edge.
    Always,
}

/// How a sub-agent's card starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SubAgents {
    /// Its steps folded until opened.
    Folded,
    /// Its steps open while it runs.
    OpenWhileRunning,
}

/// Where a prompt on its way says so.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sending {
    /// "Sending…" under the prompt.
    Under,
    /// The working row, which already says it: the prompt keeps the height
    /// its recorded copy will have, so nothing moves when the copy takes its
    /// place.
    WorkingRow,
}
