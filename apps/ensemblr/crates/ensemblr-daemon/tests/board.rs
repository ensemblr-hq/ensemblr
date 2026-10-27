//! The Board's order is the daemon's (ADR 0105): `SetColumn` with `before`
//! ranks a card between its new neighbours, a move within one column is
//! recorded too, and the order outlives the daemon, all with no app
//! (phase 7).

#[allow(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod support;

use ensemblr_core::{BoardColumn, WorkspaceId};
use ensemblr_daemon::testing::InProcess;
use ensemblr_protocol::{Failure, Request, Response, SourceRequest, WorkspaceSummary};
use support::{Fixture, add_project, create, list, new_workspace};

/// Moves `workspace` to `column` before `before`.
async fn set_column(
    daemon: &InProcess,
    workspace: WorkspaceId,
    column: BoardColumn,
    before: Option<WorkspaceId>,
) -> Result<WorkspaceSummary, Failure> {
    match daemon
        .request(Request::SetColumn {
            workspace,
            column,
            before,
        })
        .await?
    {
        Response::Workspace { summary, .. } => Ok(summary),
        other => panic!("SetColumn answered {other:?}"),
    }
}

/// The ids of `column`'s live cards, in the Board's order.
async fn column(daemon: &InProcess, column: BoardColumn) -> Vec<WorkspaceId> {
    let mut cards: Vec<_> = list(daemon, false)
        .await
        .into_iter()
        .filter(|summary| summary.column == column)
        .collect();
    cards.sort_by(|one, two| (&one.rank, one.id).cmp(&(&two.rank, two.id)));
    cards.into_iter().map(|summary| summary.id).collect()
}

/// Three Workspaces of one Project, oldest first.
async fn three(daemon: &InProcess, fixture: &Fixture) -> [WorkspaceId; 3] {
    let project = add_project(daemon, &fixture.root).await;
    let mut ids = Vec::new();
    for _ in 0..3 {
        match create(
            daemon,
            new_workspace(project.id, SourceRequest::DefaultBranch),
        )
        .await
        {
            Ok((summary, _)) => ids.push(summary.id),
            Err(failure) => panic!("CreateWorkspace refused: {failure:?}"),
        }
    }
    <[WorkspaceId; 3]>::try_from(ids).unwrap_or_else(|ids| panic!("made {ids:?}"))
}

#[tokio::test]
async fn cards_start_in_progress_by_creation_and_move_where_they_are_put() {
    let fixture = Fixture::new();
    let daemon = fixture.open();
    let [a, b, c] = three(&daemon, &fixture).await;
    assert_eq!(column(&daemon, BoardColumn::InProgress).await, [a, b, c]);

    let moved = set_column(&daemon, c, BoardColumn::InReview, None)
        .await
        .unwrap();
    assert_eq!(moved.column, BoardColumn::InReview);
    assert!(!moved.rank.is_empty(), "{moved:?}");
    set_column(&daemon, a, BoardColumn::InReview, Some(c))
        .await
        .unwrap();
    set_column(&daemon, b, BoardColumn::InReview, Some(c))
        .await
        .unwrap();

    assert_eq!(column(&daemon, BoardColumn::InReview).await, [a, b, c]);
    let left = column(&daemon, BoardColumn::InProgress).await;
    assert!(left.is_empty(), "{left:?}");
    daemon.close();
}

#[tokio::test]
async fn a_move_within_one_column_is_recorded() {
    let fixture = Fixture::new();
    let daemon = fixture.open();
    let [a, b, c] = three(&daemon, &fixture).await;

    // To the top, before a card that was never moved.
    set_column(&daemon, c, BoardColumn::InProgress, Some(a))
        .await
        .unwrap();
    assert_eq!(column(&daemon, BoardColumn::InProgress).await, [c, a, b]);
    // To the end, then between two others.
    set_column(&daemon, c, BoardColumn::InProgress, None)
        .await
        .unwrap();
    assert_eq!(column(&daemon, BoardColumn::InProgress).await, [a, b, c]);
    set_column(&daemon, c, BoardColumn::InProgress, Some(b))
        .await
        .unwrap();
    assert_eq!(column(&daemon, BoardColumn::InProgress).await, [a, c, b]);
    daemon.close();
}

#[tokio::test]
async fn the_order_outlives_the_daemon() {
    let fixture = Fixture::new();
    let daemon = fixture.open();
    let [a, b, c] = three(&daemon, &fixture).await;
    set_column(&daemon, b, BoardColumn::Backlog, None)
        .await
        .unwrap();
    set_column(&daemon, c, BoardColumn::Backlog, Some(b))
        .await
        .unwrap();
    set_column(&daemon, a, BoardColumn::Backlog, Some(b))
        .await
        .unwrap();
    daemon.close();

    let daemon = fixture.open();
    assert_eq!(column(&daemon, BoardColumn::Backlog).await, [c, a, b]);
    daemon.close();
}

#[tokio::test]
async fn a_card_put_where_it_is_records_nothing() {
    let fixture = Fixture::new();
    let daemon = fixture.open();
    let [a, b, _] = three(&daemon, &fixture).await;

    let places = |summaries: Vec<WorkspaceSummary>| -> Vec<_> {
        summaries
            .into_iter()
            .map(|summary| (summary.id, summary.column, summary.rank))
            .collect()
    };
    let before = places(list(&daemon, false).await);
    set_column(&daemon, a, BoardColumn::InProgress, Some(b))
        .await
        .unwrap();
    set_column(&daemon, a, BoardColumn::InProgress, Some(a))
        .await
        .unwrap();

    assert_eq!(places(list(&daemon, false).await), before);
    daemon.close();
}

#[tokio::test]
async fn before_must_be_a_card_of_that_column() {
    let fixture = Fixture::new();
    let daemon = fixture.open();
    let [a, b, _] = three(&daemon, &fixture).await;

    let refused = set_column(&daemon, a, BoardColumn::Done, Some(b)).await;

    assert_eq!(
        refused,
        Err(Failure::InvalidRequest {
            field: "before".to_owned()
        })
    );
    let done = column(&daemon, BoardColumn::Done).await;
    assert!(done.is_empty(), "{done:?}");
    daemon.close();
}
