use ensemblr_client::WorkspacesEvent;
use ensemblr_core::BoardColumn;
use gpui::{AppContext as _, TestAppContext};

use super::BoardView;
use crate::model::board::{CardRef, Direction};
use crate::model::trackers::{Filters, SourceFacet};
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
fn the_column_navigator_pages_to_every_well_on_the_narrowest_board(cx: &mut TestAppContext) {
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
    // Every column the navigator picks comes into a page of whole wells.
    for column in crate::model::board::COLUMNS {
        board.update(cx, |board, cx| board.reveal_column(column, cx));
        cx.run_until_parked();
        board.read_with(cx, |board, _| {
            let page = super::column::paged(board).expect("the narrowest Board pages");
            assert!(
                page.shows(super::column::position(column)),
                "{column:?} isn't on {page:?}"
            );
        });
    }
    // Back at the start, showing Done leaves columns past both edges.
    board.update(cx, |board, cx| {
        board.show_page(0, cx);
        board.reveal_column(BoardColumn::Done, cx);
    });
    cx.run_until_parked();
    let edges = board.read_with(cx, |board, _| super::column::overflow(board));
    assert_eq!(edges, (true, true));
}

#[gpui::test]
fn the_narrow_board_lists_every_column_and_a_pick_pages_to_it(cx: &mut TestAppContext) {
    cx.update(|cx| {
        ensemblr_ui::theme::init_with(ensemblr_ui::theme::Look::Ensemblr, cx);
    });
    let app = cx.new(|_| AppState::offline());
    let shown = app.clone();
    let (board, cx) = cx.add_window_view(|_, cx| BoardView::new(shown, cx));
    // 960×600's panel: the Board pages.
    cx.simulate_resize(gpui::size(gpui::px(660.), gpui::px(600.)));
    cx.run_until_parked();
    cx.update(|window, cx| {
        let _drawn = window.draw(cx);
    });
    // Every column has its choice on screen, Canceled included.
    let picks = [
        "board-pick-0",
        "board-pick-1",
        "board-pick-2",
        "board-pick-3",
        "board-pick-4",
    ];
    for pick in picks {
        assert!(cx.debug_bounds(pick).is_some(), "{pick} isn't on screen");
    }
    let last = picks.len() - 1;
    let canceled = cx.debug_bounds(picks[last]).unwrap();
    cx.simulate_click(canceled.center(), gpui::Modifiers::none());
    cx.run_until_parked();
    board.read_with(cx, |board, _| {
        let page = super::column::paged(board).expect("the narrow Board pages");
        assert!(page.shows(last), "{page:?} doesn't show Canceled");
    });
}

#[test]
fn issue_drop_only_offers_creation_and_dismissal() {
    use crate::model::board::{IssueDrop, issue_drop};

    assert_eq!(issue_drop(BoardColumn::InProgress), Some(IssueDrop::Create));
    assert_eq!(issue_drop(BoardColumn::Canceled), Some(IssueDrop::Dismiss));
    for column in [
        BoardColumn::Backlog,
        BoardColumn::InReview,
        BoardColumn::Done,
    ] {
        assert_eq!(issue_drop(column), None);
    }
}

#[gpui::test]
fn a_selected_tracker_issue_turns_the_primary_button_into_create_workspace_from_issue(
    cx: &mut TestAppContext,
) {
    use gpui::Action as _;

    use crate::command::NewWorkspace;
    use crate::command::integrations::{CreateWorkspaceFromIssue, IntegrationsCommand};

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
        crate::state::trackers::receive(
            &mut app.trackers.backlog,
            ensemblr_client::integrations::TrackersEvent::Resubscribed {
                issues: crate::ui::create_from::testing::long_backlog(),
                freshness: Vec::new(),
            },
        );
    });
    let shown = app.clone();
    let (board, cx) = cx.add_window_view(|_, cx| BoardView::new(shown, cx));
    let primary =
        |cx: &mut gpui::VisualTestContext| board.read_with(cx, super::toolbar::primary_action);

    let (label, action) = primary(cx);
    assert_eq!(label, crate::strings::board::NEW_WORKSPACE.get());
    assert_eq!(action.name(), NewWorkspace.name());

    app.update(cx, |app, _| {
        let key = app.trackers.backlog.issues()[0].key.clone();
        app.trackers.backlog.selected = Some(key);
    });
    let (label, action) = primary(cx);
    assert_eq!(
        label,
        crate::strings::integrations::label(IntegrationsCommand::CreateWorkspaceFromIssue)
    );
    assert_eq!(action.name(), CreateWorkspaceFromIssue.name());

    app.update(cx, |app, cx| app.set_cursor(Some(workspace_id(1)), cx));
    let (label, _) = primary(cx);
    assert_eq!(
        label,
        crate::strings::board::NEW_WORKSPACE.get(),
        "a Workspace card took the selection"
    );

    app.update(cx, |app, _| {
        let key = app.trackers.backlog.issues()[0].key.clone();
        app.trackers.backlog.selected = Some(key);
    });
    assert_eq!(
        primary(cx).0,
        crate::strings::integrations::label(IntegrationsCommand::CreateWorkspaceFromIssue)
    );
    board.update(cx, |board, cx| {
        board.set_issue_filters(Filters::default().with_source(SourceFacet::Github), cx);
    });
    assert_eq!(
        primary(cx).0,
        crate::strings::board::NEW_WORKSPACE.get(),
        "the filter hides the selected issue"
    );
}

#[gpui::test]
fn the_keyboard_card_menu_opens_on_a_collapsed_wells_card(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_component::init(cx);
        ensemblr_ui::theme::init_with(ensemblr_ui::theme::Look::Ensemblr, cx);
    });
    let app = cx.new(|_| AppState::offline());
    let mut done = workspace(3, 1, "Shipped");
    done.column = BoardColumn::Done;
    app.update(cx, |app, cx| {
        app.receive(
            Feed::Event(WorkspacesEvent::Resubscribed {
                projects: vec![project(1, "ensemblr")],
                workspaces: vec![done],
                sessions: Vec::new(),
                harnesses: Vec::new(),
            }),
            cx,
        );
    });
    let shown = app.clone();
    let (board, cx) = cx.add_window_view(|_, cx| BoardView::new(shown, cx));
    cx.simulate_resize(gpui::size(gpui::px(1020.), gpui::px(800.)));
    app.update(cx, |app, cx| app.set_cursor(Some(workspace_id(3)), cx));
    cx.run_until_parked();

    app.update(cx, |_, cx| cx.emit(Ask::CardMenu));
    cx.run_until_parked();

    assert!(board.read_with(cx, |board, _| board.menu.is_some()));
}

/// "Me" is each row's own viewer, so the Board never waits for this Machine's
/// accounts.
#[gpui::test]
fn the_board_shows_mine_before_any_account_has_arrived(cx: &mut TestAppContext) {
    use ensemblr_core::integrations::{Person, TrackerIssue};

    cx.update(|cx| {
        ensemblr_ui::theme::init_with(ensemblr_ui::theme::Look::Ensemblr, cx);
    });
    let app = cx.new(|_| AppState::offline());
    let mut rows = crate::ui::create_from::testing::long_backlog();
    rows.truncate(2);
    let ada = Person {
        id: "u-ada".to_owned(),
        name: "Ada".to_owned(),
    };
    let rows: Vec<TrackerIssue> = rows
        .into_iter()
        .enumerate()
        .map(|(n, row)| TrackerIssue {
            assignee: (n == 0).then(|| ada.clone()),
            viewer: Some(ada.id.clone()),
            ..row
        })
        .collect();
    app.update(cx, |app, cx| {
        app.receive(
            Feed::Event(WorkspacesEvent::Resubscribed {
                projects: vec![project(1, "ensemblr")],
                workspaces: Vec::new(),
                sessions: Vec::new(),
                harnesses: Vec::new(),
            }),
            cx,
        );
        crate::state::trackers::receive(
            &mut app.trackers.backlog,
            ensemblr_client::integrations::TrackersEvent::Resubscribed {
                issues: rows,
                freshness: Vec::new(),
            },
        );
    });
    let shown = app.clone();
    let (board, cx) = cx.add_window_view(|_, cx| BoardView::new(shown, cx));
    board.update(cx, |board, cx| {
        board.set_issue_filters(
            Filters {
                assignee: crate::model::trackers::AssigneeFilter::Me,
                ..Filters::default()
            },
            cx,
        );
    });
    let cards = board.read_with(cx, |board, _| {
        board
            .columns
            .iter()
            .flat_map(|column| &column.cards)
            .count()
    });
    assert_eq!(cards, 1);
}

#[gpui::test]
fn a_backlog_emptied_by_the_assignee_filter_says_no_card_matches(cx: &mut TestAppContext) {
    cx.update(ensemblr_ui::theme::init);
    let app = cx.new(|_| AppState::offline());
    let board = cx.new(|cx| BoardView::new(app.clone(), cx));
    board.update(cx, |board, cx| {
        board.set_issue_filters(
            Filters {
                assignee: crate::model::trackers::AssigneeFilter::Me,
                ..Filters::default()
            },
            cx,
        );
    });

    let says = board.read_with(cx, |board, cx| {
        super::column::says_empty(board, BoardColumn::Backlog, cx)
    });

    assert_eq!(says, crate::strings::board::NO_MATCHES.get());
}
