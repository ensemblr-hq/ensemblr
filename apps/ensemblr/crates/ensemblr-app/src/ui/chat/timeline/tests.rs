//! The timeline in a window, with rows of a known height: only the rows in
//! view are drawn, it follows the stream until the user scrolls up, and
//! older pages come in above without moving what is in view (spike 1 of
//! phase 8's step 0, kept as a regression test).

use std::cell::Cell;

use ensemblr_core::timeline::TimelineSeq;
use gpui::base::Root;
use gpui::{
    AnyElement, App, AppContext as _, Bounds, Entity, IntoElement as _, LayoutStats, Modifiers,
    Pixels, PlatformInput, ScrollDelta, ScrollEvent, Styled as _, TestAppContext, TouchPhase,
    VisualTestContext, Window, div, point, px, size,
};

use ensemblr_client::{SessionChange, TimelinePage};
use ensemblr_core::paths::Places;

use super::TimelineView;
use crate::model::chat::timeline::Row;
use crate::model::chat::timeline::window::NEAR;
use crate::model::workspaces::testing::{project, workspace, workspace_id};
use crate::runtime::{self, Io};
use crate::state::app::AppState;
use crate::state::chat::timeline::tests::{feed, prompt, session, text, timeline, view};
use crate::state::chat::timeline::{SessionTimeline, TimelineFeed};
use crate::state::fake_daemon::{FakeDaemon, done, wait_until};

mod moves;

thread_local! {
    /// Rows drawn since the test last looked.
    static DRAWN: Cell<usize> = const { Cell::new(0) };
}

/// Every row's height here.
const ROW: f32 = 40.;

/// The window's size.
const WIDTH: f32 = 800.;
const HEIGHT: f32 = 600.;

/// The rows a view of [`HEIGHT`] holds, and those [`OVERDRAW`] lays out
/// past it on one side.
///
/// [`OVERDRAW`]: crate::state::chat::timeline::OVERDRAW
const IN_VIEW: usize = 15;
const OVERDRAWN: usize = 15;

/// The frames of a test's fling, and how far the wheel turns in each: past a
/// row, so every frame changes which rows are in view.
const FLING_FRAMES: u64 = 60;
const FLING_STEP: f32 = ROW * 2.;

fn fixed(_: &Row, _: &Entity<SessionTimeline>, _: &mut Window, _: &mut App) -> AnyElement {
    DRAWN.with(|drawn| drawn.set(drawn.get() + 1));
    div().w_full().h(px(ROW)).into_any_element()
}

/// A row of [`ROW`] for every twentieth entry and nothing for the rest, as
/// settled turns show folded into their work lines.
fn folded(row: &Row, _: &Entity<SessionTimeline>, _: &mut Window, _: &mut App) -> AnyElement {
    let height = match row {
        Row::Entry(entry) if entry.entry.seq.0 % 20 != 0 => 0.,
        _ => ROW,
    };
    div().w_full().h(px(height)).into_any_element()
}

/// A row of [`ROW`], half that under compact Markdown, as a row of
/// Markdown would shrink.
fn by_density(_: &Row, _: &Entity<SessionTimeline>, _: &mut Window, _: &mut App) -> AnyElement {
    let compact = ensemblr_ui::theme::code_look().density == ensemblr_ui::theme::Density::Compact;
    let height = if compact { ROW / 2. } else { ROW };
    div().w_full().h(px(height)).into_any_element()
}

fn draw(cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        let _drawn = window.draw(cx);
    });
}

/// Opens `shown` in a window of [`WIDTH`] by [`HEIGHT`] in `cx`, its rows
/// drawn by `row`, or as the app draws them, and draws it once. Returns the window and the view.
fn open_view(
    shown: Entity<SessionTimeline>,
    row: Option<super::RowFn>,
    cx: &mut TestAppContext,
) -> (VisualTestContext, Entity<TimelineView>) {
    let made = std::rc::Rc::new(std::cell::RefCell::new(None));
    let slot = made.clone();
    let window = cx.add_window(move |window, cx| {
        let view = cx.new(|cx| {
            let view = TimelineView::new(shown, cx);
            match row {
                Some(row) => view.drawing_rows_with(row),
                None => view,
            }
        });
        *slot.borrow_mut() = Some(view.clone());
        Root::new(view, window, cx)
    });
    let view = made.borrow().clone().expect("the view");
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    cx.simulate_resize(size(px(WIDTH), px(HEIGHT)));
    draw(&mut cx);
    (cx, view)
}

/// A window showing `timeline` with rows of [`ROW`].
fn open(timeline: &Entity<SessionTimeline>, cx: &mut TestAppContext) -> VisualTestContext {
    cx.update(gpui_component::init);
    let shown = timeline.clone();
    let window = cx.add_window(|window, cx| {
        let view = cx.new(|cx| TimelineView::new(shown, cx).drawing_rows_with(fixed));
        Root::new(view, window, cx)
    });
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    cx.simulate_resize(size(px(WIDTH), px(HEIGHT)));
    draw(&mut cx);
    cx.run_until_parked();
    draw(&mut cx);
    cx
}

fn bounds(
    timeline: &Entity<SessionTimeline>,
    index: usize,
    cx: &VisualTestContext,
) -> Option<Bounds<Pixels>> {
    timeline.read_with(cx, |timeline, _| timeline.list().bounds_for_item(index))
}

/// Whether the list sits pinned to its end: a bottom-aligned list's top is
/// then past its last row, and it has no row bounds to ask.
fn pinned(timeline: &Entity<SessionTimeline>, cx: &VisualTestContext) -> bool {
    timeline.read_with(cx, |timeline, _| {
        let list = timeline.list();
        list.logical_scroll_top().item_ix == list.item_count()
    })
}

/// The list's first row in view.
fn top(timeline: &Entity<SessionTimeline>, cx: &VisualTestContext) -> usize {
    timeline.read_with(cx, |timeline, _| {
        timeline.list().logical_scroll_top().item_ix
    })
}

/// A turn of the wheel by `dy` over the middle of the window: up when
/// positive.
fn turn(dy: f32) -> ScrollEvent {
    ScrollEvent {
        position: point(px(WIDTH / 2.), px(HEIGHT / 2.)),
        delta: ScrollDelta::Pixels(point(px(0.), px(dy))),
        modifiers: Modifiers::default(),
        touch_phase: TouchPhase::Moved,
        ..Default::default()
    }
}

/// Turns the wheel by `dy` and draws.
fn wheel(dy: f32, cx: &mut VisualTestContext) {
    cx.simulate_event(turn(dy));
    draw(cx);
}

/// Turns the wheel by `dy` as one frame of a fling: draws only if the event
/// didn't, since a second frame with no scroll in it would end the run of
/// scrolled frames gpui-fast moves a layer for.
///
/// Nothing a fling counts may hang on the wall clock, or a busy machine counts
/// otherwise. Motion is reduced, for the bounce and the fade. The turn is a
/// swipe with the fingers down: gpui-fast then holds hover still until they
/// lift, where after any other turn it does so for 100 ms only, and a frame
/// drawn later than that paints its rows again.
fn flung(dy: f32, cx: &mut VisualTestContext) {
    let frames = |cx: &mut VisualTestContext| cx.update(|window, _| window.layout_stats().frames);
    let before = frames(cx);
    cx.update(|window, cx| {
        cx.set_reduce_motion(true);
        let swipe = ScrollEvent {
            touch_phase: TouchPhase::Started,
            ..turn(dy)
        };
        window.dispatch_event(PlatformInput::Scroll(swipe), cx);
    });
    if frames(cx) == before {
        draw(cx);
    }
}

fn entries(seqs: std::ops::RangeInclusive<u64>) -> Vec<ensemblr_core::timeline::TimelineEntry> {
    seqs.map(|seq| text(seq, "a")).collect()
}

/// Scrolls up through the history [`FLING_STEP`] a frame, as a fling does,
/// once the view has left the bottom. Returns what drawing it took.
fn fling(cx: &mut VisualTestContext) -> LayoutStats {
    wheel(HEIGHT, cx);
    cx.update(|window, _| window.reset_layout_stats());
    for _ in 0..FLING_FRAMES {
        flung(FLING_STEP, cx);
    }
    cx.update(|window, _| window.layout_stats())
}

/// How many frames of `stats` drew the list only by moving its layer.
/// gpui-fast counts a frame that painted every row of the layer again as
/// composited too.
fn moved(stats: &LayoutStats) -> u64 {
    stats.layer_frames_composited - stats.layer_frames_repainted
}

/// A conversation of `rows` answers as long and as mixed as real ones: lines,
/// paragraphs, lists, code and tables.
fn conversation(rows: u64) -> TimelineFeed {
    const SENTENCE: &str = "The daemon owns the **behaviour** and the app is a thin client \
                            of it, so a `Session` keeps working while no window is open. ";
    let answers = (1..=rows)
        .map(|seq| {
            let words = match seq % 5 {
                0 => "Some **bold** words, `code` and a [link](https://example.com).".to_owned(),
                1 => SENTENCE.repeat(4),
                2 => format!("{SENTENCE}\n\n- one\n- two with `code`\n- three"),
                3 => format!("{SENTENCE}\n\n```rust\nfn main() {{}}\n```\n\n{SENTENCE}"),
                _ => format!("{SENTENCE}\n\n| Crate | Holds |\n| --- | --- |\n| core | domain |"),
            };
            text(seq, &words)
        })
        .collect();
    view(answers, Vec::new(), false)
}

#[gpui::test]
fn a_fling_moves_the_rows_it_drew_rather_than_painting_them_again(cx: &mut TestAppContext) {
    let shown = timeline(cx);
    feed(&shown, view(entries(1..=500), Vec::new(), false), cx);
    let mut cx = open(&shown, cx);
    let before = top(&shown, &cx);

    let stats = fling(&mut cx);

    assert!(before - top(&shown, &cx) > 20, "the fling crossed rows");
    assert!(
        moved(&stats) > FLING_FRAMES * 9 / 10,
        "{} of {FLING_FRAMES} frames moved the rows",
        moved(&stats)
    );
}

/// Drawing a row asks the timeline for its parsed text, which must not count
/// as a change of the timeline: its view would render every row in view again
/// on each frame. The window has no `Root`, so no text joins a selection, and
/// what the selection costs a fling
/// ([`a_fling_through_a_conversation_moves_what_it_drew`]) stays out of it.
#[gpui::test]
fn a_fling_leaves_the_markdown_rows_it_drew_alone(cx: &mut TestAppContext) {
    let shown = timeline(cx);
    feed(&shown, conversation(400), cx);
    cx.update(gpui_component::init);
    let timeline = shown.clone();
    let window = cx.add_window(|_, cx| TimelineView::new(timeline, cx));
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    cx.simulate_resize(size(px(WIDTH), px(HEIGHT)));
    draw(&mut cx);
    cx.run_until_parked();
    draw(&mut cx);
    let before = top(&shown, &cx);

    let stats = fling(&mut cx);

    assert!(before - top(&shown, &cx) > 5, "the fling crossed rows");
    assert!(
        moved(&stats) > FLING_FRAMES * 9 / 10,
        "{} of {} frames moved the rows",
        moved(&stats),
        stats.frames
    );
    assert!(
        stats.views_built < stats.frames * 10,
        "{} views built in {} frames",
        stats.views_built,
        stats.frames
    );
}

/// Text that can be selected keeps part of a fling's frames from being
/// moved. gpui-base orders the texts of a window by a frame that painted all
/// of them, and when a new one joins while the layer holds others unpainted,
/// it asks for one whole refresh (`finish_registrations`), after which
/// gpui-fast paints the rows in view again.
#[gpui::test]
fn a_fling_through_a_conversation_moves_what_it_drew(cx: &mut TestAppContext) {
    let shown = timeline(cx);
    feed(&shown, conversation(400), cx);
    cx.update(gpui_component::init);
    let (mut cx, _view) = open_view(shown.clone(), None, cx);
    cx.run_until_parked();
    draw(&mut cx);
    let before = top(&shown, &cx);

    let stats = fling(&mut cx);

    assert!(before - top(&shown, &cx) > 5, "the fling crossed rows");
    assert!(
        moved(&stats) > FLING_FRAMES / 4,
        "{} of {} frames moved the rows",
        moved(&stats),
        stats.frames
    );
}

#[gpui::test]
fn only_the_rows_in_view_are_rendered(cx: &mut TestAppContext) {
    let shown = timeline(cx);
    feed(&shown, view(entries(1..=500), Vec::new(), false), cx);
    let mut cx = open(&shown, cx);
    DRAWN.with(|drawn| drawn.set(0));
    // A frame where nothing changed is drawn from the last one and renders
    // no row, so the timeline changes first, as when an entry streams in.
    shown.update(&mut cx, |_, cx| cx.notify());
    draw(&mut cx);
    let drawn = DRAWN.with(Cell::get);
    assert!(drawn > 0, "nothing was drawn");
    assert!(
        drawn <= IN_VIEW + 2 * OVERDRAWN + 2,
        "{drawn} of 500 rows drawn for {IN_VIEW} in view"
    );
}

#[gpui::test]
fn a_fling_asks_for_the_older_page_at_the_same_distance_from_the_top(cx: &mut TestAppContext) {
    let shown = timeline(cx);
    feed(&shown, view(entries(101..=400), Vec::new(), true), cx);
    let mut cx = open(&shown, cx);
    let asked =
        |cx: &VisualTestContext| shown.read_with(cx, |timeline, _| timeline.awaits_older_page());
    for _ in 0..200 {
        if asked(&cx) {
            break;
        }
        flung(FLING_STEP, &mut cx);
    }

    assert!(asked(&cx), "the older page is asked for");
    let top = top(&shown, &cx);
    assert!(
        (NEAR - 4..=NEAR + 1).contains(&top),
        "asked with row {top} at the top"
    );
}

/// Gives `shown` each older page it asks for, 100 entries at a time down from
/// `first`, drawing in between as frames do. Returns how many it asked for
/// before it stopped, `most` at most.
fn give_older_pages(
    shown: &Entity<SessionTimeline>,
    first: u64,
    most: u64,
    cx: &mut VisualTestContext,
) -> u64 {
    for given in 0..most {
        draw(cx);
        cx.run_until_parked();
        if !shown.read_with(cx, |timeline, _| timeline.awaits_older_page()) {
            return given;
        }
        let end = first - 100 * given;
        let page = TimelinePage {
            entries: entries(end - 100..=end - 1),
            more: true,
            more_after: true,
        };
        shown.update(cx, |timeline, cx| {
            timeline.receive(TimelineFeed::Page(page), cx);
        });
    }
    most
}

#[gpui::test]
fn folded_turns_that_leave_the_view_short_bring_older_pages_until_it_is_full(
    cx: &mut TestAppContext,
) {
    let shown = timeline(cx);
    feed(&shown, view(entries(2001..=2160), Vec::new(), true), cx);
    cx.update(gpui_component::init);
    let (mut cx, _view) = open_view(shown.clone(), Some(folded), cx);

    let pages = give_older_pages(&shown, 2001, 10, &mut cx);

    let tall = shown.read_with(&cx, |timeline, _| {
        timeline.list().max_offset_for_scrollbar().y
    });
    assert_eq!(pages, 2, "160 entries draw 8 rows, 360 draw 18, for 15");
    assert!(tall >= px(ROW), "the rows fill the view: {tall} past it");
    assert!(pinned(&shown, &cx), "and it still follows the end");
}

/// Draws `row` as a test of a long folded turn does: entries past 1000 are
/// folded and draw nothing, the ones before are [`ROW`] tall. The timeline,
/// window and app aren't needed.
fn folded_past_1000(
    row: &Row,
    _: &Entity<SessionTimeline>,
    _: &mut Window,
    _: &mut App,
) -> AnyElement {
    let height = match row {
        Row::Entry(entry) if entry.entry.seq.0 > 1000 => 0.,
        _ => ROW,
    };
    div().w_full().h(px(height)).into_any_element()
}

/// A settled turn of more entries than a window holds draws a line or two, so
/// a window kept to its cap would never fill the view: each page would come in
/// and go again.
#[gpui::test]
fn a_folded_turn_longer_than_the_window_still_fills_the_view(cx: &mut TestAppContext) {
    let shown = timeline(cx);
    feed(&shown, view(entries(2001..=2160), Vec::new(), true), cx);
    cx.update(gpui_component::init);
    let (mut cx, _view) = open_view(shown.clone(), Some(folded_past_1000), cx);

    let pages = give_older_pages(&shown, 2001, 20, &mut cx);

    assert_eq!(pages, 11, "ten of the turn, and one before it");
    assert!(pinned(&shown, &cx), "it still follows the end");
}

/// Entries keep coming under a folded turn longer than the window's cap. Were
/// its rows dropped for them, each would leave the view short again and have
/// the same pages read again.
#[gpui::test]
fn entries_under_a_folded_turn_longer_than_the_window_ask_for_no_page_again(
    cx: &mut TestAppContext,
) {
    let shown = timeline(cx);
    feed(&shown, view(entries(2001..=2160), Vec::new(), true), cx);
    cx.update(gpui_component::init);
    let (mut cx, _view) = open_view(shown.clone(), Some(folded_past_1000), cx);
    give_older_pages(&shown, 2001, 20, &mut cx);

    let mut asked = Vec::new();
    for seq in 2161..=2170 {
        let entry = SessionChange::Entry {
            entry: text(seq, "a"),
            completes: None,
        };
        shown.update(&mut cx, |timeline, cx| {
            timeline.receive(TimelineFeed::Changes(vec![entry]), cx);
        });
        draw(&mut cx);
        cx.run_until_parked();
        if shown.read_with(&cx, |timeline, _| timeline.awaits_older_page()) {
            asked.push(seq);
        }
    }

    assert_eq!(asked, Vec::<u64>::new(), "entries that had a page read");
    assert!(pinned(&shown, &cx), "it still follows the end");
}

#[gpui::test]
fn the_rail_marks_the_prompt_at_the_top_while_flinging(cx: &mut TestAppContext) {
    let shown = timeline(cx);
    let every_tenth = (1..=200)
        .map(|seq| match seq % 10 {
            1 => prompt(seq, "Go on."),
            _ => text(seq, "a"),
        })
        .collect();
    feed(&shown, view(every_tenth, Vec::new(), false), cx);
    cx.update(gpui_component::init);
    let (mut cx, view) = open_view(shown.clone(), Some(fixed), cx);
    cx.run_until_parked();
    draw(&mut cx);
    let marked =
        |cx: &mut VisualTestContext| view.read_with(cx, |view, cx| view.rail().read(cx).marked());
    wheel(HEIGHT, &mut cx);
    cx.update(|window, _| window.reset_layout_stats());
    let mut wrong = Vec::new();
    for step in [FLING_STEP, -FLING_STEP / 2.] {
        for _ in 0..FLING_FRAMES / 2 {
            flung(step, &mut cx);
            let row = top(&shown, &cx);
            let mark = marked(&mut cx);
            if mark != Some(row / 10) {
                wrong.push((row, mark));
            }
        }
    }

    assert_eq!(wrong, Vec::new(), "(row at the top, prompt marked)");
    let stats = cx.update(|window, _| window.layout_stats());
    assert!(
        moved(&stats) > FLING_FRAMES * 9 / 10,
        "{} of {} frames moved the rows",
        moved(&stats),
        stats.frames
    );
}

#[gpui::test]
fn the_view_follows_the_stream_until_the_user_scrolls_up(cx: &mut TestAppContext) {
    let shown = timeline(cx);
    feed(&shown, view(entries(1..=50), Vec::new(), false), cx);
    let mut cx = open(&shown, cx);
    let streamed = |seqs: std::ops::RangeInclusive<u64>| {
        TimelineFeed::Changes(
            seqs.map(|seq| SessionChange::Entry {
                entry: text(seq, "a"),
                completes: None,
            })
            .collect(),
        )
    };
    shown.update(&mut cx, |timeline, cx| {
        timeline.receive(streamed(51..=53), cx);
    });
    draw(&mut cx);
    assert!(pinned(&shown, &cx), "pinned to the end");
    assert!(shown.read_with(&cx, |timeline, _| timeline.following()));

    wheel(200., &mut cx);
    assert!(!shown.read_with(&cx, |timeline, _| timeline.following()));
    let anchor = 40;
    let before = bounds(&shown, anchor, &cx).expect("a row in view");
    shown.update(&mut cx, |timeline, cx| {
        timeline.receive(streamed(54..=56), cx);
    });
    draw(&mut cx);
    assert_eq!(
        bounds(&shown, anchor, &cx),
        Some(before),
        "the rows in view stay"
    );
    assert_eq!(shown.read_with(&cx, |timeline, _| timeline.unseen()), 3);

    shown.update(&mut cx, SessionTimeline::jump_to_latest);
    draw(&mut cx);
    assert!(pinned(&shown, &cx));
    assert!(shown.read_with(&cx, |timeline, _| timeline.following()));
    assert_eq!(shown.read_with(&cx, |timeline, _| timeline.unseen()), 0);
}

#[gpui::test]
fn older_pages_arrive_without_moving_the_rows_in_view(cx: &mut TestAppContext) {
    let shown = timeline(cx);
    feed(&shown, view(entries(101..=400), Vec::new(), true), cx);
    let mut cx = open(&shown, cx);
    // Up a few rows a turn, as a wheel does: the list measures a row as it
    // comes into view, and counts one it hasn't drawn as 0 px.
    for _ in 0..200 {
        if top(&shown, &cx) <= 12 {
            break;
        }
        wheel(ROW * 4., &mut cx);
    }
    let top = top(&shown, &cx);
    assert!(top > 1 && top <= 12, "near the top: {top}");
    let anchor = top + 2;
    let seq = shown.read_with(&cx, |timeline, _| match &timeline.rows()[anchor] {
        Row::Entry(entry) => entry.entry.seq,
        other => panic!("not an entry: {other:?}"),
    });
    let before = bounds(&shown, anchor, &cx).expect("a row in view");

    let page = TimelinePage {
        entries: entries(1..=100),
        more: false,
        more_after: true,
    };
    shown.update(&mut cx, |timeline, cx| {
        timeline.receive(TimelineFeed::Page(page), cx);
    });
    draw(&mut cx);
    let moved = shown.read_with(&cx, |timeline, _| {
        timeline
            .rows()
            .iter()
            .position(|row| matches!(row, Row::Entry(entry) if entry.entry.seq == seq))
    });
    let moved = moved.expect("the row is still there");
    assert_eq!(moved, anchor + 99, "100 rows above it, and no loading row");
    assert_eq!(bounds(&shown, moved, &cx), Some(before));
    assert_eq!(
        TimelineSeq(1),
        shown.read_with(&cx, |timeline, _| match &timeline.rows()[0] {
            Row::Entry(entry) => entry.entry.seq,
            _ => TimelineSeq(0),
        })
    );
}

#[gpui::test]
fn the_wheel_comes_back_to_the_same_end_as_jump_to_latest(cx: &mut TestAppContext) {
    let shown = timeline(cx);
    feed(&shown, view(entries(1..=50), Vec::new(), false), cx);
    let mut cx = open(&shown, cx);
    let following =
        |cx: &VisualTestContext| shown.read_with(cx, |timeline, _| timeline.following());

    // Back down in small trackpad steps, well past the end, and in one
    // long flick.
    for steps in [vec![-37.; 40], vec![-5000.]] {
        wheel(600., &mut cx);
        assert!(!following(&cx), "the wheel left the end");
        for dy in steps {
            wheel(dy, &mut cx);
        }
        assert!(pinned(&shown, &cx), "the wheel came to the end");
        assert!(following(&cx), "and Jump to latest went");
    }

    // Pinned there, what streams in next keeps it there.
    shown.update(&mut cx, |timeline, cx| {
        timeline.receive(
            TimelineFeed::Changes(vec![SessionChange::Entry {
                entry: text(51, "a"),
                completes: None,
            }]),
            cx,
        );
    });
    draw(&mut cx);
    assert!(pinned(&shown, &cx));
    assert!(following(&cx));
}

#[gpui::test]
fn the_wheel_stops_short_of_the_end_of_a_window_without_the_newest_entries(
    cx: &mut TestAppContext,
) {
    let shown = timeline(cx);
    feed(&shown, view(entries(301..=400), Vec::new(), true), cx);
    let mut cx = open(&shown, cx);
    // The rail jumps to the first prompt: the window starts over there,
    // its rows not yet measured, and asks for the page below.
    shown.update(&mut cx, |timeline, cx| timeline.open_at(TimelineSeq(1), cx));
    let page = TimelinePage {
        entries: entries(1..=40),
        more: false,
        more_after: true,
    };
    shown.update(&mut cx, |timeline, cx| {
        timeline.receive(TimelineFeed::Page(page), cx);
    });
    draw(&mut cx);
    assert_eq!(top(&shown, &cx), 0);

    // One long flick down, past every row the list measured.
    wheel(-5000., &mut cx);
    assert!(!pinned(&shown, &cx), "no jump to the window's last row");
    let at = top(&shown, &cx);
    assert!(at > 0, "it moved");
    let before = bounds(&shown, at + 1, &cx).expect("a row in view");

    let page = TimelinePage {
        entries: entries(41..=140),
        more: false,
        more_after: true,
    };
    shown.update(&mut cx, |timeline, cx| {
        timeline.receive(TimelineFeed::Page(page), cx);
    });
    draw(&mut cx);
    assert_eq!(top(&shown, &cx), at, "the page came in below the view");
    assert_eq!(bounds(&shown, at + 1, &cx), Some(before));
}

#[gpui::test]
fn a_page_below_a_short_window_comes_in_under_its_rows(cx: &mut TestAppContext) {
    let shown = timeline(cx);
    feed(&shown, view(entries(301..=400), Vec::new(), true), cx);
    let mut cx = open(&shown, cx);
    // Ten rows don't fill the view, so the list pins itself to their end
    // as it lays them out: no wheel turned.
    shown.update(&mut cx, |timeline, cx| timeline.open_at(TimelineSeq(1), cx));
    let page = TimelinePage {
        entries: entries(1..=10),
        more: false,
        more_after: true,
    };
    shown.update(&mut cx, |timeline, cx| {
        timeline.receive(TimelineFeed::Page(page), cx);
    });
    draw(&mut cx);

    let page = TimelinePage {
        entries: entries(11..=110),
        more: false,
        more_after: true,
    };
    shown.update(&mut cx, |timeline, cx| {
        timeline.receive(TimelineFeed::Page(page), cx);
    });
    draw(&mut cx);
    assert!(
        !pinned(&shown, &cx),
        "it didn't ride down to the page's end"
    );
    assert_eq!(top(&shown, &cx), 0, "the first row stays at the top");
}

#[gpui::test]
fn an_older_page_that_lands_after_a_flick_to_the_end_keeps_the_end(cx: &mut TestAppContext) {
    let shown = timeline(cx);
    feed(&shown, view(entries(101..=700), Vec::new(), true), cx);
    let mut cx = open(&shown, cx);
    // Up near the top, where the page above is asked for.
    for _ in 0..400 {
        if top(&shown, &cx) <= 12 {
            break;
        }
        wheel(ROW * 4., &mut cx);
    }
    // Back to the end in one flick before it lands: the scroll handler
    // still says the rows near the top are in view.
    wheel(-1_000_000., &mut cx);
    assert!(pinned(&shown, &cx));
    assert!(shown.read_with(&cx, |timeline, _| timeline.following()));

    let page = TimelinePage {
        entries: entries(1..=100),
        more: false,
        more_after: true,
    };
    shown.update(&mut cx, |timeline, cx| {
        timeline.receive(TimelineFeed::Page(page), cx);
    });
    draw(&mut cx);
    let last = shown.read_with(&cx, |timeline, _| match timeline.rows().last() {
        Some(Row::Entry(entry)) => entry.entry.seq,
        _ => TimelineSeq(0),
    });
    assert_eq!(last, TimelineSeq(700), "the rows at the end stay");
    assert!(pinned(&shown, &cx));
    assert!(shown.read_with(&cx, |timeline, _| timeline.following()));
    assert_eq!(
        shown.read_with(&cx, |timeline, _| timeline.rows().len()),
        crate::model::chat::timeline::window::CAP + 1,
        "the page far above the view went again: its rows and the loading row"
    );
}

/// Nothing else asks the view to draw: the look change alone must, and the rows
/// take their new height. This harness lays out the rows it shows either way, so
/// it can't tell the remeasure of rows off screen apart.
#[gpui::test]
fn a_code_look_change_measures_the_rows_again_once(cx: &mut TestAppContext) {
    use ensemblr_ui::theme::{self, Density};
    let shown = timeline(cx);
    feed(&shown, view(entries(1..=50), Vec::new(), false), cx);
    cx.update(gpui_component::init);
    cx.update(|cx| theme::init_with(theme::Look::Ensemblr, cx));
    let list = shown.read_with(cx, |timeline, _| timeline.list().clone());
    let (mut cx, view) = open_view(shown, Some(by_density), cx);
    let cx = &mut cx;
    let seen = |cx: &mut VisualTestContext| {
        view.read_with(cx, |view, _| view.built_from.map(|from| from.4.0))
    };
    assert_eq!(seen(cx), Some(theme::code_look().revision));
    let tall = list.max_offset_for_scrollbar().y;

    cx.update(|_, cx| theme::set_density(Density::Compact, cx));
    draw(cx);
    let revision = theme::code_look().revision;
    assert_ne!(revision, 0, "the density change bumped the revision");
    assert_eq!(
        seen(cx),
        Some(revision),
        "the rows were laid out for the new look"
    );
    let short = list.max_offset_for_scrollbar().y;
    assert!(
        short < tall,
        "the rows took their compact height: {tall:?} then {short:?}"
    );
}

#[gpui::test]
fn a_language_change_lays_the_lines_out_again(cx: &mut TestAppContext) {
    let shown = timeline(cx);
    feed(&shown, view(entries(1..=5), Vec::new(), false), cx);
    cx.update(gpui_component::init);
    cx.update(|cx| ensemblr_ui::theme::init_with(ensemblr_ui::theme::Look::Ensemblr, cx));
    let (mut cx, view) = open_view(shown, Some(by_density), cx);
    let cx = &mut cx;
    let epoch = |cx: &mut VisualTestContext| {
        view.read_with(cx, |view, _| view.built_from.map(|from| from.4.1))
    };
    assert_eq!(epoch(cx), Some(0));

    cx.update(|_, cx| ensemblr_ui::language::changed(cx));
    draw(cx);
    assert_eq!(
        epoch(cx),
        Some(1),
        "the lines were built for the new language"
    );
}

/// The number of changed files in the expanded changes fixture.
const FILES: u16 = 9;

/// Opens a timeline with expanded changes in `cx`, returning its state, view and window.
fn expanded_changes(
    cx: &mut TestAppContext,
) -> (
    Entity<SessionTimeline>,
    Entity<TimelineView>,
    VisualTestContext,
) {
    use ensemblr_core::timeline::EntryKind;

    let shown = timeline(cx);
    let edits = entries(1..=u64::from(FILES)).into_iter().map(|entry| {
        ensemblr_core::timeline::TimelineEntry {
            kind: EntryKind::ToolCall {
                call: format!("call-{}", entry.seq.0),
                tool: "Write".to_owned(),
                input: serde_json::json!({
                    "file_path": format!("src/file-{}.rs", entry.seq.0),
                    "content": "text"
                }),
            },
            ..entry
        }
    });
    feed(
        &shown,
        view(
            edits.chain(entries(u64::from(FILES) + 1..=50)).collect(),
            Vec::new(),
            false,
        ),
        cx,
    );
    shown.update(cx, |timeline, cx| timeline.toggle_changes(1, cx));

    cx.update(gpui_component::init);
    let state = shown.clone();
    let (mut cx, view) = open_view(shown, Some(fixed), cx);
    cx.run_until_parked();
    draw(&mut cx);
    (state, view, cx)
}

/// Presses Show fewer on the expanded changes in `view` through its window `cx`.
fn press_show_fewer(view: &Entity<TimelineView>, cx: &mut VisualTestContext) {
    use ensemblr_ui::timeline::actions::FilesPress;

    cx.update(|window, cx| {
        let view = view.read(cx);
        let line =
            view.built
                .lines
                .iter()
                .find(|line| {
                    matches!(
                        line.entry,
                        ensemblr_ui::timeline::Entry::Changes(
                            ensemblr_ui::timeline::Changes::Diff { all: true, .. }
                        )
                    )
                })
                .expect("expanded diff summary");
        let files = view.column.actions.files.clone().expect("files action");
        let id = line.id.clone();
        files(&id, FilesPress::End, window, cx);
    });
}

/// Show fewer brings the head back to the pointer when the reader has scrolled up.
#[gpui::test]
fn show_fewer_lifts_the_head_to_the_pointer(cx: &mut TestAppContext) {
    let (state, view, mut cx) = expanded_changes(cx);
    let list = state.read_with(&cx, |timeline, _| timeline.list().clone());
    wheel(ROW * 4., &mut cx);
    assert!(!state.read_with(&cx, |timeline, _| timeline.following()));
    let before = list.logical_scroll_top();

    press_show_fewer(&view, &mut cx);

    let after = list.logical_scroll_top();
    let rows = u16::try_from(before.item_ix - after.item_ix).expect("rows scrolled up");
    let saved = px(f32::from(rows) * ROW) + before.offset_in_item - after.offset_in_item;
    assert_eq!(
        saved,
        ensemblr_ui::timeline::fold_lift(usize::from(FILES)),
        "anchor moved from {before:?} to {after:?}"
    );
}

/// Show fewer folds the newest Turn while the timeline stays pinned and following.
#[gpui::test]
fn show_fewer_leaves_a_followed_timeline_following(cx: &mut TestAppContext) {
    let (state, view, mut cx) = expanded_changes(cx);
    assert!(pinned(&state, &cx));
    assert!(state.read_with(&cx, |timeline, _| timeline.following()));

    press_show_fewer(&view, &mut cx);
    draw(&mut cx);

    assert!(pinned(&state, &cx));
    state.read_with(&cx, |timeline, _| {
        assert!(timeline.following());
        assert!(timeline.shown_changes().is_empty());
    });
}

/// A timeline in a window whose Session runs in a Child worktree, and what its
/// answers need kept alive.
struct ChildTimeline {
    fake: FakeDaemon,
    _runtime: tokio::runtime::Runtime,
    _app: Entity<AppState>,
    view: Entity<TimelineView>,
    cx: VisualTestContext,
}

/// A timeline in a window of `cx` whose Session runs in a live Child worktree
/// at `/work/child` and wrote the files of `written`, the app connected to a
/// fake daemon that answers everything, and that git leaves out what lies under
/// `generated/` and `.context/`.
fn child_write(written: &[&str], cx: &mut TestAppContext) -> ChildTimeline {
    use ensemblr_client::WorktreeSummary;
    use ensemblr_client::{SessionDetail, SessionState, SessionSummary, SessionView};
    use ensemblr_core::timeline::EntryKind;
    use ensemblr_core::{BranchName, HarnessId, WorktreeId, WorktreeName, WorktreeState};

    FakeDaemon::allow(cx);
    cx.update(gpui_component::init);
    cx.update(ensemblr_ui::theme::init);
    let child = WorktreeSummary {
        id: WorktreeId::from_uuid(uuid::Uuid::from_u128(7)),
        name: WorktreeName::new("parser").expect("a name"),
        branch: BranchName::new("you/alpha--parser").expect("a branch"),
        state: WorktreeState::Live,
        ahead: None,
        behind: None,
        dirty: None,
        sessions: 1,
        working: 0,
        path: Some("/work/child".into()),
    };
    let mut parent = workspace(1, 1, "Review the diff");
    parent.children = vec![child.clone()];
    let mut summary = SessionSummary::new(
        session(),
        workspace_id(1),
        HarnessId::ClaudeCode,
        None,
        SessionState::Idle,
    );
    summary.worktree = Some(child.id);
    let started = serde_json::json!({"ok": {
        "type": "workspaces_subscribed",
        "projects": [serde_json::to_value(project(1, "ensemblr")).expect("a project")],
        "workspaces": [serde_json::to_value(&parent).expect("a workspace")],
        "sessions": [serde_json::to_value(&summary).expect("a session")],
        "harnesses": [],
    }});
    let left_out = |path: &&serde_json::Value| {
        let path = path.as_str().unwrap_or_default();
        path.starts_with("generated/") || path.starts_with(".context/")
    };
    let fake = FakeDaemon::start(move |request| match request["type"].as_str() {
        Some("subscribe_workspaces") => started.clone(),
        _ if request["review"] == "ignored_paths" => {
            let paths = request["paths"].as_array().expect("paths");
            let ignored: Vec<_> = paths.iter().filter(left_out).collect();
            serde_json::json!({"ok": {"type": "review", "review": "ignored", "paths": ignored}})
        }
        _ => done(),
    });
    let runtime = runtime::start().expect("a runtime");
    let io = Io::new(runtime.handle().clone());
    let dir = std::env::temp_dir().join("ensemblr-app-test-child-timeline");
    let places = Places {
        root: dir.join("root"),
        config_dir: dir.join("config"),
        data_dir: dir.join("data"),
        socket: fake.socket().to_path_buf(),
    };
    let app = cx.new(|cx| AppState::connect(&io, places, cx));
    wait_until(cx, |cx| {
        app.read_with(cx, |app, _| !app.store().sessions.is_empty())
    });
    cx.update(|cx| crate::ui::chat::timeline::row::reach(&app, cx));
    let shown = timeline(cx);
    let writes = (1..)
        .zip(written)
        .map(|(seq, file)| ensemblr_core::timeline::TimelineEntry {
            kind: EntryKind::ToolCall {
                call: format!("call-{seq}"),
                tool: "Write".to_owned(),
                input: serde_json::json!({"file_path": file, "content": "text"}),
            },
            ..text(seq, "")
        })
        .collect();
    feed(
        &shown,
        TimelineFeed::View(Box::new(SessionView {
            summary,
            detail: SessionDetail::default(),
            entries: writes,
            live: Vec::new(),
            earlier: false,
        })),
        cx,
    );
    let (cx, view) = open_view(shown, Some(fixed), cx);
    ChildTimeline {
        fake,
        _runtime: runtime,
        _app: app,
        view,
        cx,
    }
}

/// The files `view`'s diff summary lists, read in `cx`, if it has one.
fn summary_files(view: &Entity<TimelineView>, cx: &TestAppContext) -> Option<Vec<String>> {
    use ensemblr_ui::timeline::{Changes, Entry};

    view.read_with(cx, |view, _| {
        view.built.lines.iter().find_map(|line| match &line.entry {
            Entry::Changes(Changes::Diff { files, .. }) => Some(
                files
                    .iter()
                    .map(|file| file.path.to_string())
                    .collect::<Vec<_>>(),
            ),
            _ => None,
        })
    })
}

#[gpui::test]
fn a_childs_edit_is_listed_as_a_path_of_the_child(cx: &mut TestAppContext) {
    let child = child_write(&["/work/child/src/a.rs"], cx);
    assert_eq!(
        summary_files(&child.view, &child.cx),
        Some(vec!["src/a.rs".to_owned()])
    );
}

#[gpui::test]
fn a_childs_ignored_files_leave_the_summary_by_its_own_worktrees_rules(cx: &mut TestAppContext) {
    let written = [
        "/work/child/src/a.rs",
        "/work/child/generated/a.rs",
        "/work/child/.context/plan.md",
    ];
    let mut child = child_write(&written, cx);
    let (fake, view, cx) = (&child.fake, &child.view, &mut child.cx);
    let asked = |worktree: serde_json::Value| {
        fake.requests("review")
            .into_iter()
            .filter(|request| request["review"] == "ignored_paths")
            .find(|request| request["worktree"] == worktree)
            .map(|request| request["paths"].clone())
    };

    wait_until(cx, |cx| {
        let answers = view.read_with(cx, |view, _| view.ignored.revision);
        answers == 2
    });
    view.update(cx, TimelineView::refresh);

    assert_eq!(summary_files(view, cx), Some(vec!["src/a.rs".to_owned()]));

    let id = serde_json::json!(uuid::Uuid::from_u128(7));
    assert_eq!(
        asked(id),
        Some(serde_json::json!(["generated/a.rs", "src/a.rs"]))
    );
    assert_eq!(
        asked(serde_json::Value::Null),
        Some(serde_json::json!([".context/plan.md"])),
        "a link to the Workspace's"
    );
}
