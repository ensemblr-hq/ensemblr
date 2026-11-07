use ensemblr_client::WorkspacesEvent;
use ensemblr_core::BoardColumn;
use gpui::{AppContext as _, TestAppContext};

use super::BoardView;
use crate::model::board::{CardRef, Direction};
use crate::model::workspaces::testing::{project, workspace, workspace_id};
use crate::state::app::{AppState, Ask, Feed};

#[gpui::test]
fn the_keys_move_the_selection_across_columns(cx: &mut TestAppContext) {
    cx.update(ensemblr_ui::theme::init);
    let app = cx.new(|_| AppState::offline());
    let mut review = workspace(2, 1, "Review me");
    review.column = BoardColumn::InReview;
    app.update(cx, |app, cx| {
        app.receive(
            Feed::Event(WorkspacesEvent::Resubscribed {
                projects: vec![project(1, "ensemblr")],
                workspaces: vec![workspace(1, 1, "Build"), review],
                sessions: Vec::new(),
                harnesses: Vec::new(),
            }),
            cx,
        );
    });
    let _board = cx.new(|cx| BoardView::new(app.clone(), cx));

    app.update(cx, |_, cx| cx.emit(Ask::Select(Direction::Down)));
    assert_eq!(
        app.read_with(cx, |app, _| app.cursor()),
        Some(workspace_id(1))
    );
    app.update(cx, |_, cx| cx.emit(Ask::Select(Direction::Right)));
    assert_eq!(
        app.read_with(cx, |app, _| app.cursor()),
        Some(workspace_id(2))
    );
}

#[gpui::test]
fn a_collapsed_column_lists_its_cards(cx: &mut TestAppContext) {
    cx.update(|cx| {
        ensemblr_ui::theme::init_with(ensemblr_ui::theme::Look::Ensemblr, cx);
    });
    let app = cx.new(|_| AppState::offline());
    let mut done = workspace(3, 1, "Shipped");
    done.column = BoardColumn::Done;
    app.update(cx, |app, cx| {
        app.receive(
            Feed::Event(WorkspacesEvent::Resubscribed {
                projects: vec![project(1, "ensemblr")],
                workspaces: vec![workspace(1, 1, "Build"), done],
                sessions: Vec::new(),
                harnesses: Vec::new(),
            }),
            cx,
        );
    });
    let shown = app.clone();
    let (board, cx) = cx.add_window_view(|_, cx| BoardView::new(shown, cx));
    // 1280×800's panel: Done and Canceled collapse.
    cx.simulate_resize(gpui::size(gpui::px(1020.), gpui::px(800.)));
    cx.run_until_parked();

    // The compact list draws what `shown` holds for a collapsed well.
    board.read_with(cx, |board, _| {
        let widths = super::column::widths(board);
        let done = crate::model::board::COLUMNS
            .iter()
            .position(|column| *column == BoardColumn::Done)
            .and_then(|at| widths.get(at).copied());
        assert_eq!(done, Some(None), "Done is collapsed at 1280×800");
        assert_eq!(
            board.state.shown(&board.columns, BoardColumn::Done),
            [Some(CardRef::Workspace(workspace_id(3)))],
            "and lists its card"
        );
    });
}

#[gpui::test]
fn the_column_navigator_reaches_every_well_on_the_narrowest_board(cx: &mut TestAppContext) {
    cx.update(|cx| {
        ensemblr_ui::theme::init_with(ensemblr_ui::theme::Look::Ensemblr, cx);
    });
    let app = cx.new(|_| AppState::offline());
    app.update(cx, |app, cx| {
        app.receive(
            Feed::Event(WorkspacesEvent::Resubscribed {
                projects: vec![project(1, "ensemblr")],
                workspaces: vec![workspace(1, 1, "Build")],
                sessions: Vec::new(),
                harnesses: Vec::new(),
            }),
            cx,
        );
    });
    let shown = app.clone();
    let (board, cx) = cx.add_window_view(|_, cx| BoardView::new(shown, cx));
    // 960×600's panel.
    cx.simulate_resize(gpui::size(gpui::px(660.), gpui::px(600.)));
    cx.run_until_parked();
    let width = board.read_with(cx, |board, _| board.width.get());
    for column in crate::model::board::COLUMNS {
        board.update(cx, |board, cx| board.reveal_column(column, cx));
        cx.run_until_parked();
        board.read_with(cx, |board, _| {
            let start = -f32::from(board.columns_scroll.offset().x);
            let left = super::column::left_of(board, column);
            let well = super::column::widths(board)[super::column::position(column)]
                .unwrap_or(crate::model::board::COLLAPSED);
            assert!(
                left >= start - 0.5 && left + well <= start + width + 0.5,
                "{column:?} from {left} to {} isn't in view from {start} at {width} (max {:?})",
                left + well,
                board.columns_scroll.max_offset()
            );
        });
    }
    // From the start, revealing Done leaves Canceled past the right edge:
    // both edges fade.
    board.update(cx, |board, cx| {
        board.columns_scroll.set_offset(gpui::Point::default());
        board.reveal_column(BoardColumn::Done, cx);
    });
    cx.run_until_parked();
    let edges = board.read_with(cx, |board, _| super::column::overflow(board));
    assert_eq!(edges, (true, true));
}
