//! Subagents' fixtures: their cards, each launched by a call, as they run,
//! end and fail.

use ensemblr_core::timeline::{EntryKind, SubagentOutcome, TimelineEntry, TimelineSeq};
use serde_json::json;

use super::{NOW, completed, entry_at, prompt, seconds, tool_call};
use crate::model::chat::timeline::Row;

/// A Subagent launched by the call `seq - 1`, asked `description`: its
/// card is entry `seq`. `ended` says how and after how
/// long it ended; `steps` tool calls of its own come with it.
pub(super) fn subagent(
    (seq, turn): (u64, u32),
    description: &str,
    ended: Option<(SubagentOutcome, i64, &str)>,
    steps: u64,
) -> Row {
    let id = format!("call-{}", seq - 1);
    // Subagents start a few minutes before the frozen now.
    let started = NOW - 3 * 60_000 + seconds(seq);
    let step = |n: u64| {
        let mut step = entry_at(
            1_000 + seq * 100 + n,
            turn,
            started + 2_000 * i64::try_from(n).unwrap_or_default(),
            EntryKind::ToolCall {
                call: format!("{id}-{n}"),
                tool: ["Read", "Grep", "Bash"][usize::try_from(n % 3).unwrap_or_default()]
                    .to_owned(),
                input: match n % 3 {
                    0 => {
                        json!({"file_path": "apps/ensemblr/crates/ensemblr-app/src/ui/sidebar/rows.rs"})
                    }
                    1 => json!({"pattern": "clone()", "path": "ui/sidebar/"}),
                    _ => json!({"command": "cargo bench -p ensemblr-app sidebar"}),
                },
            },
        );
        step.parent_call = Some(id.clone());
        step
    };
    let result = |n: u64| {
        let mut result = entry_at(
            1_000 + seq * 100 + 50 + n,
            turn,
            started + 2_000 * i64::try_from(n).unwrap_or_default() + 400,
            EntryKind::ToolResult {
                call: format!("{id}-{n}"),
                output: String::new(),
                is_error: false,
                truncated: false,
            },
        );
        result.parent_call = Some(id.clone());
        result
    };
    let steps: Vec<TimelineEntry> = (0..steps).flat_map(|n| [step(n), result(n)]).collect();
    let followers = ended
        .map(|(outcome, ms, summary)| {
            vec![entry_at(
                seq + 50,
                turn,
                started + ms,
                EntryKind::SubagentEnded {
                    call: id.clone(),
                    outcome,
                    summary: summary.to_owned(),
                },
            )]
        })
        .unwrap_or_default();
    completed(
        entry_at(
            seq,
            turn,
            started,
            EntryKind::SubagentStarted {
                call: id,
                description: description.to_owned(),
            },
        ),
        followers,
        steps,
    )
}

/// The calls that launched Subagents, which show as their cards.
pub(super) fn launch(seq: u64, turn: u32, kind: &str) -> Row {
    tool_call(
        seq,
        turn,
        "Task",
        json!({"description": "", "subagent_type": kind, "prompt": ""}),
        &[],
    )
}

/// T7: three Subagents started together, the first open with its steps and
/// its result.
pub(crate) fn subagents() -> Vec<Row> {
    vec![
        prompt(
            1,
            1,
            "Find why the sidebar drops frames while fifty agents stream.",
        ),
        launch(2, 1, "general-purpose"),
        subagent(
            (3, 1),
            "Audit the sidebar for allocations per frame",
            Some((
                SubagentOutcome::Completed,
                131_000,
                "Each frame clones every row's last line. Keeping them as `SharedString` \
                 removes 1,240 allocations a frame.",
            )),
            3,
        ),
        launch(4, 1, "general-purpose"),
        subagent((5, 1), "Bench the switch with 50 workspaces", None, 6),
        launch(6, 1, "Explore"),
        subagent(
            (7, 1),
            "Check the board drag on KWin",
            Some((SubagentOutcome::Failed, 22_000, "")),
            1,
        ),
    ]
}

/// Three Subagents started together, the failed one between two finished ones.
pub(crate) fn failed_subagent() -> Vec<Row> {
    let done = |said| Some((SubagentOutcome::Completed, 131_000, said));
    vec![
        prompt(1, 1, "Check the release notes, the links and the licences."),
        launch(2, 1, "Explore"),
        subagent(
            (3, 1),
            "Read the release notes",
            done("They match the **merged** changes."),
            2,
        ),
        launch(4, 1, "general-purpose"),
        subagent(
            (5, 1),
            "Check every link",
            Some((
                SubagentOutcome::Failed,
                22_000,
                "API Error: 500 {\"type\":\"error\",\"error\":{\"type\":\"api_error\",\
                 \"message\":\"Internal server error\"},\"request_id\":\
                 \"req_011CVqk7mM5eWm3yQfZkR2Lx011CVqk7mM5eWm3yQfZkR2Lx\"}",
            )),
            2,
        ),
        launch(6, 1, "Explore"),
        subagent((7, 1), "List the licences", done("All are accepted."), 1),
    ]
}

/// The failed one of [`failed_subagent`]'s cards, and the entry that ended it,
/// which its Details fold by.
pub(crate) const FAILED_SUBAGENT: (TimelineSeq, TimelineSeq) = (TimelineSeq(5), TimelineSeq(55));

/// The first of [`subagents`]' cards, which the scene opens.
pub(crate) const OPEN_SUBAGENT: TimelineSeq = TimelineSeq(3);
