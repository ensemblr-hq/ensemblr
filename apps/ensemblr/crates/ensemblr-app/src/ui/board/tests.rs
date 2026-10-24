use ensemblr_client::WorkspacesEvent;
use ensemblr_core::BoardColumn;
use gpui::{AppContext as _, TestAppContext};

use super::BoardView;
use crate::model::board::Direction;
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
