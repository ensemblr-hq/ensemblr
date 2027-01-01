//! The shown tab's tools, floating over its content on the island
//! (ADR 0333): where it sits at each width, what it covers, what a click and
//! the keyboard reach, and what a new width leaves in place.

use ensemblr_client::{SessionState, WorkspacesEvent};
use ensemblr_core::review::{ChangeStatus, DiffSource};
use ensemblr_core::{WorktreeId, WorktreeState};
use ensemblr_ui::focus::TabStops as _;
use ensemblr_ui::probe;
use ensemblr_ui::tab_strip::STRIP_HEIGHT;
use ensemblr_ui::test_support::draw;
use gpui::{
    App, AppContext as _, Bounds, Context, Entity, FocusHandle, InteractiveElement as _,
    IntoElement, ParentElement as _, Pixels, Point, Render, Styled as _, TestAppContext,
    VisualTestContext, Window, div, point, px,
};

use super::RightPanel;
use crate::model::layout::RIGHT_MAX;
use crate::model::review::PanelTab;
use crate::model::review::changes::{Grouping, testing};
use crate::model::workspaces::testing::{child_worktree, project, workspace, workspace_id};
use crate::state::app::Feed;
use crate::state::review::ReviewState;
use crate::ui::chat::view::ChatTabsView;
use crate::ui::chat::view::tests::session;
use crate::ui::review::fixtures;
use crate::ui::review::list_keys::tests::{
    Seen, click, enter, paths, press, ring_on, row, thirty_files, wheel,
};
use crate::ui::review::list_keys::tree_tests::open_menu_bounds;
use crate::ui::review::tests::{offline, opened};

/// The narrowest panel.
const NARROW: f32 = 320.;

/// A panel wider than the island grows.
const WIDE: f32 = 700.;

/// How tall the panel is: about eight rows.
const HEIGHT: f32 = 300.;

/// How many files the Changes list holds: more than the panel shows.
const FILES: usize = 40;

/// The island's probe, which measures inside its 1 px edges.
const TOOLS: &str = "panel-tools-floating";

/// The panel in a box of its own size.
struct Host {
    panel: Entity<RightPanel>,
    width: f32,
    focus: FocusHandle,
}

impl Render for Host {
    /// The panel, as wide as it was told it is.
    fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
        div()
            .size_full()
            .tab_stops()
            .track_focus(&self.focus)
            .child(
                div()
                    .w(px(self.width))
                    .h(px(HEIGHT))
                    .child(self.panel.clone()),
            )
    }
}

/// The host, the review it shows and the previews it opens, in its window.
type Shown<'a> = (
    Entity<Host>,
    Entity<ReviewState>,
    Seen,
    &'a mut VisualTestContext,
);

/// Tells `review`'s app of `sessions`.
fn give_sessions(
    review: &Entity<ReviewState>,
    sessions: Vec<ensemblr_client::SessionSummary>,
    cx: &mut VisualTestContext,
) {
    let app = review.read_with(cx, |review, _| review.app().clone());
    app.update(cx, |app, cx| {
        app.receive(Feed::Event(WorkspacesEvent::SessionsChanged(sessions)), cx);
    });
}

/// A window with the panel on `tab`, [`NARROW`], over [`FILES`] changed files
/// and thirty files in the tree.
fn shown(tab: PanelTab, cx: &mut TestAppContext) -> Shown<'_> {
    cx.update(gpui_component::init);
    cx.update(ensemblr_ui::focus::bind_keys);
    let (app, review) = offline(cx);
    review.update(cx, |review, cx| {
        let files = (0..FILES)
            .map(|n| testing::file(&format!("src/f{n:02}.rs"), ChangeStatus::Modified, 4, 2))
            .collect();
        review.receive_changes(testing::list(files, &[]), cx);
        for listing in thirty_files() {
            review.receive_listing(workspace_id(1), listing, 0, cx);
        }
        review.update_view(workspace_id(1), |view| view.tab = tab, cx);
    });
    let seen = opened(&review, cx);
    let state = review.clone();
    let mut made = None;
    let (_, cx) = cx.add_window_view(|window, cx| {
        let layout = state.read(cx).layout().unwrap().clone();
        let chat = cx.new(|cx| ChatTabsView::new(app, &layout, cx));
        let panel = cx.new(|cx| RightPanel::new(state, chat, cx));
        let host = cx.new(|cx| Host {
            panel,
            width: NARROW,
            focus: cx.focus_handle(),
        });
        made = Some(host.clone());
        gpui::base::Root::new(host, window, cx)
    });
    cx.update(|window, _| window.activate_window());
    draw(cx);
    (made.expect("the window built its host"), review, seen, cx)
}

/// Draws every element again, so each probe holds where its element is now:
/// a frame that only moved or kept a row doesn't probe it.
fn redraw(cx: &mut VisualTestContext) {
    probe::clear();
    cx.update(|window, _| window.refresh());
    draw(cx);
}

/// Turns the wheel by `dy` over `at`, and draws every row where it is now.
fn scroll(at: Point<Pixels>, dy: f32, cx: &mut VisualTestContext) {
    wheel(at, dy, cx);
    redraw(cx);
}

/// Gives the panel `width`, as a drag of its edge does.
fn give(host: &Entity<Host>, width: f32, cx: &mut App) {
    host.update(cx, |host, cx| {
        host.width = width;
        host.panel.update(cx, |panel, cx| panel.resized(width, cx));
        cx.notify();
    });
}

/// Gives the panel `width` and draws every element where it is then.
fn resize(host: &Entity<Host>, width: f32, cx: &mut VisualTestContext) {
    cx.update(|_, cx| give(host, width, cx));
    redraw(cx);
}

/// The changed file whose row runs under `tools` at their middle.
fn row_under(tools: Bounds<Pixels>) -> String {
    (0..FILES)
        .map(|n| format!("f{n:02}.rs"))
        .find(|name| {
            probe::bounds(&format!("change-{name}"))
                .is_some_and(|row| row.top() <= tools.center().y && tools.center().y < row.bottom())
        })
        .expect("a row runs under the tools")
}

/// Whether the rows' top edge at rest, `first`'s, is below the floating
/// tools.
fn clear_of_tools(first: &str) -> bool {
    row(first).top() >= row(TOOLS).bottom()
}

#[gpui::test]
fn the_island_takes_the_clicks_of_the_rows_it_hides(cx: &mut TestAppContext) {
    let (_, review, seen, cx) = shown(PanelTab::Changes, cx);
    let tools = row(TOOLS);
    scroll(point(px(40.), px(200.)), -250., cx);
    let under = row_under(tools);

    click("changes-grouping", cx);
    let grouping = review.read_with(cx, |review, _| review.view().grouping);
    assert_eq!(grouping, Grouping::Folders, "the tool took the click");
    assert_eq!(paths(&seen), [] as [String; 0], "the row beneath did not");

    click("changes-grouping", cx);
    let beside = point(tools.left() / 2., tools.center().y);
    assert!(row(&format!("change-{under}")).contains(&beside));
    cx.simulate_click(beside, gpui::Modifiers::none());
    draw(cx);
    assert_eq!(paths(&seen), [] as [String; 0], "nor beside the island");
}

#[gpui::test]
fn the_wheel_over_the_floating_tools_scrolls_the_rows_under_them(cx: &mut TestAppContext) {
    let (_, _, _, cx) = shown(PanelTab::Changes, cx);
    let before = row("change-f05.rs").top();
    scroll(row(TOOLS).center(), -56., cx);
    let moved = before - row("change-f05.rs").top();
    assert!((moved - px(56.)).abs() < px(1.), "the rows moved {moved:?}");
}

#[gpui::test]
fn the_arrows_never_leave_a_changed_file_under_the_tools(cx: &mut TestAppContext) {
    let (_, _, seen, cx) = shown(PanelTab::Changes, cx);
    assert!(clear_of_tools("change-f00.rs"));
    click("change-f00.rs", cx);
    for key in ["down", "up"] {
        for _ in 1..FILES {
            probe::clear();
            press(key, cx);
            let landed = paths(&seen).pop().expect("the step opened a file");
            let landed = format!("change-{}", landed.trim_start_matches("src/"));
            assert!(ring_on(&landed, cx), "{key} drew {landed}");
            assert!(clear_of_tools(&landed), "{key} left {landed} under them");
        }
    }
}

#[gpui::test]
fn the_arrows_never_leave_a_file_of_the_tree_under_the_tools(cx: &mut TestAppContext) {
    let (_, _, seen, cx) = shown(PanelTab::AllFiles, cx);
    assert!(clear_of_tools("file-a"));
    click("file-f00.rs", cx);
    for key in ["down", "up"] {
        for _ in 1..30 {
            probe::clear();
            press(key, cx);
            let landed = format!("file-{}", paths(&seen).pop().expect("a file opened"));
            assert!(ring_on(&landed, cx), "{key} drew {landed}");
            assert!(clear_of_tools(&landed), "{key} left {landed} under them");
        }
    }
}

#[gpui::test]
fn shift_f10_below_floating_tools_opens_the_menu_at_the_row(cx: &mut TestAppContext) {
    let (_, _, _, cx) = shown(PanelTab::Changes, cx);
    click("change-f02.rs", cx);
    probe::clear();
    press("shift-f10", cx);
    let menu = open_menu_bounds().expect("the menu opened");
    let below = row("change-f02.rs").bottom_left();
    assert!(
        (menu.origin.x - below.x).abs() < px(1.) && (menu.origin.y - below.y).abs() < px(1.),
        "{menu:?} against {below:?}"
    );
}

#[gpui::test]
fn tab_goes_from_the_tabs_to_the_floating_tools_to_the_rows(cx: &mut TestAppContext) {
    let (_, review, _, cx) = shown(PanelTab::Changes, cx);
    let grouping =
        |cx: &mut VisualTestContext| review.read_with(cx, |review, _| review.view().grouping);
    click("change-f00.rs", cx);
    press("shift-tab", cx);
    enter(cx);
    assert_eq!(grouping(cx), Grouping::Folders, "the last tool");

    press("shift-tab shift-tab", cx);
    enter(cx);
    let tab = review.read_with(cx, |review, _| review.view().tab);
    assert_eq!(tab, PanelTab::Checks, "the last tab is before the tools");
}

#[gpui::test]
fn the_island_spans_a_narrow_panel_and_is_capped_and_centred_in_a_wide_one(
    cx: &mut TestAppContext,
) {
    let (host, review, _, cx) = shown(PanelTab::Changes, cx);
    give_sessions(&review, vec![session(1, SessionState::Idle, 0)], cx);
    let widths = [
        (NARROW, 302.),
        (560., 542.),
        (561., 542.),
        (WIDE, 542.),
        (RIGHT_MAX, 542.),
    ];
    for (width, island) in widths {
        resize(&host, width, cx);
        let mut first = None;
        for tab in PanelTab::ALL {
            review.update(cx, |review, cx| {
                review.update_view(workspace_id(1), |view| view.tab = tab, cx);
            });
            redraw(cx);
            let tools = row(TOOLS);
            assert_eq!(tools.size.width, px(island), "{tab:?} at {width}");
            let right = px(width) - tools.right();
            assert!((tools.left() - right).abs() <= px(1.), "{tab:?} at {width}");
            assert_eq!(*first.get_or_insert(tools), tools, "{tab:?} at {width}");
        }
    }
}

#[gpui::test]
fn a_drag_across_widths_keeps_the_rows_place_and_scroll(cx: &mut TestAppContext) {
    let (host, _, _, cx) = shown(PanelTab::Changes, cx);
    scroll(point(px(40.), px(200.)), -140., cx);
    let there = row("change-f08.rs").top();
    for width in [WIDE, RIGHT_MAX, NARROW] {
        resize(&host, width, cx);
        assert_eq!(row("change-f08.rs").top(), there, "{width}");
    }
}

#[gpui::test]
fn the_first_frame_at_a_new_width_has_the_island_and_the_rows_in_place(cx: &mut TestAppContext) {
    let (host, _, _, cx) = shown(PanelTab::Changes, cx);
    for width in [WIDE, NARROW, WIDE] {
        probe::clear();
        let (tools, first) = cx.update(|window, cx| {
            give(&host, width, cx);
            let _drawn = window.draw(cx);
            (probe::bounds(TOOLS), probe::bounds("change-f00.rs"))
        });
        let tools = tools.expect("the island drew in that frame");
        let first = first.expect("the first row drew in that frame").top();
        assert_eq!(tools.size.width, px((width - 18.).min(542.)), "{width}");
        assert!(first >= tools.bottom(), "{first:?} is under {tools:?}");
    }
}

#[gpui::test]
fn a_workspace_with_no_agent_has_no_island_until_the_first(cx: &mut TestAppContext) {
    let (_, review, _, cx) = shown(PanelTab::Agents, cx);
    assert!(probe::bounds(TOOLS).is_none());
    let line = row("agents-empty").top();
    assert!(line < px(STRIP_HEIGHT + 2.), "{line:?} keeps room");

    give_sessions(&review, vec![session(1, SessionState::Idle, 0)], cx);
    redraw(cx);
    assert!(probe::bounds(TOOLS).is_some());
    assert!(probe::bounds("agents-closed").is_none(), "none closed");

    let app = review.read_with(cx, |review, _| review.app().clone());
    app.update(cx, |app, cx| {
        app.receive(
            Feed::Event(WorkspacesEvent::Resubscribed {
                projects: vec![project(1, "ensemblr")],
                workspaces: vec![workspace(1, 1, "Review the diff")],
                sessions: Vec::new(),
                harnesses: Vec::new(),
            }),
            cx,
        );
    });
    redraw(cx);
    assert!(probe::bounds(TOOLS).is_none());
    assert_eq!(row("agents-empty").top(), line, "back at the top");
}

#[gpui::test]
fn only_closed_hidden_agents_keep_the_island_and_its_room(cx: &mut TestAppContext) {
    let (_, review, _, cx) = shown(PanelTab::Agents, cx);
    let mut closed = session(1, SessionState::Closed, 0);
    closed.closed_at = Some(1);
    give_sessions(&review, vec![closed], cx);
    redraw(cx);
    assert!(probe::bounds("agents-closed").is_some(), "Show is there");
    assert!(row("agents-empty").top() + px(8.) >= row(TOOLS).bottom());
}

#[gpui::test]
fn the_source_keeps_the_keyboard_as_another_is_picked(cx: &mut TestAppContext) {
    let (_, review, _, cx) = shown(PanelTab::Changes, cx);
    let focused = |cx: &mut VisualTestContext| cx.update(|window, cx| window.focused(cx));
    click("change-f00.rs", cx);
    press("shift-tab shift-tab", cx);
    let source = focused(cx);

    review.update(cx, |review, cx| {
        let source = DiffSource::Uncommitted;
        review.update_view(workspace_id(1), |view| view.source = source, cx);
    });
    redraw(cx);
    assert!(probe::bounds("changes-source-uncommitted").is_some());
    assert_eq!(focused(cx), source, "the same control has the keyboard");
    press("tab", cx);
    enter(cx);
    let grouping = review.read_with(cx, |review, _| review.view().grouping);
    assert_eq!(
        grouping,
        Grouping::Folders,
        "and it is the one before the toggle"
    );
}

#[gpui::test]
fn a_long_worktree_name_is_cut_so_the_tools_stay_inside_the_narrowest_panel(
    cx: &mut TestAppContext,
) {
    let (_, review, _, cx) = shown(PanelTab::Changes, cx);
    let (app, commit) = review.read_with(cx, |review, _| {
        (review.app().clone(), fixtures::commits().remove(0).id)
    });
    let child = WorktreeId::from_uuid(uuid::Uuid::from_u128(
        0x0194_0000_0000_7000_8000_0000_0000_0c01,
    ));
    let mut summary = workspace(1, 1, "Review the diff");
    summary.children = vec![child_worktree(
        child,
        &"long-name-".repeat(6),
        WorktreeState::Live,
    )];
    app.update(cx, |app, cx| {
        app.receive(Feed::Event(WorkspacesEvent::WorkspaceChanged(summary)), cx);
    });
    review.update(cx, |review, cx| {
        let source = DiffSource::Commit { commit };
        review.pick_worktree(workspace_id(1), Some(child), cx);
        review.update_view(workspace_id(1), |view| view.source = source, cx);
    });
    redraw(cx);
    let tools = row(TOOLS);
    assert!(tools.left() >= px(0.) && tools.right() <= px(NARROW));
    let names = [
        "changes-worktree",
        "changes-source-commit",
        "changes-grouping",
    ];
    for pair in names.windows(2) {
        assert!(row(pair[0]).right() <= row(pair[1]).left(), "{pair:?}");
    }
    assert!(row(names[0]).left() >= tools.left());
    assert!(row(names[2]).right() <= tools.right());
}

#[gpui::test]
fn checks_keeps_the_island_before_a_forge_answers_and_on_none(cx: &mut TestAppContext) {
    let (_, review, _, cx) = shown(PanelTab::Checks, cx);
    let refresh = || probe::bounds("pr-refresh").is_some();
    assert!(probe::bounds(TOOLS).is_some(), "before the forge answers");
    assert!(!refresh(), "with nothing to refresh");
    review.update(cx, |review, cx| {
        review.receive_checks(Box::default(), cx);
    });
    redraw(cx);
    assert!(probe::bounds(TOOLS).is_some(), "on no forge");
    assert!(!refresh(), "with nothing to refresh");
    review.update(cx, |review, cx| {
        let checks = fixtures::checks(ensemblr_core::review::pr::PrPill::Ready);
        review.receive_checks(Box::new(checks), cx);
    });
    redraw(cx);
    assert!(probe::bounds(TOOLS).is_some() && refresh());
}
