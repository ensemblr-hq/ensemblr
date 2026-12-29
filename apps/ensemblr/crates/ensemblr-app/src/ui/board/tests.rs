use ensemblr_client::WorkspacesEvent;
use ensemblr_core::BoardColumn;
use gpui::{AppContext as _, TestAppContext};

use super::BoardView;
use crate::model::board::{CardRef, Direction};
use crate::model::trackers::{Filters, SourceFacet};
use crate::model::workspaces::testing::{project, project_id, workspace, workspace_id};
use crate::state::app::{AppState, Ask, Feed};

/// Returns an offline app whose one Project holds `workspaces`, the theme
/// set up in `cx`.
fn board_of(
    workspaces: Vec<ensemblr_client::WorkspaceSummary>,
    cx: &mut TestAppContext,
) -> gpui::Entity<AppState> {
    cx.update(|cx| {
        gpui_component::init(cx);
        ensemblr_ui::theme::init_with(ensemblr_ui::theme::Look::Ensemblr, cx);
    });
    let app = cx.new(|_| AppState::offline());
    app.update(cx, |app, cx| {
        app.receive(
            Feed::Event(WorkspacesEvent::Resubscribed {
                projects: vec![project(1, "ensemblr")],
                workspaces,
                sessions: Vec::new(),
                harnesses: Vec::new(),
            }),
            cx,
        );
    });
    app
}

#[gpui::test]
fn the_keys_move_the_selection_across_columns(cx: &mut TestAppContext) {
    let mut review = workspace(2, 1, "Review me");
    review.column = BoardColumn::InReview;
    let app = board_of(vec![workspace(1, 1, "Build"), review], cx);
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
    let mut done = workspace(3, 1, "Shipped");
    done.column = BoardColumn::Done;
    let app = board_of(vec![workspace(1, 1, "Build"), done], cx);
    let shown = app.clone();
    let (board, cx) = cx.add_window_view(|_, cx| BoardView::new(shown, cx));
    cx.simulate_resize(gpui::size(gpui::px(1020.), gpui::px(800.)));
    cx.run_until_parked();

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
    let app = board_of(vec![workspace(1, 1, "Build")], cx);
    let shown = app.clone();
    let (board, cx) = cx.add_window_view(|_, cx| BoardView::new(shown, cx));
    cx.simulate_resize(gpui::size(gpui::px(660.), gpui::px(600.)));
    cx.run_until_parked();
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
    let mut done = workspace(3, 1, "Shipped");
    done.column = BoardColumn::Done;
    let app = board_of(vec![done], cx);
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

/// Returns Workspace `n` of Project 1, started by the pickup `implement`
/// with `issues`.
fn picked(
    n: u128,
    name: &str,
    issues: Vec<ensemblr_core::integrations::TrackerKey>,
) -> ensemblr_client::WorkspaceSummary {
    let mut summary = workspace(n, 1, name);
    summary.pickup = Some(ensemblr_client::WorkspacePickup {
        automation: ensemblr_core::AutomationName::new("implement").expect("a name"),
        issues,
        pages: Vec::new(),
        released: false,
    });
    summary
}

/// Puts GitHub issue 7 of `acme/website`, taken by Project 1, on `app`'s
/// Backlog in `cx`.
fn backlog_issue(app: &gpui::Entity<AppState>, cx: &mut TestAppContext) {
    let issue = ensemblr_core::integrations::TrackerIssue {
        key: ensemblr_core::integrations::TrackerKey::Github {
            repo: "Acme/Website".to_owned(),
            number: 7,
        },
        ..crate::ui::create_from::testing::github_issue(7, project_id(1))
    };
    app.update(cx, |app, cx| {
        crate::state::trackers::receive(
            &mut app.trackers.backlog,
            ensemblr_client::integrations::TrackersEvent::Resubscribed {
                issues: vec![issue],
                freshness: Vec::new(),
            },
        );
        cx.notify();
    });
}

/// Returns the key of issue 7 of `acme/website`, as a pickup recorded it.
fn recorded() -> ensemblr_core::integrations::TrackerKey {
    ensemblr_core::integrations::TrackerKey::Github {
        repo: "acme/website".to_owned(),
        number: 7,
    }
}

#[gpui::test]
fn the_pickups_filter_hides_issue_cards_and_unmarked_workspaces(cx: &mut TestAppContext) {
    let app = board_of(
        vec![picked(1, "Marked", Vec::new()), workspace(2, 1, "By hand")],
        cx,
    );
    backlog_issue(&app, cx);
    let board = cx.new(|cx| BoardView::new(app.clone(), cx));

    let pickups = Filters {
        pickups: true,
        ..Filters::default()
    };
    board.update(cx, |board, cx| board.set_issue_filters(pickups, cx));

    board.read_with(cx, |board, _| {
        let cards: Vec<CardRef> = board
            .columns
            .iter()
            .flat_map(|column| column.cards.iter().copied())
            .collect();
        assert_eq!(cards, [CardRef::Workspace(workspace_id(1))]);
    });
}

#[gpui::test]
fn a_held_issue_opens_its_holder_on_another_machine(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_component::init(cx);
        ensemblr_ui::theme::init_with(ensemblr_ui::theme::Look::Ensemblr, cx);
    });
    let env = |n| ensemblr_core::EnvironmentId::from_uuid(uuid::Uuid::from_u128(n));
    let app = cx.new(|_| {
        AppState::offline()
            .with_own_environment(env(1))
            .with_ready_environment(
                env(2),
                "build-box",
                crate::model::workspaces::Everything {
                    projects: vec![project(1, "website")],
                    workspaces: vec![picked(5, "warm-otter", vec![recorded()])],
                    ..crate::model::workspaces::Everything::default()
                },
            )
    });
    backlog_issue(&app, cx);
    let shown = app.clone();
    let (_board, cx) = cx.add_window_view(|_, cx| BoardView::new(shown, cx));
    cx.simulate_resize(gpui::size(gpui::px(1440.), gpui::px(800.)));
    cx.run_until_parked();
    cx.update(|window, cx| {
        let _drawn = window.draw(cx);
    });
    let card = ensemblr_ui::probe::bounds("issue-#7").expect("the issue's card draws");

    cx.simulate_click(card.center(), gpui::Modifiers::none());

    assert_eq!(
        app.read_with(cx, |app, _| app.selected()),
        Some(workspace_id(5))
    );
    assert_eq!(
        app.read_with(cx, |app, _| app.trackers.backlog.selected.clone()),
        None,
        "no Create Workspace from Issue for a held one"
    );

    app.update(cx, |app, cx| app.show(crate::model::View::Board, cx));
    cx.dispatch_action(crate::command::OpenWorkspace);
    cx.run_until_parked();
    assert!(app.read_with(cx, |app, _| matches!(
        app.view(),
        crate::model::View::Workspace
    )));
}

#[gpui::test]
fn an_issue_stays_held_while_its_holders_machine_is_away(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_component::init(cx);
        ensemblr_ui::theme::init_with(ensemblr_ui::theme::Look::Ensemblr, cx);
    });
    let env = |n| ensemblr_core::EnvironmentId::from_uuid(uuid::Uuid::from_u128(n));
    let app = cx.new(|_| {
        AppState::offline()
            .with_own_environment(env(1))
            .with_ready_environment(
                env(2),
                "build-box",
                crate::model::workspaces::Everything {
                    projects: vec![project(1, "website")],
                    workspaces: vec![picked(5, "warm-otter", vec![recorded()])],
                    ..crate::model::workspaces::Everything::default()
                },
            )
    });
    backlog_issue(&app, cx);
    app.update(cx, |app, cx| {
        app.lose_environment(env(2), cx);
        app.show(crate::model::View::Board, cx);
    });

    app.read_with(cx, |app, _| {
        let issue = &app.trackers.backlog.issues()[0];
        let holder = app.issue_holder(issue, None).map(|workspace| workspace.id);
        assert_eq!(holder, Some(workspace_id(5)));
    });
    let shown = app.clone();
    let (board, cx) = cx.add_window_view(|_, cx| BoardView::new(shown, cx));
    cx.simulate_resize(gpui::size(gpui::px(1440.), gpui::px(800.)));
    cx.run_until_parked();
    cx.update(|window, cx| {
        let _drawn = window.draw(cx);
    });
    let card = ensemblr_ui::probe::bounds("issue-#7").expect("the issue's card draws");

    cx.simulate_click(card.center(), gpui::Modifiers::none());
    cx.dispatch_action(crate::command::OpenWorkspace);
    cx.run_until_parked();

    app.read_with(cx, |app, _| {
        assert_eq!(app.selected(), None);
        assert!(matches!(app.view(), crate::model::View::Board));
        assert_eq!(
            app.trackers.backlog.selected,
            app.trackers
                .backlog
                .issues()
                .first()
                .map(|issue| issue.key.clone()),
            "the card is only selected"
        );
    });
    let refused = app.update(cx, |app, _| app.trackers.backlog.selected_issue().cloned());
    let refused = refused.expect("the selected issue");
    let at = app.read_with(cx, |app, _| app.project_key(project_id(1)));
    let made = cx.update(|_, cx| {
        crate::state::trackers::create_issue(
            &app,
            &refused,
            (at, None, None),
            (false, None),
            None,
            cx,
        )
    });
    let why = cx.foreground_executor().block_test(made);
    assert!(why.is_err_and(|why| why.words().contains("warm-otter")));
    let (label, _) = board.read_with(cx, super::toolbar::primary_action);
    assert_eq!(label, crate::strings::board::NEW_WORKSPACE.get());
}
