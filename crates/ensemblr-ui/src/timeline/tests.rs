use std::time::Duration;

use super::spacing::{BETWEEN, TOP, TURN, gap_above};
use super::*;

fn line(key: &str, entry: Entry) -> Line {
    Line::new(Id::new(key.to_owned(), 0), entry)
}

fn call(key: &str, state: CallState) -> Line {
    let mut call = ToolCall::new(ToolKind::Read, "Read");
    call.state = state;
    line(key, Entry::Tool(call))
}

fn prompt(key: &str) -> Line {
    line(
        key,
        Entry::Prompt(Prompt {
            text: "Sum up March".into(),
            ..Prompt::default()
        }),
    )
}

fn answer(key: &str) -> Line {
    line(
        key,
        Entry::Answer(Answer {
            markdown: "Done.".into(),
            last: true,
            ..Answer::default()
        }),
    )
}

fn turn(lines: Vec<Line>, state: TurnState) -> Turn {
    Turn {
        lines,
        state,
        worked: Some(Duration::from_secs(9)),
    }
}

fn keys(lines: &[Line]) -> Vec<String> {
    lines
        .iter()
        .map(|line| {
            let kind = match &line.entry {
                Entry::Work(_) => "work:",
                _ if line.step => "step:",
                _ => "",
            };
            format!("{kind}{}", line.id.key)
        })
        .collect()
}

#[test]
fn durations_read_as_the_ledger_does() {
    assert_eq!(words::duration(Duration::from_millis(40)), "<0.1s");
    assert_eq!(words::duration(Duration::from_millis(420)), "0.4s");
    assert_eq!(words::duration(Duration::from_secs(12)), "12s");
    assert_eq!(words::duration(Duration::from_secs(131)), "2m 11s");
    assert_eq!(words::duration(Duration::from_mins(62)), "1h 2m");
}

#[test]
fn a_turns_clock_reads_as_a_stopwatch() {
    assert_eq!(words::elapsed(Duration::from_secs(9)), "9s");
    assert_eq!(words::elapsed(Duration::from_secs(185)), "3m 05s");
    assert_eq!(words::elapsed(Duration::from_mins(62)), "1h 02m");
}

#[test]
fn the_work_line_says_how_long_and_how_many_calls() {
    let work = WorkLine {
        worked: Some(Duration::from_secs(9)),
        calls: 4,
        ..WorkLine::default()
    };
    assert_eq!(words::worked(&work), "Worked for 9s · 4 tool calls");
    let quick = WorkLine {
        worked: Some(Duration::from_millis(300)),
        calls: 1,
        ..WorkLine::default()
    };
    assert_eq!(words::worked(&quick), "1 tool call");
    assert_eq!(words::failed_calls(&quick), None);
    let failed = WorkLine {
        failed_calls: 2,
        ..WorkLine::default()
    };
    assert_eq!(words::failed_calls(&failed).as_deref(), Some("2 failed"));
}

#[test]
fn counts_and_facts_read_in_words() {
    assert_eq!(words::tasks(3, 7), "Tasks · 3 of 7 done");
    assert_eq!(words::tests(612, 2), "612 passed · 2 failed");
    assert_eq!(words::tests(612, 0), "612 passed");
    assert_eq!(
        words::sub_agent_facts(14, Some(Duration::from_secs(131))),
        "14 steps · 2m 11s"
    );
    assert_eq!(words::sub_agent_facts(1, None), "1 step");
    assert_eq!(words::files_changed(1), "1 file changed");
    assert_eq!(words::countdown(Duration::from_secs(245)), "4:05");
    assert_eq!(words::countdown(Duration::from_secs(6_130)), "1:42:10");
    assert_eq!(
        words::thought_for(Some(Duration::from_secs(12))),
        "Thought for 12s"
    );
}

#[test]
fn plain_text_drops_the_marks_and_keeps_the_words() {
    let markdown = "# March\n\nRevenue grew **14%** on `February`.\n\n- See [the sheet](https://x.test/s)\n\n| Vendor | Amount |\n| --- | ---: |\n| ACME | 12 |\n\n```\nlet x = *y;\n```";
    assert_eq!(
        words::plain_text(markdown),
        "March\n\nRevenue grew 14% on February.\n\n- See the sheet\n\nVendor\tAmount\nACME\t12\n\nlet x = *y;"
    );
}

#[test]
fn a_preview_line_drops_markdowns_marks() {
    // A link keeps its text, even one an earlier cut left open.
    assert_eq!(
        words::preview_line("See [the docs](https://x.test/docs) first"),
        "See the docs first"
    );
    assert_eq!(
        words::preview_line("See [the docs](https\u{2026}"),
        "See the docs"
    );
    assert_eq!(
        words::preview_line("Ran `cargo nextest` and **all** _passed_"),
        "Ran cargo nextest and all passed"
    );
    assert_eq!(
        words::preview_line("## Done\n\n- Fixed the dock\n2. Wrote tests"),
        "Done Fixed the dock Wrote tests"
    );
    assert_eq!(
        words::preview_line("Opened a pull request against main"),
        "Opened a pull request against main"
    );
}

#[test]
fn snake_case_words_keep_their_underscores() {
    assert_eq!(words::plain_text("Run my_script now"), "Run my_script now");
}

#[test]
fn the_presets_differ_only_where_the_spec_says() {
    let concierge = Preset::concierge();
    let ensemblr = Preset::ensemblr();
    assert_eq!(concierge.tool_line, ToolLine::Plain);
    assert_eq!(ensemblr.tool_line, ToolLine::Technical);
    assert_eq!(concierge.target, Target::FolderName);
    assert_eq!(ensemblr.target, Target::Path);
    assert_eq!(concierge.input_shown, InputShown::BehindDetails);
    assert_eq!(ensemblr.input_shown, InputShown::UpFront);
    assert!(!concierge.edit_counts && ensemblr.edit_counts);
    assert_eq!(concierge.rich_results, RichResults::None);
    assert_eq!(ensemblr.rich_results, RichResults::DiffsAndTests);
    assert_eq!(concierge.changes, ChangesShown::Files);
    assert_eq!(ensemblr.changes, ChangesShown::Diff);
    assert_eq!(concierge.durations, Durations::Hover);
    assert_eq!(ensemblr.durations, Durations::Always);
    assert_eq!(concierge.sub_agents, SubAgents::Folded);
    assert_eq!(ensemblr.sub_agents, SubAgents::OpenWhileRunning);
    assert_eq!(concierge.sending, Sending::WorkingRow);
    assert_eq!(ensemblr.sending, Sending::Under);
    // Rich answers (ADR 0132): Ensemblr has no link cards.
    assert!(concierge.images && ensemblr.images);
    assert!(concierge.video && ensemblr.video);
    assert!(concierge.link_cards && !ensemblr.link_cards);
    assert!(concierge.charts && ensemblr.charts);
    assert_eq!(ensemblr.shown(), crate::markdown::Shown::DEFAULT);
}

#[test]
fn a_running_turn_keeps_every_line() {
    let lines = vec![prompt("p"), call("a", CallState::Running)];
    let running = turn(lines.clone(), TurnState::Running);
    assert_eq!(settle(&running, false), lines);
}

#[test]
fn a_settled_turn_folds_its_work_behind_one_line() {
    let done = turn(
        vec![
            prompt("p"),
            call("a", CallState::Done),
            call("b", CallState::Done),
            answer("x"),
        ],
        TurnState::Done,
    );
    let settled = settle(&done, false);
    assert_eq!(keys(&settled), ["p", "work:p", "x"]);
    let Some(Entry::Work(work)) = settled.get(1).map(|line| &line.entry) else {
        panic!("no work line");
    };
    assert_eq!((work.calls, work.failed_calls), (2, 0));
    assert_eq!(work.worked, Some(Duration::from_secs(9)));
}

#[test]
fn an_opened_work_line_shows_its_steps_in_place() {
    let done = turn(
        vec![
            prompt("p"),
            call("a", CallState::Done),
            call("b", CallState::Done),
            answer("x"),
        ],
        TurnState::Done,
    );
    assert_eq!(
        keys(&settle(&done, true)),
        ["p", "work:p", "step:a", "step:b", "x"]
    );
}

#[test]
fn a_failed_call_the_agent_got_past_folds_and_is_counted() {
    let done = turn(
        vec![
            prompt("p"),
            call("a", CallState::Done),
            call("b", CallState::Failed { reason: None }),
            answer("x"),
        ],
        TurnState::Done,
    );
    let settled = settle(&done, false);
    assert_eq!(keys(&settled), ["p", "work:p", "x"]);
    let Some(Entry::Work(work)) = settled.get(1).map(|line| &line.entry) else {
        panic!("no work line");
    };
    assert_eq!((work.failed_calls, work.failure.clone()), (1, None));
}

#[test]
fn a_last_call_that_failed_with_nothing_said_after_names_the_failure() {
    let done = turn(
        vec![
            prompt("p"),
            answer("x"),
            call(
                "a",
                CallState::Failed {
                    reason: Some("Exit code 1".into()),
                },
            ),
        ],
        TurnState::Done,
    );
    let settled = settle(&done, false);
    assert_eq!(keys(&settled), ["p", "work:p", "x"]);
    let Some(Entry::Work(work)) = settled.get(1).map(|line| &line.entry) else {
        panic!("no work line");
    };
    assert_eq!(work.failure.as_deref(), Some("Exit code 1"));
}

#[test]
fn the_answer_stays_in_view_when_a_call_came_after_it() {
    let done = turn(
        vec![
            prompt("p"),
            answer("early"),
            call("a", CallState::Done),
            answer("x"),
            call("b", CallState::Done),
        ],
        TurnState::Done,
    );
    assert_eq!(keys(&settle(&done, false)), ["p", "work:p", "x"]);
    assert_eq!(
        keys(&settle(&done, true)),
        ["p", "work:p", "step:early", "step:a", "step:b", "x"]
    );
}

#[test]
fn sub_agent_cards_and_answered_questions_stay_in_view() {
    let card = line(
        "s",
        Entry::SubAgent(SubAgent {
            asked: "Sort the invoices".into(),
            kind: None,
            steps: 3,
            took: None,
            state: CallState::Done,
            open: false,
            stacked: false,
        }),
    );
    let answered = line(
        "q",
        Entry::Questions(Questions::Answered(Answered {
            asked: Vec::new(),
            declined: true,
            declined_line: "You declined to answer Claude's question".into(),
        })),
    );
    let done = turn(
        vec![
            prompt("p"),
            answered,
            call("a", CallState::Done),
            card,
            call("b", CallState::Done),
            answer("x"),
        ],
        TurnState::Done,
    );
    assert_eq!(keys(&settle(&done, false)), ["p", "work:p", "q", "s", "x"]);
}

#[test]
fn the_fold_keeps_what_the_work_kept_then_the_answer_and_what_came_after() {
    let parts = [
        Part::said("Reading the March sheet."),
        Part::Kept,
        Part::Call { failed: false },
        Part::Other,
        Part::Call { failed: true },
        Part::Other,
    ];
    let folded = fold(&parts);
    assert_eq!(folded.work, [2, 3, 4]);
    assert_eq!(folded.shown, [1, 0, 5]);
    assert_eq!(folded.answer, Some(0));
    assert_eq!((folded.calls, folded.failed_calls), (2, 1));
    assert_eq!(folded.failed_last, Some(4));
}

#[test]
fn a_long_message_stays_in_view_though_calls_and_more_words_came_after_it() {
    let parts = [
        Part::said("Checking what I can reach."),
        Part::Call { failed: false },
        Part::said("Here is what I can do without you:\n\n- Vercel\n- Neon"),
        Part::Call { failed: false },
        // A message the user sent while the turn ran.
        Part::Kept,
        Part::said("Logged the time."),
    ];
    let folded = fold(&parts);
    assert_eq!(folded.work, [0, 1, 3]);
    assert_eq!(folded.shown, [2, 4, 5]);
    assert_eq!(folded.answer, Some(5));
    assert_eq!(folded.calls, 2);
}

#[test]
fn a_one_line_note_is_short_and_a_second_line_or_a_longer_one_is_long() {
    let line = "a".repeat(280);
    assert_eq!(Part::said(&line), Part::Said { long: false });
    assert_eq!(
        Part::said(&format!("  {line}\n")),
        Part::Said { long: false }
    );
    assert_eq!(Part::said(&format!("{line}a")), Part::Said { long: true });
    assert_eq!(
        Part::said("Done.\nNext: run it."),
        Part::Said { long: true }
    );
}

#[test]
fn a_turn_without_calls_folds_nothing_and_answers_with_its_last_words() {
    let folded = fold(&[Part::said("Summing."), Part::Other, Part::said("Done.")]);
    assert_eq!(folded.work, [] as [usize; 0]);
    assert_eq!(folded.shown, [0, 1, 2]);
    assert_eq!(folded.answer, Some(2));
}

#[test]
fn what_needs_the_user_never_folds() {
    let waiting = line(
        "q",
        Entry::Questions(Questions::Waiting("Waiting for your answer".into())),
    );
    let done = turn(
        vec![
            prompt("p"),
            call("a", CallState::Done),
            waiting,
            answer("x"),
        ],
        TurnState::Done,
    );
    assert_eq!(keys(&settle(&done, false)), ["p", "work:p", "q", "x"]);
}

#[test]
fn a_failed_turn_folds_as_any_other() {
    let failed = turn(
        vec![prompt("p"), call("a", CallState::Done), answer("x")],
        TurnState::Failed,
    );
    assert_eq!(keys(&settle(&failed, false)), ["p", "work:p", "x"]);
}

#[test]
fn a_turn_with_no_work_settles_as_it_was() {
    let lines = vec![prompt("p"), answer("x")];
    assert_eq!(settle(&turn(lines.clone(), TurnState::Done), false), lines);
}

#[test]
fn prompts_open_turns_and_one_line_entries_stack_flush() {
    let (p, a, b, x) = (
        prompt("p"),
        call("a", CallState::Done),
        call("b", CallState::Done),
        answer("x"),
    );
    assert_eq!(gap_above(None, &p), TOP);
    assert!((gap_above(Some(&x), &p) - TURN).abs() < f32::EPSILON);
    assert!(gap_above(Some(&a), &b).abs() < f32::EPSILON);
    assert!((gap_above(Some(&b), &x) - BETWEEN).abs() < f32::EPSILON);
    assert!((gap_above(Some(&p), &a) - BETWEEN).abs() < f32::EPSILON);
}

#[test]
fn an_opened_call_ends_its_run() {
    let mut opened = call("a", CallState::Done);
    if let Entry::Tool(call) = &mut opened.entry {
        call.open = true;
    }
    let next = call("b", CallState::Done);
    assert!((gap_above(Some(&opened), &next) - BETWEEN).abs() < f32::EPSILON);
}

#[test]
fn a_ledgers_rows_hang_from_their_head() {
    let work = line("w", Entry::Work(WorkLine::default()));
    let first = call("a", CallState::Done).as_step();
    let next = call("b", CallState::Done).as_step();
    assert!(gap_above(Some(&work), &first).abs() < f32::EPSILON);
    assert!(gap_above(Some(&first), &next).abs() < f32::EPSILON);
}

#[test]
fn words_among_a_ledgers_rows_keep_their_room() {
    let work = line("w", Entry::Work(WorkLine::default()));
    let (a, x, b) = (
        call("a", CallState::Done).as_step(),
        answer("x").as_step(),
        call("b", CallState::Done).as_step(),
    );
    assert!((gap_above(Some(&work), &x) - BETWEEN).abs() < f32::EPSILON);
    assert!((gap_above(Some(&a), &x) - BETWEEN).abs() < f32::EPSILON);
    assert!((gap_above(Some(&x), &b) - BETWEEN).abs() < f32::EPSILON);
}

#[test]
fn sub_agents_started_together_share_a_frame() {
    let card = |stacked| SubAgent {
        asked: "Read the invoices".into(),
        kind: None,
        steps: 3,
        took: None,
        state: CallState::Running,
        open: false,
        stacked,
    };
    let first = line("s1", Entry::SubAgent(card(true)));
    let second = line("s2", Entry::SubAgent(card(false)));
    assert!(gap_above(Some(&first), &second).abs() < f32::EPSILON);
}

#[test]
fn the_working_words_breathe_between_half_and_full() {
    assert!((breath(0.) - 1.).abs() < 1e-6);
    assert!((breath(0.5) - 0.55).abs() < 1e-6);
    assert!((breath(1.) - 1.).abs() < 1e-6);
}

#[test]
fn a_long_prompt_is_cut_at_eight_lines_or_six_hundred_characters() {
    use super::model::{PROMPT_CHARS, PROMPT_LINES, cut_prompt};
    assert_eq!(cut_prompt("short"), None);
    let many = (1..=20)
        .map(|n| n.to_string())
        .collect::<Vec<_>>()
        .join("\n");
    let cut = cut_prompt(&many).unwrap();
    assert_eq!(cut.lines().count(), PROMPT_LINES);
    let long = "word ".repeat(400);
    let cut = cut_prompt(&long).unwrap();
    assert!(cut.chars().count() <= PROMPT_CHARS + 1);
    assert!(cut.ends_with("word…"), "{cut}");
}
