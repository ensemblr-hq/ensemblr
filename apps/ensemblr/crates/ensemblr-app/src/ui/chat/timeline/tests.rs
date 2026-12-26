//! The timeline in a window, with rows of a known height: only the rows in
//! view are drawn, it follows the stream until the user scrolls up, and
//! older pages come in above without moving what is in view (spike 1 of
//! phase 8's step 0, kept as a regression test).

use std::cell::Cell;

use ensemblr_core::timeline::TimelineSeq;
use gpui::base::Root;
use gpui::{
    AnyElement, App, AppContext as _, Bounds, Entity, IntoElement as _, Modifiers, Pixels,
    ScrollDelta, ScrollEvent, Styled as _, TestAppContext, TouchPhase, VisualTestContext, Window,
    div, point, px, size,
};

use ensemblr_client::{SessionChange, TimelinePage};
use ensemblr_core::paths::Places;

use super::TimelineView;
use crate::model::chat::timeline::Row;
use crate::model::workspaces::testing::{project, workspace, workspace_id};
use crate::runtime::{self, Io};
use crate::state::app::AppState;
use crate::state::chat::timeline::tests::{feed, session, text, timeline, view};
use crate::state::chat::timeline::{SessionTimeline, TimelineFeed};
use crate::state::fake_daemon::{FakeDaemon, done, wait_until};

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

fn fixed(_: &Row, _: &Entity<SessionTimeline>, _: &mut Window, _: &mut App) -> AnyElement {
    DRAWN.with(|drawn| drawn.set(drawn.get() + 1));
    div().w_full().h(px(ROW)).into_any_element()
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

/// Turns the wheel by `dy` over the middle of the window: up when positive.
fn wheel(dy: f32, cx: &mut VisualTestContext) {
    cx.simulate_event(ScrollEvent {
        position: point(px(WIDTH / 2.), px(HEIGHT / 2.)),
        delta: ScrollDelta::Pixels(point(px(0.), px(dy))),
        modifiers: Modifiers::default(),
        touch_phase: TouchPhase::Moved,
        ..Default::default()
    });
    draw(cx);
}

fn entries(seqs: std::ops::RangeInclusive<u64>) -> Vec<ensemblr_core::timeline::TimelineEntry> {
    seqs.map(|seq| text(seq, "a")).collect()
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

#[gpui::test]
fn a_code_look_change_measures_the_rows_again_once(cx: &mut TestAppContext) {
    use ensemblr_ui::theme::{self, Density};
    let shown = timeline(cx);
    feed(&shown, view(entries(1..=50), Vec::new(), false), cx);
    cx.update(gpui_component::init);
    cx.update(|cx| theme::init_with(theme::Look::Ensemblr, cx));
    let made = std::rc::Rc::new(std::cell::RefCell::new(None));
    let slot = made.clone();
    let list = shown.read_with(cx, |timeline, _| timeline.list().clone());
    let window = cx.add_window(move |window, cx| {
        let view = cx.new(|cx| TimelineView::new(shown, cx).drawing_rows_with(by_density));
        *slot.borrow_mut() = Some(view.clone());
        Root::new(view, window, cx)
    });
    let cx = &mut VisualTestContext::from_window(window.into(), cx);
    let view = made.borrow().clone().expect("the view");
    cx.simulate_resize(size(px(WIDTH), px(HEIGHT)));
    draw(cx);
    let seen = |cx: &mut VisualTestContext| {
        view.read_with(cx, |view, _| view.built_from.map(|from| from.4.0))
    };
    assert_eq!(seen(cx), Some(theme::code_look().revision));
    let tall = list.max_offset_for_scrollbar().y;

    // Nothing else asks the view to draw: the look change alone must, and
    // the rows take their new height. (This harness lays out the rows it
    // shows either way, so it can't tell the remeasure of rows off screen
    // apart.)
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
    let made = std::rc::Rc::new(std::cell::RefCell::new(None));
    let slot = made.clone();
    let window = cx.add_window(move |window, cx| {
        let view = cx.new(|cx| TimelineView::new(shown, cx).drawing_rows_with(by_density));
        *slot.borrow_mut() = Some(view.clone());
        Root::new(view, window, cx)
    });
    let cx = &mut VisualTestContext::from_window(window.into(), cx);
    let view = made.borrow().clone().expect("the view");
    cx.simulate_resize(size(px(WIDTH), px(HEIGHT)));
    draw(cx);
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
    let made = std::rc::Rc::new(std::cell::RefCell::new(None));
    let slot = made.clone();
    let window = cx.add_window(move |window, cx| {
        let view = cx.new(|cx| TimelineView::new(shown, cx).drawing_rows_with(fixed));
        *slot.borrow_mut() = Some(view.clone());
        Root::new(view, window, cx)
    });
    let view = made.borrow().clone().expect("the timeline view");
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    cx.simulate_resize(size(px(WIDTH), px(HEIGHT)));
    draw(&mut cx);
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

/// A timeline in a window whose Session runs in a live Child worktree at
/// `/work/child` and wrote `/work/child/src/a.rs`, the app connected to a fake
/// daemon that answers everything. Returns the fake, the runtime its client
/// runs on, the view and its window in `cx`.
fn child_write(
    cx: &mut TestAppContext,
) -> (
    FakeDaemon,
    tokio::runtime::Runtime,
    Entity<TimelineView>,
    VisualTestContext,
) {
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
    let fake = FakeDaemon::start(move |request| match request["type"].as_str() {
        Some("subscribe_workspaces") => started.clone(),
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
    let write = ensemblr_core::timeline::TimelineEntry {
        kind: EntryKind::ToolCall {
            call: "call-1".to_owned(),
            tool: "Write".to_owned(),
            input: serde_json::json!({"file_path": "/work/child/src/a.rs", "content": "text"}),
        },
        ..text(1, "")
    };
    feed(
        &shown,
        TimelineFeed::View(Box::new(SessionView {
            summary,
            detail: SessionDetail::default(),
            entries: vec![write],
            live: Vec::new(),
            earlier: false,
        })),
        cx,
    );
    let made = std::rc::Rc::new(std::cell::RefCell::new(None));
    let slot = made.clone();
    let window = cx.add_window(move |window, cx| {
        let view = cx.new(|cx| TimelineView::new(shown, cx).drawing_rows_with(fixed));
        *slot.borrow_mut() = Some(view.clone());
        Root::new(view, window, cx)
    });
    let view = made.borrow().clone().expect("the view");
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    cx.simulate_resize(size(px(WIDTH), px(HEIGHT)));
    draw(&mut cx);
    (fake, runtime, view, cx)
}

#[gpui::test]
fn a_childs_edit_is_listed_as_a_path_of_the_child(cx: &mut TestAppContext) {
    use ensemblr_ui::timeline::{Changes, Entry};

    let (_fake, _runtime, view, cx) = child_write(cx);
    let listed = view.read_with(&cx, |view, _| {
        view.built.lines.iter().find_map(|line| match &line.entry {
            Entry::Changes(Changes::Diff { files, .. }) => Some(
                files
                    .iter()
                    .map(|file| file.path.to_string())
                    .collect::<Vec<_>>(),
            ),
            _ => None,
        })
    });
    assert_eq!(listed, Some(vec!["src/a.rs".to_owned()]));
}

#[gpui::test]
fn a_childs_written_file_is_asked_whether_git_leaves_it_out(cx: &mut TestAppContext) {
    let (fake, _runtime, _view, mut cx) = child_write(cx);
    wait_until(&mut cx, |_| {
        fake.requests("review").iter().any(|request| {
            request["review"] == "ignored_paths"
                && request["paths"] == serde_json::json!(["src/a.rs"])
        })
    });
}
