//! The rows drawn through the shared timeline in a window: every kind
//! draws, a settled turn's work line opens its ledger on a click, and a
//! long prompt is cut with Show more.

use std::fmt::Write as _;

use ensemblr_core::timeline::TimelineSeq;
use ensemblr_ui::timeline::{Entry, PROMPT_LINES};
use gpui::base::Root;
use gpui::{AppContext as _, Entity, Modifiers, TestAppContext, VisualTestContext, px, size};

use super::super::TimelineView;
use crate::model::chat::timeline::Row;
use crate::state::chat::timeline::SessionTimeline;
use crate::ui::snapshots::chat::fixtures;

/// `rows` in a window, drawn; the view and the window.
fn shown(rows: Vec<Row>, cx: &mut TestAppContext) -> (Entity<TimelineView>, VisualTestContext) {
    cx.update(gpui_component::init);
    let timeline = cx.new(|_| {
        SessionTimeline::with_rows(
            fixtures::session(),
            rows,
            Vec::new(),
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
