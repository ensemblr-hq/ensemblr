//! The chat tabs' fixtures (phase 8, Builder B): a Session's rows of every
//! kind, its detail and its live tail, as `SessionTimeline::with_rows`
//! takes them; Builder C's scenes use them too. Fixed ids and times, the
//! frozen clock's (`ensemblr_ui::snapshots::FROZEN_AT`). The Session is
//! the one the crowded fixture runs in its selected Workspace, so the app
//! knows its Harness (Claude Code).

use std::fmt::Write as _;
use std::sync::Arc;

use ensemblr_client::{LiveKind, PendingApproval, PendingQuestion, SessionDetail};
use ensemblr_core::SessionId;
use ensemblr_core::attachment::{Attachment, AttachmentKind};
use ensemblr_core::message::Token;
use ensemblr_core::permission::{ApprovalAnswer, AskReason, PermissionMode, RefuseReason};
use ensemblr_core::timeline::{
    EntryKind, QuestionChoice, QuestionItem, SessionNotice, SubagentOutcome, TaskItem, TaskStatus,
    TimelineEntry, TimelineSeq, TurnFailure,
};
use ensemblr_ui::snapshots::FROZEN_AT;
use gpui::{App, AppContext as _};
use gpui_component::text::TextViewState;
use serde_json::{Value, json};

use crate::model::chat::timeline::Row;
use crate::model::chat::timeline::rows::EntryRow;
use crate::model::workspaces::testing::workspace_id;
use crate::state::chat::timeline::LiveView;
use crate::ui::snapshots::fixtures::SELECTED;

mod settled;

pub(crate) use self::settled::{TEST_RUN, TURN, charted, failed_last, settled};

/// The frozen clock's now.
#[expect(
    clippy::cast_possible_wrap,
    reason = "a fixed instant of 2026 fits an i64"
)]
pub(crate) const NOW: i64 = FROZEN_AT as i64;

/// When the fixtures' first turn starts: twenty minutes ago.
const START: i64 = NOW - 20 * 60_000;

/// The fixtures' Session: the selected Workspace's, which the crowded
/// fixture runs on Claude Code.
pub(crate) fn session() -> SessionId {
    SessionId::from_uuid(workspace_id(SELECTED).uuid())
}

/// Entry `seq` of turn `turn`, recorded at `at`.
pub(crate) fn entry_at(seq: u64, turn: u32, at: i64, kind: EntryKind) -> TimelineEntry {
    TimelineEntry {
        seq: TimelineSeq(seq),
        turn,
        at,
        parent_call: None,
        kind,
    }
}

/// Entry `seq` of turn `turn`, a second after the one before it.
pub(crate) fn entry(seq: u64, turn: u32, kind: EntryKind) -> TimelineEntry {
    entry_at(seq, turn, START + seconds(seq), kind)
}

/// When entry `seq` is recorded, after the first turn starts: fifteen
/// seconds an entry, in milliseconds.
fn seconds(seq: u64) -> i64 {
    i64::try_from(seq).unwrap_or(i64::MAX / 30_000) * 15_000
}

/// `entry` as a row standing on its own.
fn alone(entry: TimelineEntry) -> Row {
    Row::Entry(Arc::new(EntryRow {
        entry,
        followers: Vec::new(),
        steps: Vec::new(),
    }))
}

/// `entry` as a row with `followers` completing it and `steps` of its own.
fn completed(
    entry: TimelineEntry,
    followers: Vec<TimelineEntry>,
    steps: Vec<TimelineEntry>,
) -> Row {
    Row::Entry(Arc::new(EntryRow {
        entry,
        followers,
        steps,
    }))
}

/// What the owner sent: a request with the issue it is about attached,
/// echoed in the timeline while it is on its way.
pub(crate) fn echoed_message() -> ensemblr_core::message::Message {
    let text = "Work on TSC-333: Post-QA: AppImage packaging and self-update. The issue is \
                attached. issue-TSC-333.md";
    ensemblr_core::message::Message {
        text: text.to_owned(),
        tokens: vec![token(text, AttachmentKind::Issue, "issue-TSC-333.md")],
        tray: Vec::new(),
    }
}

/// A short settled exchange, above a prompt on its way.
pub(crate) fn before_echo() -> Vec<Row> {
    vec![
        prompt(1, 1, "Line the title band up with the traffic lights."),
        text(
            2,
            1,
            "Done. The band is 36 tall and the lights' centre sits at 18 on both chromes.",
        ),
    ]
}

/// A prompt with nothing attached.
pub(crate) fn prompt(seq: u64, turn: u32, text: &str) -> Row {
    alone(entry(
        seq,
        turn,
        EntryKind::UserPrompt {
            text: text.to_owned(),
            steered: false,
            tokens: Vec::new(),
            tray: Vec::new(),
            linked: Vec::new(),
            checkpoint: None,
            prompt_id: None,
        },
    ))
}

/// A block of the answer.
pub(crate) fn text(seq: u64, turn: u32, text: &str) -> Row {
    alone(entry(
        seq,
        turn,
        EntryKind::Text {
            text: text.to_owned(),
            incomplete: false,
        },
    ))
}

/// A result, recorded as entry `seq`; [`tool_call`] gives it its call.
#[cfg(test)]
pub(crate) fn result(seq: u64, output: &str) -> TimelineEntry {
    entry(
        seq,
        0,
        EntryKind::ToolResult {
            call: String::new(),
            output: output.to_owned(),
            is_error: false,
            truncated: false,
        },
    )
}

/// A call of `tool` as entry `seq`, completed by `followers` (results
/// made with [`result`]), which take its call id and its turn.
pub(crate) fn tool_call(
    seq: u64,
    turn: u32,
    tool: &str,
    input: Value,
    followers: &[TimelineEntry],
) -> Row {
    let id = format!("call-{seq}");
    let followers = followers
        .iter()
        .cloned()
        .map(|mut follower| {
            follower.turn = turn;
            if let EntryKind::ToolResult { call, .. } = &mut follower.kind {
                call.clone_from(&id);
            }
            follower
        })
        .collect();
    completed(
        entry(
            seq,
            turn,
            EntryKind::ToolCall {
                call: id,
                tool: tool.to_owned(),
                input,
            },
        ),
        followers,
        Vec::new(),
    )
}

/// A call that took `ms` and returned `output`, failed when `failed`.
fn timed_call(
    (seq, turn): (u64, u32),
    tool: &str,
    input: Value,
    (ms, output, failed): (i64, &str, bool),
) -> Row {
    let at = START + seconds(seq);
    let id = format!("call-{seq}");
    completed(
        entry_at(
            seq,
            turn,
            at,
            EntryKind::ToolCall {
                call: id.clone(),
                tool: tool.to_owned(),
                input,
            },
        ),
        vec![entry_at(
            seq + 1,
            turn,
            at + ms,
            EntryKind::ToolResult {
                call: id,
                output: output.to_owned(),
                is_error: failed,
                truncated: false,
            },
        )],
        Vec::new(),
    )
}

/// An attachment of `kind` called `name`.
fn attachment(kind: AttachmentKind, name: &str, preview: Option<&str>) -> Attachment {
    Attachment {
        kind,
        name: name.to_owned(),
        path: format!(".context/attachments/0f3a/{name}").into(),
        bytes: 2_048,
        preview: preview.map(str::to_owned),
    }
}

/// A token over the first `name` in `text`.
fn token(text: &str, kind: AttachmentKind, name: &str) -> Token {
    let start = text.find(name).unwrap_or_default();
    let range = |at: usize| u32::try_from(at).unwrap_or_default();
    Token {
        range: range(start)..range(start + name.len()),
        attachment: attachment(kind, name, None),
    }
}

/// The prompt that opens the finished session.
fn lights_prompt(seq: u64) -> Row {
    let text = "The traffic lights sit 2 px low on macOS. Line the title band up with them: the \
                band is 36 tall and the lights are 14, so their centre is 18. Check it against \
                title_bar.rs and lights-macos.png.";
    alone(entry(
        seq,
        1,
        EntryKind::UserPrompt {
            text: text.to_owned(),
            steered: false,
            tokens: vec![
                token(text, AttachmentKind::File, "title_bar.rs"),
                token(text, AttachmentKind::Image, "lights-macos.png"),
            ],
            tray: vec![attachment(
                AttachmentKind::TerminalSelection,
                "cargo test · pane 2",
                Some(
                    "test title_bar_leaves_the_lights_alone ... FAILED\n  left: 74.0, right: 76.0",
                ),
            )],
            linked: Vec::new(),
            checkpoint: None,
            prompt_id: None,
        },
    ))
}

/// The answer with code in Rust and TypeScript and a table.
const ANSWER: &str = "The reserve counted the gap after the lights but not the one before \
them, so the first control started at 74 instead of 76. With both gaps it is `12 + 52 + 12`:\n\n\
```rust\npub const LEADING_RESERVE: f32 = 12. * 2. + TRAFFIC_LIGHTS_WIDTH;\n```\n\n\
The mock measured it the same way:\n\n\
```ts\nconst reserve = 12 * 2 + lightsWidth; // 76\n```\n\n\
| Chrome | Reserve | Centre |\n| --- | ---: | ---: |\n| macOS | 76 | 18 |\n| Linux | 12 | 18 |\n";

/// The task list of the finished turn: three of seven done.
fn shell_tasks() -> Vec<TaskItem> {
    let task = |content: &str, status| TaskItem {
        content: content.to_owned(),
        status,
        active_form: format!("{content}…"),
    };
    vec![
        task(
            "Read the title band and the window frame",
            TaskStatus::Completed,
        ),
        task("Draw the traffic light placeholders", TaskStatus::Completed),
        task("Centre the band on the lights", TaskStatus::Completed),
        task("Fix the failing title_bar test", TaskStatus::InProgress),
        task("Snapshot both chromes", TaskStatus::Pending),
        task("Check the band at 960 wide", TaskStatus::Pending),
        task("Write the shell note", TaskStatus::Pending),
    ]
}

/// T1: a finished session with every kind of row.
pub(crate) fn kinds() -> Vec<Row> {
    inspection_rows()
        .into_iter()
        .chain(change_rows())
        .chain(answer_rows())
        .chain(approval_rows())
        .chain(follow_up_rows())
        .collect()
}

/// The opening prompt and the inspection tools it runs.
fn inspection_rows() -> Vec<Row> {
    vec![
        lights_prompt(1),
        alone(entry_at(
            2,
            1,
            START + seconds(1) + 12_400,
            EntryKind::Thinking {
                text: "The reserve is computed once in title_bar.rs.".to_owned(),
                incomplete: false,
            },
        )),
        timed_call(
            (3, 1),
            "Read",
            json!({"file_path": "crates/ensemblr-ui/src/title_bar.rs"}),
            (
                210,
                "pub const LEADING_RESERVE: f32 = 12. + TRAFFIC_LIGHTS_WIDTH;",
                false,
            ),
        ),
        timed_call(
            (5, 1),
            "Grep",
            json!({"pattern": "TRAFFIC_LIGHTS", "path": "crates/"}),
            (380, "crates/ensemblr-ui/src/title_bar.rs:31", false),
        ),
        timed_call(
            (7, 1),
            "Read",
            json!({"file_path": "/home/you/code/ensemblr/apps/ensemblr/crates/ensemblr-app/src/ui/main_window/title_band.rs"}),
            (160, "", false),
        ),
    ]
}

/// The failing test and the edit that fixes it.
fn change_rows() -> Vec<Row> {
    vec![
        timed_call(
            (9, 1),
            "Bash",
            json!({"command": "cargo test -p ensemblr-ui title_bar"}),
            (
                14_200,
                "test title_bar::tests::title_bar_leaves_the_traffic_lights_alone ... FAILED\n\n\
                 assertion `left == right` failed\n  left: 74.0\n right: 76.0",
                true,
            ),
        ),
        timed_call(
            (11, 1),
            "Edit",
            json!({
                "file_path": "crates/ensemblr-ui/src/title_bar.rs",
                "old_string": "pub const LEADING_RESERVE: f32 = 12. + TRAFFIC_LIGHTS_WIDTH;",
                "new_string": "pub const LEADING_RESERVE: f32 = 12. * 2. + TRAFFIC_LIGHTS_WIDTH;",
            }),
            (
                90,
                "The file crates/ensemblr-ui/src/title_bar.rs has been updated.",
                false,
            ),
        ),
    ]
}

/// The first answer, its reasoning and its task list.
fn answer_rows() -> Vec<Row> {
    vec![
        text(13, 1, ANSWER),
        alone(entry(
            14,
            1,
            EntryKind::Thinking {
                text: "The Mac check runs on BigMac over SSH. It needs the branch pushed \
                       first, so ask before pushing."
                    .to_owned(),
                incomplete: false,
            },
        )),
        alone(entry(
            15,
            1,
            EntryKind::TaskList {
                items: shell_tasks(),
            },
        )),
    ]
}

/// The approved Mac check and its result.
fn approval_rows() -> Vec<Row> {
    vec![
        completed(
            entry(
                16,
                1,
                EntryKind::ApprovalRequested {
                    request: "perm-16".to_owned(),
                    tool: "Bash".to_owned(),
                    input: json!({"command": "just mac-check"}),
                    reason: AskReason::ApprovalRequired,
                },
            ),
            vec![entry(
                17,
                1,
                EntryKind::ApprovalAnswered {
                    request: "perm-16".to_owned(),
                    answer: ApprovalAnswer::Allow,
                },
            )],
            Vec::new(),
        ),
        timed_call(
            (18, 1),
            "Bash",
            json!({"command": "just mac-check"}),
            (41_000, "All gates passed on the Mac.", false),
        ),
    ]
}

/// The answered question and the steered follow-up turn.
fn follow_up_rows() -> Vec<Row> {
    vec![
        completed(
            entry(
                20,
                1,
                EntryKind::QuestionAsked {
                    request: "ask-20".to_owned(),
                    questions: vec![placeholders_question()],
                },
            ),
            vec![entry(
                21,
                1,
                EntryKind::QuestionAnswered {
                    request: "ask-20".to_owned(),
                    answers: vec![Some("Yes, keep them".to_owned())],
                    declined: false,
                },
            )],
            Vec::new(),
        ),
        tool_call(22, 1, "Bash", json!({"command": "just ui-snapshots"}), &[]),
        alone(entry(
            23,
            1,
            EntryKind::Notice {
                notice: SessionNotice::Compacted,
            },
        )),
        alone(entry(
            24,
            2,
            EntryKind::UserPrompt {
                text: "Run the Mac check again.".to_owned(),
                steered: true,
                tokens: Vec::new(),
                tray: Vec::new(),
                linked: Vec::new(),
                checkpoint: None,
                prompt_id: None,
            },
        )),
        text(
            25,
            2,
            "The Mac check passes: `title_bar_leaves_the_traffic_lights_alone` finds the first \
             control at 76 px, centred on the 18 px line.",
        ),
    ]
}

/// The Question the finished session asked.
fn placeholders_question() -> QuestionItem {
    QuestionItem {
        header: "Snapshots".to_owned(),
        question: "Keep the dashed placeholders in Linux snapshots?".to_owned(),
        multi_select: false,
        options: vec![
            QuestionChoice {
                label: "Yes, keep them".to_owned(),
                description: String::new(),
            },
            QuestionChoice {
                label: "No, draw nothing".to_owned(),
                description: String::new(),
            },
        ],
    }
}

/// The finished session's rows that the scenes open: the Edit and the
/// second thought.
pub(crate) const KINDS_OPEN: [TimelineSeq; 2] = [TimelineSeq(11), TimelineSeq(14)];

/// The detail of a Session that waits on nothing and can branch.
pub(crate) fn idle_detail() -> SessionDetail {
    SessionDetail {
        can_branch: true,
        mode: PermissionMode::ApprovalRequired,
        ..SessionDetail::default()
    }
}

/// T2: a turn still running: a Subagent at work, the task list open, a
/// command's input streaming, a thought and an answer being written.
pub(crate) fn streaming() -> Vec<Row> {
    vec![
        prompt(
            1,
            1,
            "Find why the sidebar drops frames while fifty agents stream, and fix it.",
        ),
        alone(entry_at(
            2,
            1,
            START + seconds(1) + 4_000,
            EntryKind::Thinking {
                text: "Profile first.".to_owned(),
                incomplete: false,
            },
        )),
        launch(3, 1, "general-purpose"),
        subagent((4, 1), "Bench the switch with 50 workspaces", None, 2),
        live_tasks(6),
        timed_call(
            (7, 1),
            "Edit",
            json!({"file_path": "apps/ensemblr/crates/ensemblr-app/src/model/sidebar.rs"}),
            (110, "The file has been updated.", false),
        ),
        Row::Live,
    ]
}

/// The task list of the running turn: two of five done.
fn live_tasks(seq: u64) -> Row {
    let task = |content: &str, active: &str, status| TaskItem {
        content: content.to_owned(),
        status,
        active_form: active.to_owned(),
    };
    alone(entry(
        seq,
        1,
        EntryKind::TaskList {
            items: vec![
                task(
                    "Profile a frame with fifty streams",
                    "",
                    TaskStatus::Completed,
                ),
                task(
                    "Find the allocations in the sidebar",
                    "",
                    TaskStatus::Completed,
                ),
                task(
                    "Keep last lines as SharedString",
                    "Keeping last lines as SharedString",
                    TaskStatus::InProgress,
                ),
                task("Bench the switch again", "", TaskStatus::Pending),
                task("Update the bench note", "", TaskStatus::Pending),
            ],
        },
    ))
}

/// The live tail of [`streaming`]: a command's input, a thought, an answer.
pub(crate) fn live(cx: &mut App) -> Vec<LiveView> {
    let answer = "The sidebar's fold clones each row's last line into a new `String` on every \
                  frame. Keeping it as a shared string makes the clone a pointer copy, so a \
                  streamed delta";
    vec![
        LiveView {
            kind: LiveKind::ToolInput {
                call: "call-8".to_owned(),
                tool: "Bash".to_owned(),
            },
            text: r#"{"command": "cargo nextest run -p ensemblr-app sidebar --no-fail-fast", "timeout": 600000"#
                .into(),
            view: None,
        },
        LiveView {
            kind: LiveKind::Thinking,
            text: "The list splices one row per change. So the clone must come from the fold"
                .into(),
            view: None,
        },
        LiveView {
            kind: LiveKind::Text,
            text: answer.into(),
            view: Some(cx.new(|cx| TextViewState::markdown(answer, cx).selectable(true))),
        },
    ]
}

/// A Subagent launched by the call `seq - 1`, asked `description`: its
/// card is entry `seq`. `ended` says how and after how
/// long it ended; `steps` tool calls of its own come with it.
fn subagent(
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
fn launch(seq: u64, turn: u32, kind: &str) -> Row {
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

/// The first of [`subagents`]' cards, which the scene opens.
pub(crate) const OPEN_SUBAGENT: TimelineSeq = TimelineSeq(3);

/// T3: every way a turn fails, and a stop.
pub(crate) fn failures() -> Vec<Row> {
    let failure = |seq: u64, turn: u32, failure: TurnFailure| {
        alone(entry(seq, turn, EntryKind::Failure { failure }))
    };
    vec![
        prompt(1, 1, "Bench the switch time with 50 workspaces open."),
        timed_call(
            (2, 1),
            "Bash",
            json!({"command": "just bench -- --scenario switch-50"}),
            (92_000, "", false),
        ),
        failure(
            4,
            1,
            TurnFailure::RateLimit {
                resets_at: Some(NOW + ((60 + 42) * 60 + 10) * 1_000),
            },
        ),
        prompt(5, 2, "Carry on."),
        failure(6, 2, TurnFailure::Billing),
        prompt(
            7,
            3,
            "Write the release notes for 0.3 from the merged pull requests.",
        ),
        failure(8, 3, TurnFailure::Refusal),
        prompt(9, 4, "Push the branch and open the pull request."),
        alone(entry(
            10,
            4,
            EntryKind::ToolRefused {
                request: "perm-10".to_owned(),
                tool: "Bash".to_owned(),
                reason: RefuseReason::ReadOnly,
            },
        )),
        failure(11, 4, TurnFailure::Crash { exit: Some(101) }),
        prompt(12, 5, "Try again."),
        failure(13, 5, TurnFailure::NotSignedIn),
        prompt(14, 6, "Summarize the bench."),
        alone(entry(
            15,
            6,
            EntryKind::Text {
                text: "The switch takes 41 ms at the median and 63 ms at p99 with fifty \
                       workspaces, inside the 100 ms budget. The slowest step is the sidebar's"
                    .to_owned(),
                incomplete: true,
            },
        )),
        failure(16, 6, TurnFailure::Interrupted),
    ]
}

/// The detail of [`failures`]: Read only, as the refusal says.
pub(crate) fn read_only_detail() -> SessionDetail {
    SessionDetail {
        mode: PermissionMode::ReadOnly,
        can_branch: true,
        ..SessionDetail::default()
    }
}

/// T5: far into a long session, older entries still loading above.
pub(crate) fn long() -> Vec<Row> {
    const ASKS: [(&str, &str); 4] = [
        (
            "Profile the Workspace switch again with the new fold.",
            "The switch now spends **41 ms** in the fold and 6 ms in the list. The fold \
             rebuilds every row's text on each switch; caching it by sequence should halve that.",
        ),
        (
            "Cache the rows' text by sequence and measure it once more.",
            "Cached. The fold drops to 19 ms and the switch to 27 ms in all, under the \
             50 ms budget at every window size.",
        ),
        (
            "Does the cache survive a resubscribe after the daemon restarts?",
            "It does: the cache is keyed by sequence, which a resubscribe keeps, so only \
             the rows that changed are folded again. A test now covers the restart.",
        ),
        (
            "Run the bench's soak and tell me if memory grows.",
            "The soak ran for 36 minutes. The app's memory settled at 212 MB after warm-up \
             and stayed within 1% of it; the daemon's within 2%.",
        ),
    ];
    let mut rows = vec![Row::LoadingOlder];
    // Twelve whole turns, older than the newest by thousands of entries:
    // enough rows to overflow the largest window, so Home leaves the bottom.
    for n in 0..12_u32 {
        let turn = 800 + n;
        let seq = 9_400 + u64::from(n) * 10;
        let (ask, answer) = ASKS[usize::try_from(n).unwrap_or_default() % ASKS.len()];
        rows.push(prompt(seq, turn, ask));
        rows.push(timed_call(
            (seq + 1, turn),
            "Read",
            json!({"file_path": format!("apps/ensemblr/crates/ensemblr-app/src/state/chat/part_{n}.rs")}),
            (120 + i64::from(n) * 7, "", false),
        ));
        rows.push(timed_call(
            (seq + 3, turn),
            "Bash",
            json!({"command": format!("cargo nextest run -p ensemblr-app window_{n}")}),
            (8_400 + i64::from(n) * 310, "", false),
        ));
        rows.push(text(seq + 5, turn, answer));
    }
    rows
}

/// T8: a long pasted prompt, cut with Show more, with its attachments.
pub(crate) fn clamped() -> Vec<Row> {
    let mut log = "Here is the crash log from the run, as it came. Find the first frame that is \
                   ours and tell me what state.rs was doing:\n\n"
        .to_owned();
    for frame in 0..28 {
        let line = 140 + frame * 3;
        let _ = writeln!(
            log,
            "  {frame:>2}: ensemblr_app::state::chat::timeline::SessionTimeline::receive at \
             src/state/chat/timeline.rs:{line}"
        );
    }
    log.push_str("\nThe snapshot is in crash.png and the dump in core.txt.");
    let tokens = vec![
        token(&log, AttachmentKind::Image, "crash.png"),
        token(&log, AttachmentKind::File, "core.txt"),
    ];
    vec![
        alone(entry(
            1,
            1,
            EntryKind::UserPrompt {
                text: log,
                steered: false,
                tokens,
                tray: vec![attachment(
                    AttachmentKind::Text,
                    "pasted text.txt",
                    Some(
                        "thread 'main' panicked at src/state/chat/timeline.rs:148:\nindex out of bounds",
                    ),
                )],
                linked: Vec::new(),
                checkpoint: None,
                prompt_id: None,
            },
        )),
        text(
            2,
            1,
            "The first frame that is ours is `SessionTimeline::receive`: it indexes the window \
             with a page's last seq before the page was folded in.",
        ),
    ]
}

/// A1: a session waiting on two permission requests, the first shown.
pub(crate) fn approvals() -> (Vec<Row>, SessionDetail) {
    let request = |id: &str, command: &str| PendingApproval {
        request: id.to_owned(),
        tool: "Bash".to_owned(),
        input: json!({"command": command}),
        reason: AskReason::ApprovalRequired,
        parent_call: None,
    };
    let rows = vec![
        prompt(1, 1, "Push the branch and open the pull request."),
        timed_call(
            (2, 1),
            "Bash",
            json!({"command": "git status --short"}),
            (300, "", false),
        ),
        text(
            4,
            1,
            "The tree is clean. Pushing the branch, then opening the pull request.",
        ),
        alone(entry(
            5,
            1,
            EntryKind::ApprovalRequested {
                request: "perm-5".to_owned(),
                tool: "Bash".to_owned(),
                input: json!({"command": "git push --set-upstream origin psoldunov/the-new-ensemblr"}),
                reason: AskReason::ApprovalRequired,
            },
        )),
    ];
    let detail = SessionDetail {
        approvals: vec![
            request(
                "perm-5",
                "git push --set-upstream origin psoldunov/the-new-ensemblr",
            ),
            request("perm-6", "gh pr create --fill --base master"),
        ],
        ..idle_detail()
    };
    (rows, detail)
}

/// The Questions of A2 (one) and A3 (two, the second multi-select).
pub(crate) fn questions(several: bool) -> (Vec<Row>, SessionDetail) {
    let choice = |label: &str, description: &str| QuestionChoice {
        label: label.to_owned(),
        description: description.to_owned(),
    };
    let layout = QuestionItem {
        header: "Layout".to_owned(),
        question: "Which layout should the Board keep at 960 wide?".to_owned(),
        multi_select: false,
        options: vec![
            choice(
                "Three columns",
                "Backlog, In progress and In review; the rest scroll.",
            ),
            choice(
                "Five narrow columns",
                "Every column at 132 wide, names cut short.",
            ),
            choice(
                "One column at a time",
                "A segmented control picks the column.",
            ),
        ],
    };
    let collapse = QuestionItem {
        header: "Columns".to_owned(),
        question: "Which columns should the Board collapse first when it runs out of width?"
            .to_owned(),
        multi_select: true,
        options: vec![
            choice(
                "Canceled",
                "Least looked at; still a drop target when collapsed.",
            ),
            choice("Done", "Collapses after Canceled, to a 132 wide well."),
            choice("Backlog", "Planned work; often empty in a busy week."),
        ],
    };
    let questions = if several {
        vec![layout, collapse]
    } else {
        vec![layout]
    };
    let rows = vec![
        prompt(1, 1, "Make the Board fit the minimum window."),
        timed_call(
            (2, 1),
            "Read",
            json!({"file_path": "apps/ensemblr/crates/ensemblr-app/src/model/board.rs"}),
            (140, "", false),
        ),
        alone(entry(
            4,
            1,
            EntryKind::QuestionAsked {
                request: "ask-4".to_owned(),
                questions: questions.clone(),
            },
        )),
    ];
    let detail = SessionDetail {
        questions: vec![PendingQuestion {
            request: "ask-4".to_owned(),
            questions,
            parent_call: None,
        }],
        ..idle_detail()
    };
    (rows, detail)
}
