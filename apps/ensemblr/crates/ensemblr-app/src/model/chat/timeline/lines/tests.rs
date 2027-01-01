//! The rows' lines: how a turn reads while it runs and once it settled.

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;

use ensemblr_client::{PendingApproval, SessionDetail};
use ensemblr_core::message::Message;
use ensemblr_core::permission::{ApprovalAnswer, AskReason, RefuseReason};
use ensemblr_core::timeline::{EntryKind, TimelineEntry, TimelineSeq, TurnFailure};
use ensemblr_ui::timeline::{
    Approval, ApprovalOutcome, CallState, Changes, Entry, Line, PromptState, ToBackground,
};
use serde_json::json;

use super::{Built, Facts, Row, Source, build};
use crate::model::chat::timeline::rows::EntryRow;
use crate::ui::snapshots::chat::fixtures::{entry, idle_detail};

pub(super) fn row(entry: TimelineEntry, followers: Vec<TimelineEntry>) -> Row {
    Row::Entry(Arc::new(EntryRow {
        entry,
        followers,
        steps: Vec::new(),
    }))
}

pub(super) fn prompt(seq: u64, turn: u32, checkpoint: bool) -> Row {
    row(
        entry(
            seq,
            turn,
            EntryKind::UserPrompt {
                text: "Fix the band".to_owned(),
                steered: false,
                tokens: Vec::new(),
                tray: Vec::new(),
                linked: Vec::new(),
                checkpoint: checkpoint.then_some(ensemblr_core::checkpoint::TurnId::from_uuid(
                    uuid::Uuid::from_u128(7),
                )),
                prompt_id: None,
                continued_by: None,
            },
        ),
        Vec::new(),
    )
}

pub(super) fn call(
    seq: u64,
    turn: u32,
    tool: &str,
    input: serde_json::Value,
    failed: Option<bool>,
) -> Row {
    let call = format!("c{seq}");
    let result = failed.map(|is_error| {
        entry(
            seq + 1,
            turn,
            EntryKind::ToolResult {
                call: call.clone(),
                output: if is_error {
                    "error: no such file"
                } else {
                    "ok"
                }
                .to_owned(),
                is_error,
                truncated: false,
            },
        )
    });
    row(
        entry(
            seq,
            turn,
            EntryKind::ToolCall {
                call,
                tool: tool.to_owned(),
                input,
            },
        ),
        result.into_iter().collect(),
    )
}

pub(super) fn said(seq: u64, turn: u32, text: &str) -> Row {
    row(
        entry(
            seq,
            turn,
            EntryKind::Text {
                text: text.to_owned(),
                incomplete: false,
            },
        ),
        Vec::new(),
    )
}

/// The lines of `rows`, `running` the turn that runs, the turns in
/// `opened` with their work line open.
pub(super) fn lines_of(
    rows: &[Row],
    running: Option<u32>,
    detail: &SessionDetail,
    opened: &[u32],
) -> Built {
    let turns: HashSet<u32> = opened.iter().copied().collect();
    let ignored = HashSet::new();
    build(
        rows,
        &Facts {
            running,
            turns_flipped: &turns,
            ..facts(detail, &ignored)
        },
    )
}

/// The facts of a settled timeline, git leaving out `ignored`.
pub(super) fn facts<'a>(detail: &'a SessionDetail, ignored: &'a HashSet<PathBuf>) -> Facts<'a> {
    static NONE: std::sync::LazyLock<(HashSet<TimelineSeq>, HashSet<u32>)> =
        std::sync::LazyLock::new(Default::default);
    static MOVES: std::sync::LazyLock<HashSet<String>> = std::sync::LazyLock::new(HashSet::new);
    Facts {
        store: None,
        running: None,
        detail: Some(detail),
        agent: None,
        root: None,
        now: 0,
        calls_open: false,
        flipped: &NONE.0,
        turns_flipped: &NONE.1,
        shown_changes: &NONE.1,
        branch: None,
        ignored,
        moves: &MOVES,
        resets: super::ResetFacts::default(),
    }
}

/// What each line is, in a word, and whether it is a step.
pub(super) fn kinds(built: &Built) -> Vec<String> {
    built.lines.iter().map(kind).collect()
}

/// Returns a short description of `line` for assertions.
fn kind(line: &Line) -> String {
    let word = match &line.entry {
        Entry::Prompt(_) => "prompt".to_owned(),
        Entry::Answer(answer) if answer.last => "answer!".to_owned(),
        Entry::Answer(_) => "said".to_owned(),
        Entry::Tool(call) => format!("tool:{}", call.verb),
        Entry::Work(work) => format!("work:{}/{}", work.calls, work.failed_calls),
        Entry::Changes(_) => "changes".to_owned(),
        Entry::Approval(_) => "approval".to_owned(),
        Entry::Failure(_) => "failure".to_owned(),
        Entry::Notice(_) => "notice".to_owned(),
        other => format!("{other:?}").chars().take(12).collect(),
    };
    if line.step { format!("  {word}") } else { word }
}

#[test]
fn a_settled_turn_folds_to_its_prompt_one_work_line_and_its_answer() {
    let rows = [
        prompt(1, 1, false),
        call(2, 1, "Read", json!({"file_path": "a.rs"}), Some(false)),
        call(4, 1, "Bash", json!({"command": "ls"}), Some(false)),
        said(6, 1, "Done."),
    ];
    let built = lines_of(&rows, None, &idle_detail(), &[]);
    assert_eq!(kinds(&built), ["prompt", "work:2/0", "answer!"]);
    // Each line keeps its row; the folded calls draw nothing.
    assert_eq!(built.rows, [0..1, 1..2, 2..2, 2..3]);
    let Entry::Answer(answer) = &built.lines[2].entry else {
        unreachable!();
    };
    assert!(answer.latest, "the newest answer always shows its actions");
}

#[test]
fn an_opened_work_line_shows_the_ledger_in_place() {
    let rows = [
        prompt(1, 1, false),
        call(2, 1, "Read", json!({"file_path": "a.rs"}), Some(false)),
        said(4, 1, "Done."),
    ];
    let built = lines_of(&rows, None, &idle_detail(), &[1]);
    assert_eq!(
        kinds(&built),
        ["prompt", "work:1/0", "  tool:Read", "answer!"]
    );
}

#[test]
fn a_running_turn_shows_every_call_on_its_own_line() {
    let rows = [
        prompt(1, 1, false),
        call(2, 1, "Read", json!({"file_path": "a.rs"}), Some(false)),
        call(4, 1, "Bash", json!({"command": "cargo test"}), None),
    ];
    let built = lines_of(&rows, Some(1), &idle_detail(), &[]);
    assert_eq!(kinds(&built), ["prompt", "tool:Read", "tool:Bash"]);
    let Entry::Tool(running) = &built.lines[2].entry else {
        unreachable!();
    };
    assert_eq!(running.state, CallState::Running);
}

#[test]
fn a_read_of_a_picture_is_an_image_read_and_a_read_of_code_is_not() {
    let rows = [
        prompt(1, 1, false),
        call(
            2,
            1,
            "Read",
            json!({"file_path": "/w/shot.png"}),
            Some(false),
        ),
        call(4, 1, "Read", json!({"file_path": "/w/a.rs"}), Some(false)),
    ];
    let built = lines_of(&rows, Some(1), &idle_detail(), &[]);
    let images: Vec<_> = built
        .lines
        .iter()
        .filter_map(|line| match &line.entry {
            Entry::Tool(call) => Some(call.image.as_ref().map(|image| image.name.to_string())),
            _ => None,
        })
        .collect();
    assert_eq!(images, [Some("shot.png".to_owned()), None]);
}

#[test]
fn a_last_call_that_failed_says_why_on_the_work_line() {
    let rows = [
        prompt(1, 1, false),
        said(2, 1, "Reading it."),
        call(3, 1, "Read", json!({"file_path": "gone.rs"}), Some(true)),
    ];
    let built = lines_of(&rows, None, &idle_detail(), &[]);
    let Entry::Work(work) = &built.lines[1].entry else {
        panic!("no work line: {:?}", kinds(&built));
    };
    assert_eq!((work.calls, work.failed_calls), (1, 1));
    assert_eq!(work.failure.as_deref(), Some("error: no such file"));
    // What the agent said last stays in view, though a call came after it,
    // and moves down to keep the fold's order.
    assert_eq!(kinds(&built), ["prompt", "work:1/1", "answer!"]);
    assert_eq!(built.rows[1], 1..3);
    assert_eq!(built.rows[2], 3..3);
}

/// The short note folds; the long answer, the message the user sent while the
/// agent worked and what it said last stay, in that order.
#[test]
fn a_long_answer_stays_in_view_when_the_agent_made_calls_and_spoke_again_after_it() {
    let steered = row(
        entry(
            7,
            1,
            EntryKind::UserPrompt {
                text: "Also set up the sync".to_owned(),
                steered: true,
                tokens: Vec::new(),
                tray: Vec::new(),
                linked: Vec::new(),
                checkpoint: None,
                prompt_id: None,
                continued_by: None,
            },
        ),
        Vec::new(),
    );
    let rows = [
        prompt(1, 1, false),
        said(2, 1, "Checking what I can reach."),
        call(
            3,
            1,
            "Bash",
            json!({"command": "vercel whoami"}),
            Some(false),
        ),
        said(
            5,
            1,
            "I can reach Vercel and Neon.\n\nNext: send me the address.",
        ),
        call(6, 1, "Bash", json!({"command": "tally log 1h"}), None),
        steered,
        said(8, 1, "Logged the time."),
    ];
    let built = lines_of(&rows, None, &idle_detail(), &[]);
    assert_eq!(
        kinds(&built),
        ["prompt", "work:2/0", "said", "prompt", "answer!"]
    );
}

/// The diff summary follows the answer and owns Restore and the fold.
#[test]
fn edits_leave_one_sorted_diff_summary_with_restore_after_the_answer() {
    let rows = [
        prompt(1, 1, true),
        call(
            2,
            1,
            "Edit",
            json!({"file_path": "src/a.rs", "old_string": "a", "new_string": "b\nc"}),
            Some(false),
        ),
        call(
            4,
            1,
            "Write",
            json!({"file_path": "src/z.rs", "content": "1\n2\n3\n4"}),
            Some(false),
        ),
        call(
            6,
            1,
            "Write",
            json!({"file_path": "src/0.rs", "content": "1\n2\n3"}),
            Some(false),
        ),
        said(8, 1, "Changed them."),
    ];
    let detail = idle_detail();
    let ignored = HashSet::new();
    let facts = facts(&detail, &ignored);
    let built = build(&rows, &facts);
    assert_eq!(kinds(&built), ["prompt", "work:3/0", "answer!", "changes"]);
    let Entry::Changes(Changes::Diff {
        files,
        all: false,
        restore: true,
    }) = &built.lines[3].entry
    else {
        unreachable!();
    };
    let paths: Vec<&str> = files.iter().map(|file| file.path.as_ref()).collect();
    assert_eq!(paths, ["src/z.rs", "src/0.rs", "src/a.rs"]);
    assert_eq!(
        (files[2].path.as_ref(), files[2].added, files[2].removed),
        ("src/a.rs", 2, 1)
    );
    let shown_changes = HashSet::from([1]);
    let expanded = build(
        &rows,
        &Facts {
            shown_changes: &shown_changes,
            ..facts
        },
    );
    assert!(matches!(
        expanded.lines[3].entry,
        Entry::Changes(Changes::Diff {
            all: true,
            restore: true,
            ..
        })
    ));
}

/// A summary omits ignored files and offers Restore only with a Checkpoint.
#[test]
fn a_diff_summary_leaves_out_the_files_git_ignores() {
    let write = |seq, path: &str| {
        call(
            seq,
            1,
            "Write",
            json!({"file_path": path, "content": "notes"}),
            Some(false),
        )
    };
    let rows = [
        prompt(1, 1, false),
        write(2, "src/a.rs"),
        write(4, ".context/plan.md"),
        said(6, 1, "Wrote them."),
    ];
    let detail = idle_detail();
    assert_eq!(
        super::edited(&rows),
        [PathBuf::from(".context/plan.md"), PathBuf::from("src/a.rs")],
        "what the daemon is asked about"
    );

    let ignored = HashSet::from([PathBuf::from(".context/plan.md")]);
    let built = build(&rows, &facts(&detail, &ignored));
    let Some(Entry::Changes(Changes::Diff {
        files,
        restore: false,
        ..
    })) = built
        .lines
        .iter()
        .map(|line| &line.entry)
        .find(|entry| matches!(entry, Entry::Changes(_)))
    else {
        panic!("the summary shows: {:?}", kinds(&built));
    };
    let paths: Vec<&str> = files.iter().map(|file| file.path.as_ref()).collect();
    assert_eq!(paths, ["src/a.rs"]);

    let both = HashSet::from([PathBuf::from(".context/plan.md"), PathBuf::from("src/a.rs")]);
    let built = build(&rows, &facts(&detail, &both));
    assert!(
        !kinds(&built).contains(&"changes".to_owned()),
        "no summary when git ignores every file: {:?}",
        kinds(&built)
    );
}

/// A known pending approval takes precedence when the Session summary has not arrived.
#[test]
fn a_call_that_waits_for_approval_takes_the_diamond_and_its_request_draws_nothing() {
    let tool = "ensemblr_merge_pull_request";
    let input = json!({"method": "squash"});
    let request = row(
        entry(
            4,
            1,
            EntryKind::ApprovalRequested {
                request: "r1".to_owned(),
                tool: tool.to_owned(),
                input: input.clone(),
                reason: AskReason::default(),
            },
        ),
        Vec::new(),
    );
    let rows = [
        prompt(1, 1, false),
        call(2, 1, tool, input.clone(), None),
        request,
    ];
    let mut detail = idle_detail();
    detail.approvals.push(PendingApproval {
        request: "r1".to_owned(),
        tool: tool.to_owned(),
        input,
        reason: AskReason::ApprovalRequired,
        parent_call: None,
    });
    let built = lines_of(&rows, None, &detail, &[]);
    assert_eq!(
        kinds(&built),
        ["prompt", "tool:Merging pull or merge request"]
    );
    let Entry::Tool(waiting) = &built.lines[1].entry else {
        unreachable!();
    };
    assert_eq!(waiting.state, CallState::AwaitingApproval);
}

#[test]
fn an_answered_request_is_one_line_and_a_denied_call_is_refused() {
    let input = json!({"command": "rm -rf target"});
    let answered = entry(
        5,
        1,
        EntryKind::ApprovalAnswered {
            request: "r1".to_owned(),
            answer: ApprovalAnswer::Deny,
        },
    );
    let request = row(
        entry(
            4,
            1,
            EntryKind::ApprovalRequested {
                request: "r1".to_owned(),
                tool: "Bash".to_owned(),
                input: input.clone(),
                reason: AskReason::default(),
            },
        ),
        vec![answered],
    );
    let rows = [
        prompt(1, 1, false),
        call(2, 1, "Bash", input, None),
        request,
    ];
    let built = lines_of(&rows, Some(1), &idle_detail(), &[]);
    let states: Vec<_> = built
        .lines
        .iter()
        .filter_map(|line| match &line.entry {
            Entry::Tool(call) => Some(call.state.clone()),
            Entry::Approval(Approval::Resolved { outcome, .. }) => {
                assert_eq!(*outcome, ApprovalOutcome::Denied);
                None
            }
            _ => None,
        })
        .collect();
    assert_eq!(states, [CallState::Refused]);
    assert_eq!(kinds(&built), ["prompt", "tool:Bash", "approval"]);
}

#[test]
fn a_resolved_approval_keeps_the_words_on_both_sides_of_its_target() {
    let _language = ensemblr_lang::serial();
    ensemblr_lang::set(ensemblr_lang::Language::German);
    let input = json!({"pattern": "needle", "path": "src/"});
    let said = super::calls::said("Grep", &input, None).call;
    let rows = [
        prompt(1, 1, false),
        row(
            entry(
                2,
                1,
                EntryKind::ApprovalRequested {
                    request: "r1".to_owned(),
                    tool: "Grep".to_owned(),
                    input,
                    reason: AskReason::default(),
                },
            ),
            vec![entry(
                3,
                1,
                EntryKind::ApprovalAnswered {
                    request: "r1".to_owned(),
                    answer: ApprovalAnswer::Allow,
                },
            )],
        ),
    ];
    let built = lines_of(&rows, Some(1), &idle_detail(), &[]);
    let resolved = built
        .lines
        .iter()
        .find_map(|line| match &line.entry {
            Entry::Approval(Approval::Resolved {
                sentence,
                trigger,
                sentence_after,
                ..
            }) => Some((sentence.clone(), trigger.clone(), sentence_after.clone())),
            _ => None,
        })
        .expect("the approval is one line");
    assert_eq!(
        resolved,
        (said.verb, said.target, said.verb_after),
        "the line is the call's words around its target"
    );
}

#[test]
fn a_failure_offers_only_its_recoveries_and_a_stop_is_a_notice() {
    let failed = |seq, failure| {
        row(
            entry(
                seq,
                1,
                EntryKind::Failure {
                    failure,
                    detail: None,
                },
            ),
            Vec::new(),
        )
    };
    let rows = [
        prompt(1, 1, false),
        failed(2, TurnFailure::Crash { exit: Some(1) }),
        failed(3, TurnFailure::Interrupted),
    ];
    let built = lines_of(&rows, None, &idle_detail(), &[]);
    assert_eq!(kinds(&built), ["prompt", "failure", "notice"]);
    let Entry::Failure(failure) = &built.lines[1].entry else {
        unreachable!();
    };
    let ids: Vec<&str> = failure.recoveries.iter().map(|r| r.id.as_ref()).collect();
    assert_eq!(ids, ["retry", "open-diagnostics"]);
}

#[test]
fn a_prompt_on_its_way_says_so() {
    let rows = [Row::Pending {
        id: 3,
        message: Message {
            text: "Again".to_owned(),
            tokens: Vec::new(),
            tray: Vec::new(),
        },
        state: crate::model::chat::echo::EchoState::Sending,
    }];
    let built = lines_of(&rows, None, &idle_detail(), &[]);
    let Entry::Prompt(prompt) = &built.lines[0].entry else {
        unreachable!();
    };
    assert_eq!(prompt.state, PromptState::Sending);
    assert_eq!(Source::of(&built.lines[0].id), Some(Source::Pending(3)));
}

#[test]
fn stored_text_on_a_prompt_keeps_its_file_for_a_click_to_open() {
    let pasted = ensemblr_core::attachment::Attachment {
        kind: ensemblr_core::attachment::AttachmentKind::Text,
        name: "Pasted text.txt".to_owned(),
        path: ".context/attachments/ab/Pasted text.txt".into(),
        bytes: 9_000,
        preview: Some("Full retest log\nPosition 100%".to_owned()),
    };
    let rows = [Row::Pending {
        id: 5,
        message: Message {
            text: "new test results".to_owned(),
            tokens: Vec::new(),
            tray: vec![pasted],
        },
        state: crate::model::chat::echo::EchoState::Sending,
    }];
    let built = lines_of(&rows, None, &idle_detail(), &[]);
    let Entry::Prompt(prompt) = &built.lines[0].entry else {
        unreachable!();
    };
    let [stored] = prompt.stored.as_slice() else {
        panic!("{:?}", prompt.stored);
    };
    assert_eq!(stored.name.as_ref(), "Pasted text.txt");
    assert_eq!(
        stored.path,
        std::path::Path::new(".context/attachments/ab/Pasted text.txt")
    );
}

#[test]
fn a_prompt_that_failed_says_why_with_retry_and_edit() {
    let rows = [Row::Pending {
        id: 4,
        message: Message::text("Again"),
        state: crate::model::chat::echo::EchoState::Failed("Not connected.".to_owned()),
    }];
    let built = lines_of(&rows, None, &idle_detail(), &[]);
    let Entry::Prompt(prompt) = &built.lines[0].entry else {
        unreachable!();
    };
    let PromptState::Refused { reason, recoveries } = &prompt.state else {
        panic!("{:?}", prompt.state);
    };
    assert_eq!(reason.as_ref(), "Not connected.");
    let ids: Vec<&str> = recoveries.iter().map(|r| r.id.as_ref()).collect();
    assert_eq!(ids, ["retry", "edit-prompt"]);
}

#[test]
fn a_source_comes_back_from_its_id() {
    for source in [
        Source::Entry(TimelineSeq(42)),
        Source::Turn(7),
        Source::Pending(3),
        Source::Live(2),
        Source::Other,
    ] {
        assert_eq!(Source::of(&source.id("k")), Some(source));
    }
}

#[test]
fn a_refused_tools_permission_menu_names_the_modes_as_settings_does() {
    let refused = row(
        entry(
            2,
            1,
            EntryKind::ToolRefused {
                request: "perm-1".to_owned(),
                tool: "Bash".to_owned(),
                reason: RefuseReason::ReadOnly,
            },
        ),
        Vec::new(),
    );
    let built = lines_of(&[prompt(1, 1, false), refused], None, &idle_detail(), &[]);
    let Entry::Failure(failure) = &built.lines[1].entry else {
        unreachable!();
    };
    let menu: Vec<(&str, Option<&str>)> = failure.recoveries[0]
        .menu
        .iter()
        .map(|choice| (choice.label.as_ref(), choice.detail.as_deref()))
        .collect();
    assert_eq!(
        menu,
        [
            (
                "Workspace trusted",
                Some("Work inside the Workspace runs freely; leaving it asks first.")
            ),
            ("Approval required", Some("Every write asks first.")),
            ("Read only", Some("Agents change nothing.")),
        ]
    );
}

#[test]
fn a_refused_call_says_its_own_reason_and_only_read_only_offers_the_mode_menu() {
    let refused = |reason| {
        let rows = [
            prompt(1, 1, false),
            row(
                entry(
                    2,
                    1,
                    EntryKind::ToolRefused {
                        request: "r1".to_owned(),
                        tool: "Bash".to_owned(),
                        reason,
                    },
                ),
                Vec::new(),
            ),
        ];
        let built = lines_of(&rows, None, &idle_detail(), &[]);
        let Some(Entry::Failure(failure)) = built.lines.last().map(|line| line.entry.clone())
        else {
            unreachable!();
        };
        (failure.title.to_string(), failure.recoveries.len())
    };
    let (read_only, offers) = refused(RefuseReason::ReadOnly);
    assert!(read_only.contains("Read only"), "{read_only}");
    assert_eq!(offers, 1);
    let (queued, offers) = refused(RefuseReason::ComputeQueue);
    assert!(queued.contains("Compute queue"), "{queued}");
    assert_eq!(offers, 0);
}

#[test]
fn worked_for_leaves_out_the_time_spent_waiting_for_the_user() {
    let at = |seq: u64, ms: i64, kind: EntryKind| TimelineEntry {
        at: ms,
        ..entry(seq, 1, kind)
    };
    let asked = |seq: u64, ms: i64, answered: i64| EntryRow {
        entry: at(
            seq,
            ms,
            EntryKind::ApprovalRequested {
                request: format!("r{seq}"),
                tool: "Bash".to_owned(),
                input: json!({}),
                reason: AskReason::default(),
            },
        ),
        followers: vec![at(
            seq + 1,
            answered,
            EntryKind::ApprovalAnswered {
                request: format!("r{seq}"),
                answer: ApprovalAnswer::Allow,
            },
        )],
        steps: Vec::new(),
    };
    // Two waits that overlap for 2s count once: 10s to 18s.
    let (first, second) = (asked(1, 10_000, 15_000), asked(3, 13_000, 18_000));
    let group = [(0, &first), (1, &second)];
    assert_eq!(super::turns::waited(&group), 8_000);
    // A request still waiting has no end yet: nothing to leave out.
    let open = EntryRow {
        followers: Vec::new(),
        ..asked(5, 20_000, 0)
    };
    assert_eq!(super::turns::waited(&[(0, &open)]), 0);
}

/// A turn whose last row is a call lasts until that call's result.
#[test]
fn worked_for_runs_to_the_result_of_the_turns_last_call() {
    let mut rows = [
        prompt(1, 1, false),
        call(2, 1, "Bash", json!({}), Some(false)),
    ];
    let Row::Entry(first) = &rows[0] else {
        unreachable!();
    };
    let began = first.entry.at;
    if let Row::Entry(last) = &mut rows[1] {
        Arc::make_mut(last).followers[0].at = began + 600_000;
    }

    let built = lines_of(&rows, None, &idle_detail(), &[]);

    let worked = built.lines.iter().find_map(|line| match &line.entry {
        Entry::Work(work) => work.worked,
        _ => None,
    });
    assert_eq!(worked, Some(super::turns::millis(600_000)));
}

/// `text` as a prompt with a file chip on its `notes.md`.
fn tokened(text: &str) -> Message {
    let start = u32::try_from(text.find("notes.md").unwrap_or_default()).unwrap_or_default();
    Message {
        text: text.to_owned(),
        tokens: vec![ensemblr_core::message::Token {
            range: start..start + 8,
            attachment: ensemblr_core::attachment::Attachment {
                kind: ensemblr_core::attachment::AttachmentKind::File,
                name: "notes.md".to_owned(),
                path: "notes.md".into(),
                bytes: 0,
                preview: None,
            },
        }],
        tray: Vec::new(),
    }
}

/// A prompt's chips sit in its words, where the composer drew them, whatever
/// its shape: one line or several, indented or not.
#[test]
fn a_prompts_chips_sit_in_its_words_whatever_its_shape() {
    for text in [
        "see notes.md please",
        "a\nsee notes.md\nb",
        "a\n  notes.md\nc\nd",
    ] {
        let message = tokened(text);
        let sent = Row::Pending {
            id: 1,
            message: message.clone(),
            state: crate::model::chat::echo::EchoState::Sending,
        };
        let recorded = row(
            entry(
                1,
                1,
                EntryKind::UserPrompt {
                    text: message.text.clone(),
                    steered: false,
                    tokens: message.tokens.clone(),
                    tray: Vec::new(),
                    linked: Vec::new(),
                    checkpoint: None,
                    prompt_id: None,
                    continued_by: None,
                },
            ),
            Vec::new(),
        );
        for built in [
            lines_of(&[sent], None, &idle_detail(), &[]),
            lines_of(&[recorded], None, &idle_detail(), &[]),
        ] {
            let Entry::Prompt(prompt) = &built.lines[0].entry else {
                unreachable!();
            };
            let at = text.find("notes.md").unwrap_or_default();
            assert_eq!(prompt.attachments.len(), 1, "{text:?}");
            assert_eq!(prompt.inline, vec![at..at + 8], "{text:?}");
        }
    }
}

#[test]
fn a_session_chip_on_a_sent_prompt_says_its_name_not_its_id() {
    let chip = super::entries::attachment(&ensemblr_core::attachment::Attachment {
        kind: ensemblr_core::attachment::AttachmentKind::Session,
        name: "Review the diff".to_owned(),
        path: "01940000-0000-7000-8000-000000000002".into(),
        bytes: 0,
        preview: None,
    });

    assert_eq!(chip.label, Some("Review the diff".into()));
}

/// Checks the label and availability of the one tab linked from `built`: its
/// `title`, and whether it is `open`.
pub(super) fn assert_session_link(built: &Built, title: &str, open: bool) {
    let tab = built
        .lines
        .iter()
        .find_map(|line| match &line.entry {
            Entry::Tool(call) => match &call.kind {
                ensemblr_ui::timeline::ToolKind::Control { tab, .. } => tab.as_deref(),
                _ => None,
            },
            _ => None,
        })
        .expect("the line refers to its target");
    assert_eq!(tab.title.as_deref(), Some(title));
    assert_eq!(tab.open, open);
}

/// Follow-ups resolve to the app's title and link only while their tab is open.
#[test]
fn a_follow_up_uses_the_tab_title_even_when_the_tab_closes() {
    use ensemblr_client::{SessionState, SessionSummary};
    use ensemblr_core::{HarnessId, SessionId, WorkspaceId};

    let id = SessionId::from_uuid(uuid::Uuid::from_u128(24));
    let workspace = WorkspaceId::from_uuid(uuid::Uuid::from_u128(25));
    let rows = [
        prompt(1, 1, false),
        call(
            2,
            1,
            "ensemblr_send_follow_up",
            json!({"agentSessionId": id.to_string(), "prompt": "Check the tests."}),
            Some(false),
        ),
    ];
    let ignored = HashSet::new();
    let detail = idle_detail();
    for state in [SessionState::Idle, SessionState::Closed] {
        let session = SessionSummary {
            name: Some("Find regressions".to_owned()),
            ..SessionSummary::new(id, workspace, HarnessId::Codex, None, state)
        };
        let store = crate::model::workspaces::Store {
            sessions: [(id, session)].into(),
            ..Default::default()
        };
        let built = build(
            &rows,
            &Facts {
                store: Some(&store),
                running: Some(1),
                ..facts(&detail, &ignored)
            },
        );
        assert_session_link(&built, "Find regressions", state == SessionState::Idle);
    }
}

/// The verbs of a timeline whose store knows Child worktree `parser` by
/// `id`, with one call of `tool` asking for it by that id, answered `result`.
fn child_call_verbs(
    id: ensemblr_core::WorktreeId,
    tool: &str,
    result: Option<&str>,
) -> Vec<String> {
    use crate::model::workspaces::Store;
    use crate::model::workspaces::testing::{workspace, workspace_id};

    let mut parent = workspace(1, 1, "Review");
    parent.children = vec![ensemblr_client::WorktreeSummary {
        id,
        name: ensemblr_core::WorktreeName::new("parser").expect("a name"),
        branch: ensemblr_core::BranchName::new("you/alpha--parser").expect("a branch"),
        state: ensemblr_core::WorktreeState::Live,
        ahead: None,
        behind: None,
        dirty: None,
        sessions: 0,
        working: 0,
        path: None,
    }];
    let mut store = Store::default();
    store.workspaces.insert(workspace_id(1), parent);
    let asked = entry(
        2,
        1,
        EntryKind::ToolCall {
            call: "c2".to_owned(),
            tool: tool.to_owned(),
            input: json!({"worktreeId": id.to_string()}),
        },
    );
    let answered = result.map(|output| {
        entry(
            3,
            1,
            EntryKind::ToolResult {
                call: "c2".to_owned(),
                output: output.to_owned(),
                is_error: false,
                truncated: false,
            },
        )
    });
    let rows = [
        prompt(1, 1, false),
        row(asked, answered.into_iter().collect()),
    ];
    let detail = idle_detail();
    let ignored = HashSet::new();
    let built = build(
        &rows,
        &Facts {
            store: Some(&store),
            running: Some(1),
            ..facts(&detail, &ignored)
        },
    );
    built
        .lines
        .iter()
        .filter_map(|line| match &line.entry {
            Entry::Tool(call) => Some(call.verb.to_string()),
            _ => None,
        })
        .collect()
}

/// A merge asked for by a worktree's id reads by the name the store has for it.
#[test]
fn a_running_merge_names_the_worktree_the_call_gave_by_id() {
    let id = ensemblr_core::WorktreeId::from_uuid(uuid::Uuid::from_u128(7));
    let verbs = child_call_verbs(id, "mcp__ensemblr__ensemblr_merge_worktree", None);
    assert_eq!(verbs, ["Merging parser"]);
}

#[test]
fn a_discard_names_the_worktree_and_keeps_its_recovery_ref_verbatim() {
    let id = ensemblr_core::WorktreeId::from_uuid(uuid::Uuid::from_u128(7));
    let kept = format!("refs/ensemblr/worktrees/{id}");
    let result = json!({"ok": true, "snapshotRef": kept}).to_string();
    let verbs = child_call_verbs(
        id,
        "mcp__ensemblr__ensemblr_discard_worktree",
        Some(&result),
    );
    assert_eq!(verbs, [format!("Discarded parser, kept as {kept}")]);
}

/// A call offers the move only while it runs and the Harness says it holds the
/// turn, and waits once it was asked for.
#[test]
fn only_a_command_that_holds_the_running_turn_offers_to_move() {
    let input = || json!({"command": "ffmpeg -i in.mov out.mp4"});
    let rows = [
        prompt(1, 1, false),
        call(2, 1, "Bash", input(), None),
        call(3, 1, "Bash", input(), None),
        call(4, 1, "Bash", input(), Some(false)),
    ];
    let mut detail = idle_detail();
    detail.activity.foreground_calls = vec!["c2".to_owned(), "c4".to_owned()];
    let offers = |detail: &SessionDetail, running: Option<u32>, moves: &[&str]| {
        let (ignored, moves) = (
            HashSet::new(),
            moves.iter().map(|call| (*call).to_owned()).collect(),
        );
        let facts = Facts {
            running,
            moves: &moves,
            calls_open: false,
            ..facts(detail, &ignored)
        };
        build(&rows, &facts)
            .lines
            .iter()
            .filter_map(|line| match &line.entry {
                Entry::Tool(call) => Some(call.to_background),
                _ => None,
            })
            .collect::<Vec<_>>()
    };

    let (no, offered) = (ToBackground::No, ToBackground::Offered);
    assert_eq!(offers(&detail, Some(1), &[]), [offered, no, no]);
    assert_eq!(
        offers(&detail, Some(1), &["c2"]),
        [ToBackground::Asked, no, no]
    );
    assert!(offers(&detail, None, &[]).iter().all(|offer| *offer == no));
    detail.activity.stale = true;
    assert_eq!(offers(&detail, Some(1), &[]), [no, no, no]);
}
