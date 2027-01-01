//! The rows drawn through the shared timeline in a window: every kind
//! draws, a settled turn's work line opens its ledger on a click, a long
//! prompt is cut with Show more, and a background task's end opens by click
//! and by key.

use std::fmt::Write as _;

use ensemblr_core::harness_activity::{BackgroundKind, BackgroundOutcome, BackgroundOutput};
use ensemblr_core::timeline::{BackgroundPhase, EntryKind, KeptRun, TimelineSeq};
use ensemblr_ui::timeline::{Entry, PROMPT_LINES};
use gpui::base::Root;
use gpui::{
    AppContext as _, Bounds, Entity, KeyUpEvent, Keystroke, Modifiers, Pixels, TestAppContext,
    VisualTestContext, px, size,
};

use super::super::TimelineView;

use crate::model::chat::timeline::Row;
use crate::state::chat::timeline::{LiveView, SessionTimeline};
use crate::ui::snapshots::chat::fixtures;

/// `rows` of a settled Session in a window, drawn; the view and the window.
fn shown(rows: Vec<Row>, cx: &mut TestAppContext) -> (Entity<TimelineView>, VisualTestContext) {
    shown_over(rows, Vec::new(), cx)
}

/// `rows` in a window over the blocks still being written, `live`, drawn; the
/// view and the window. The last turn runs while there are any.
fn shown_over(
    rows: Vec<Row>,
    live: Vec<LiveView>,
    cx: &mut TestAppContext,
) -> (Entity<TimelineView>, VisualTestContext) {
    cx.update(gpui_component::init);
    let timeline = cx.new(|_| {
        SessionTimeline::with_rows(
            fixtures::session(),
            rows,
            live,
            Some(fixtures::idle_detail()),
        )
    });
    let mut made = None;
    let window = cx.add_window(|window, cx| {
        let view = cx.new(|cx| TimelineView::new(timeline, cx));
        made = Some(view.clone());
        Root::new(view, window, cx)
    });
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    cx.simulate_resize(size(px(1200.), px(4000.)));
    draw(&mut cx);
    let view = made.unwrap_or_else(|| panic!("the window made no view"));
    (view, cx)
}

fn draw(cx: &mut VisualTestContext) {
    for _ in 0..2 {
        cx.run_until_parked();
        cx.update(|window, cx| {
            let _drawn = window.draw(cx);
        });
    }
}

/// The entries the view laid out, in a word each.
fn entries(view: &Entity<TimelineView>, cx: &VisualTestContext) -> Vec<&'static str> {
    view.read_with(cx, |view, _| {
        view.built
            .lines
            .iter()
            .map(|line| match &line.entry {
                Entry::Prompt(_) => "prompt",
                Entry::Work(work) if work.open => "work-open",
                Entry::Work(_) => "work",
                _ if line.step => "step",
                _ => "other",
            })
            .collect()
    })
}

#[gpui::test]
fn every_kind_of_row_draws(cx: &mut TestAppContext) {
    let mut rows = fixtures::kinds();
    rows.extend(fixtures::failures());
    rows.extend(fixtures::subagents());
    rows.extend(fixtures::clamped());
    let count = rows.len();
    let (view, cx) = shown(rows, cx);
    view.read_with(&cx, |view, _| {
        assert_eq!(view.built.rows.len(), count, "a range for every row");
        assert!(view.built.lines.len() > count / 2, "most rows draw a line");
    });
}

#[gpui::test]
fn a_click_on_a_settled_turns_work_line_opens_its_ledger(cx: &mut TestAppContext) {
    let rows = vec![
        fixtures::prompt(1, 1, "Fix the band"),
        fixtures::tool_call(
            2,
            1,
            "Read",
            serde_json::json!({"file_path": "a.rs"}),
            &[fixtures::result(3, "ok")],
        ),
        fixtures::text(4, 1, "Done."),
    ];
    let (view, mut cx) = shown(rows, cx);
    assert_eq!(entries(&view, &cx), ["prompt", "work", "other"]);
    let line = cx
        .debug_bounds("work-t1")
        .unwrap_or_else(|| panic!("no work line on screen"));
    cx.simulate_click(line.center(), Modifiers::none());
    draw(&mut cx);
    assert_eq!(
        entries(&view, &cx),
        ["prompt", "work-open", "step", "other"]
    );
}

#[gpui::test]
fn a_long_prompt_is_cut_until_show_more(cx: &mut TestAppContext) {
    let long = (1..=40).fold(String::new(), |mut log, n| {
        let _ = writeln!(log, "line {n} of the log");
        log
    });
    let (view, mut cx) = shown(vec![fixtures::prompt(1, 1, &long)], cx);
    let expanded = |view: &Entity<TimelineView>, cx: &VisualTestContext| {
        view.read_with(cx, |view, _| match &view.built.lines[0].entry {
            Entry::Prompt(prompt) => prompt.expanded,
            other => panic!("not a prompt: {other:?}"),
        })
    };
    assert!(long.lines().count() > PROMPT_LINES);
    assert!(!expanded(&view, &cx), "the long prompt shows whole");
    // Show more toggles the prompt, as its button does.
    let timeline = view.read_with(&cx, |view, _| view.timeline.clone());
    timeline.update(&mut cx, |timeline, cx| timeline.toggle(TimelineSeq(1), cx));
    draw(&mut cx);
    assert!(expanded(&view, &cx), "Show more didn't show the rest");
}

/// The end, as entry `seq`, of a shell command called `name` that printed
/// `output`.
fn shell_end(seq: u64, name: &str, output: &str) -> Row {
    let kept = KeptRun {
        command: Some("just test".to_owned()),
        exit_code: Some(0),
        duration_ms: Some(72_000),
        output: Some(BackgroundOutput {
            text: output.to_owned(),
            total_bytes: output.len() as u64,
            truncated: false,
        }),
    };
    fixtures::alone(fixtures::entry(
        seq,
        1,
        EntryKind::Background {
            id: format!("b{seq}"),
            kind: BackgroundKind::Shell,
            description: name.to_owned(),
            run: None,
            phase: BackgroundPhase::Ended {
                outcome: BackgroundOutcome::Completed,
                summary: String::new(),
                kept: Some(Box::new(kept)),
            },
        },
    ))
}

/// Where the element marked `selector` is, when it is on screen.
fn place(cx: &mut VisualTestContext, selector: &'static str) -> Option<Bounds<Pixels>> {
    cx.debug_bounds(selector)
}

#[gpui::test]
fn a_background_end_opens_and_closes_by_click_and_by_key(cx: &mut TestAppContext) {
    let rows = vec![
        fixtures::prompt(1, 1, "Run the suite"),
        shell_end(2, "Run the suite", "first\n\nlast\n"),
    ];
    let (_view, mut cx) = shown(rows, cx);
    cx.update(|window, cx| {
        window.activate_window();
        ensemblr_ui::focus::bind_keys(cx);
    });
    let line = place(&mut cx, "background-2").unwrap_or_else(|| panic!("no end on screen"));
    assert_eq!(place(&mut cx, "background-detail-2"), None);

    cx.simulate_click(line.center(), Modifiers::none());
    draw(&mut cx);
    assert!(
        place(&mut cx, "background-detail-2").is_some(),
        "a click opens it"
    );
    let line = place(&mut cx, "background-2").unwrap_or_else(|| panic!("no end on screen"));
    cx.simulate_click(line.center(), Modifiers::none());
    draw(&mut cx);
    assert_eq!(place(&mut cx, "background-detail-2"), None, "and closes it");

    let on_the_row = (0..40).any(|_| {
        cx.simulate_keystrokes("tab");
        draw(&mut cx);
        ringed(&mut cx, "background-2")
    });
    assert!(on_the_row, "Tab reaches the row, and its ring shows");
    for (key, open) in [("enter", true), ("space", false)] {
        press(&mut cx, key);
        assert_eq!(
            place(&mut cx, "background-detail-2").is_some(),
            open,
            "{key} toggles it"
        );
    }
}

/// Presses `key` and lets it go, which is when a row takes it for a click.
fn press(cx: &mut VisualTestContext, key: &'static str) {
    cx.simulate_keystrokes(key);
    let keystroke = Keystroke::parse(key).unwrap_or_else(|error| panic!("{key}: {error}"));
    cx.simulate_event(KeyUpEvent { keystroke });
    draw(cx);
}

/// Whether the keyboard's ring is drawn on the element marked `selector`.
fn ringed(cx: &mut VisualTestContext, selector: &'static str) -> bool {
    let target = place(cx, selector);
    place(cx, ensemblr_ui::focus::RING)
        .zip(target)
        .is_some_and(|(ring, target)| target.contains(&ring.center()))
}

#[gpui::test]
fn an_end_lines_up_with_a_tool_call_and_keeps_its_height(cx: &mut TestAppContext) {
    let script = "set -e\njust build\njust test";
    let rows = vec![
        fixtures::prompt(1, 1, "Run the suite"),
        shell_end(2, "Run the suite", ""),
        shell_end(3, script, "one\ntwo\nthree\n"),
        shell_end(4, &"a very long name ".repeat(40), ""),
        fixtures::tool_call(5, 1, "Read", serde_json::json!({"file_path": "a.rs"}), &[]),
    ];
    let writing = cx.update(fixtures::live);
    let (_view, mut cx) = shown_over(rows, writing, cx);
    cx.simulate_resize(size(px(960.), px(900.)));
    draw(&mut cx);
    let tool = place(&mut cx, "tool-5").unwrap_or_else(|| panic!("no tool call on screen"));
    for selector in ["background-2", "background-3", "background-4"] {
        let line = place(&mut cx, selector).unwrap_or_else(|| panic!("no {selector} on screen"));
        assert_eq!(
            (line.left(), line.size),
            (tool.left(), tool.size),
            "{selector}"
        );
    }
}
