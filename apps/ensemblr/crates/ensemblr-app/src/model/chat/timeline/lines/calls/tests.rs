//! A call's words, whichever Harness made it.

use std::path::Path;

use ensemblr_core::timeline::{EntryKind, TimelineEntry, TimelineSeq};
use ensemblr_ui::timeline::{CallState, RichResult, ToolKind};
use serde_json::json;

use super::{Output, Status, call, cut, input_text, lines_read, partial_input, reason, said};

fn says(tool: &str, input: &serde_json::Value) -> (ToolKind, String, Option<String>) {
    let said = said(tool, input, Some(Path::new("/work/tree")));
    (
        said.call.kind,
        said.call.verb.to_string(),
        said.call.target.map(|target| target.to_string()),
    )
}

/// Checks the English verb and relative path for a file read.
#[test]
fn a_call_reads_as_its_verb_and_its_target_under_the_worktree() {
    let _language = ensemblr_lang::serial();
    assert_eq!(
        says(
            "Read",
            &json!({"file_path": "/work/tree/src/lib.rs", "offset": 10, "limit": 31})
        ),
        (
            ToolKind::Read,
            "Read".to_owned(),
            Some("src/lib.rs:10–40".to_owned())
        )
    );
    assert_eq!(
        says("Bash", &json!({"command": "cargo test\necho done"})),
        (
            ToolKind::Shell,
            "Bash".to_owned(),
            Some("cargo test".to_owned())
        )
    );
    assert_eq!(
        says("Grep", &json!({"pattern": "TRAFFIC", "path": "crates/"})),
        (
            ToolKind::Search,
            "Grep".to_owned(),
            Some("TRAFFIC in crates/".to_owned())
        )
    );
    assert_eq!(
        says("mcp__linear__create_issue", &json!({"title": "x"})),
        (
            ToolKind::Mcp {
                server: "linear".into()
            },
            "create_issue".to_owned(),
            Some("linear".to_owned())
        )
    );
    assert_eq!(
        says("Frobnicate", &json!({"level": 3, "what": "the thing"})),
        (
            ToolKind::Other,
            "Frobnicate".to_owned(),
            Some("the thing".to_owned())
        )
    );
}

/// Checks that both listing tool names display their folder without a file link.
#[test]
fn directory_listing_displays_a_path_without_a_file_link() {
    for tool in ["LS", "ls"] {
        let call = said(
            tool,
            &json!({"path": "/work/tree/src"}),
            Some(Path::new("/work/tree")),
        )
        .call;
        assert_eq!(call.kind, ToolKind::Read);
        assert_eq!(call.target.as_deref(), Some("src"));
        assert_eq!(call.file, None);
    }
}

#[test]
fn a_known_tool_with_no_target_shows_its_own_name_in_any_language() {
    let _language = ensemblr_lang::serial();
    ensemblr_lang::set(ensemblr_lang::Language::Japanese);
    let said = said("Read", &json!({}), Some(Path::new("/work/tree")));
    assert_eq!(said.call.verb.as_ref(), "Read");
    assert_eq!(said.call.verb_after, None);
    assert_eq!(said.call.target, None);
}

#[test]
fn every_harness_shell_reads_as_the_same_line() {
    let lines: Vec<_> = [
        ("Bash", json!({"command": "git status"})),
        ("shell", json!({"command": ["git", "status"]})),
        ("exec_command", json!({"cmd": "git status"})),
    ]
    .iter()
    .map(|(tool, input)| says(tool, input))
    .collect();
    assert!(lines.windows(2).all(|pair| pair[0] == pair[1]), "{lines:?}");
}

#[test]
fn an_edit_ends_in_its_counts_and_opens_to_its_diff() {
    let edit = call(
        (
            "Edit",
            &json!({"file_path": "a.rs", "old_string": "a", "new_string": "b\nc"}),
        ),
        Status::Done(400),
        None,
        false,
        None,
    );
    assert_eq!(edit.counts, Some((2, 1)));
    assert!(matches!(edit.rich, Some(RichResult::Diff(_))));
    assert_eq!(edit.file.as_deref(), Some(Path::new("a.rs")));
}

/// Checks test counts and the English reason for a failure.
#[test]
fn a_test_run_reads_its_counts_and_a_failure_says_why() {
    let _language = ensemblr_lang::serial();
    let output = Output {
        text: "test a ... FAILED\ntest result: FAILED. 4 passed; 1 failed;",
        is_error: true,
        truncated: false,
    };
    let run = call(
        ("Bash", &json!({"command": "cargo test"})),
        Status::Failed(1_200),
        Some(output),
        true,
        None,
    );
    let Some(RichResult::Tests(tests)) = &run.rich else {
        panic!("no test run: {:?}", run.rich);
    };
    assert_eq!((tests.passed, tests.failed), (4, 1));
    assert_eq!(
        run.state,
        CallState::Failed {
            reason: Some("1 test failed".into())
        }
    );
    assert!(run.output_head.is_some(), "an opened call shows its output");
}

#[test]
fn a_call_is_done_failed_running_or_stopped_by_its_result_and_turn() {
    let entry = |seq, at, kind| TimelineEntry {
        seq: TimelineSeq(seq),
        turn: 2,
        at,
        parent_call: None,
        kind,
    };
    let call = entry(
        5,
        1_000,
        EntryKind::ToolCall {
            call: "c".to_owned(),
            tool: "Bash".to_owned(),
            input: json!({}),
        },
    );
    let result = |is_error| {
        entry(
            6,
            15_200,
            EntryKind::ToolResult {
                call: "c".to_owned(),
                output: String::new(),
                is_error,
                truncated: false,
            },
        )
    };
    assert_eq!(
        Status::of(&call, &[result(false)], None),
        Status::Done(14_200)
    );
    assert_eq!(
        Status::of(&call, &[result(true)], Some(2)),
        Status::Failed(14_200)
    );
    assert_eq!(Status::of(&call, &[], Some(2)), Status::Running);
    assert_eq!(Status::of(&call, &[], Some(3)), Status::Stopped);
}

#[test]
fn a_streaming_input_shows_its_fields_as_far_as_they_got() {
    assert_eq!(
        partial_input(r#"{"command": "cargo nextest run -p ensemblr-app"#),
        json!({"command": "cargo nextest run -p ensemblr-app"})
    );
    assert_eq!(
        partial_input(r#"{"file_path": "src/a \"b\".rs", "old_"#),
        json!({"file_path": "src/a \"b\".rs"})
    );
    assert_eq!(partial_input("{"), json!({}));
}

/// Checks the English truncation summary and output boundary.
#[test]
fn a_long_input_says_how_much_more_and_output_cuts_on_a_boundary() {
    let _language = ensemblr_lang::serial();
    let long = (1..=15)
        .map(|n| format!("line {n}"))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(input_text("Bash", &json!({"command": long})).ends_with("… 3 more lines"));
    assert_eq!(cut("abc", 8), ("abc", false));
    assert_eq!(cut("aé", 2), ("a", true));
}

#[test]
fn a_failed_call_says_the_line_that_names_its_error() {
    let output = Output {
        text: "   Compiling app\nerror[E0425]: cannot find value `x`\n  --> src/a.rs:3",
        is_error: true,
        truncated: false,
    };
    let built = call(
        ("Bash", &json!({"command": "cargo build"})),
        Status::Failed(900),
        Some(output),
        false,
        None,
    );
    assert_eq!(
        built.state,
        CallState::Failed {
            reason: Some("error[E0425]: cannot find value `x`".into())
        }
    );
}

#[test]
fn a_long_reason_ends_on_a_whole_word_with_an_ellipsis() {
    let long = "`cargo test` is a heavy command, and heavy commands run through Ensemblr's \
                compute queue so the machine stays usable: call `run_queued` instead";
    let said = reason(long)
        .map(|said| said.to_string())
        .unwrap_or_default();
    assert!(said.ends_with("usable:…"), "{said}");
    assert_eq!(
        reason("short and whole").as_deref(),
        Some("short and whole")
    );
}

/// Checks that an oversized offset saturates both range and preview line.
#[test]
fn a_read_with_an_enormous_offset_names_its_lines_without_overflowing() {
    let (range, first) = lines_read(&json!({"offset": u64::MAX, "limit": 2}));
    assert_eq!(range, Some(format!(":{}–{}", u64::MAX, u64::MAX)));
    assert_eq!(first, Some(u32::MAX));
}

/// An Ensemblr launch shows the authored title in both states.
#[test]
fn a_control_launch_reads_as_an_action_and_its_title() {
    let input = json!({"title": "Inspect the cache"});
    for (status, expected) in [
        (Status::Running, "Starting sub-agent"),
        (Status::Done(12), "Started sub-agent"),
        (Status::Failed(12), "Couldn't start sub-agent"),
    ] {
        let line = call(
            ("mcp__ensemblr__ensemblr_start_conversation", &input),
            status,
            None,
            false,
            None,
        );
        assert_eq!(line.verb.as_ref(), expected);
        assert_eq!(line.target.as_deref(), Some("Inspect the cache"));
    }
}

/// Checks the file line carried by ranged and unranged Reads.
#[test]
fn a_read_reveals_the_first_line_of_its_range() {
    for (input, line, label) in [
        (json!({"path": "a.rs", "offset": 40}), Some(40), "a.rs:40–"),
        (json!({"path": "a.rs", "offset": 0}), Some(1), "a.rs:1–"),
        (json!({"path": "a.rs", "limit": 5}), Some(1), "a.rs:1–5"),
        (json!({"path": "a.rs"}), None, "a.rs"),
    ] {
        let call = said("Read", &input, None).call;
        assert_eq!(call.line, line);
        assert_eq!(call.target.as_deref(), Some(label));
    }
}
