//! A drag in flight and the moves it asks the daemon for (`SetColumn`):
//! view state only (phase 7, Builder B). The order is the daemon's (ADR
//! 0105): until it answers, a dropped card waits where it was dropped;
//! then the answer's summary places it, or a refusal puts it back.

use ensemblr_core::{BoardColumn, WorkspaceId};
use gpui::SharedString;

use crate::model::board::{CardRef, Column};

/// A card being dragged, and what its preview shows.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct DraggedCard {
    /// The card.
    pub(crate) workspace: WorkspaceId,
    /// Its column when the drag started.
    pub(crate) from: BoardColumn,
    /// Its name, for the preview.
    pub(crate) name: SharedString,
    /// The app, so the preview draws the whole card.
    pub(crate) app: gpui::Entity<crate::state::app::AppState>,
    /// The card's width as it was laid out, for the preview.
    pub(crate) width: f32,
}

/// Where a dragged or dropped card sits for now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Spot {
    /// The card.
    pub(crate) workspace: WorkspaceId,
    /// The column.
    pub(crate) column: BoardColumn,
    /// Its place among that column's other cards.
    pub(crate) index: usize,
}

/// The Board's view state.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct BoardState {
    /// Where the card being dragged would land: the dashed placeholder.
    pub(crate) over: Option<Spot>,
    /// A dropped card waiting for the daemon's answer.
    pub(crate) pending: Option<Spot>,
}

impl BoardState {
    /// The drag is over `column` at `index`; whether that moved the
    /// placeholder.
    pub(crate) fn drag_over(
        &mut self,
        workspace: WorkspaceId,
        column: BoardColumn,
        index: usize,
    ) -> bool {
        let spot = Some(Spot {
            workspace,
            column,
            index,
        });
        let moved = self.over != spot;
        self.over = spot;
        moved
    }

    /// The drag ended without a drop, or was cancelled (Escape).
    pub(crate) fn cancel(&mut self) -> bool {
        self.over.take().is_some()
    }

    /// The card was dropped where the placeholder was: the request to
    /// send, `(column, before)`, with the card waiting there meanwhile.
    /// `columns` are the Board's columns as the daemon ordered them. `None`
    /// with no card over a place, or with it back where it was.
    pub(crate) fn drop(
        &mut self,
        columns: &[Column; 5],
    ) -> Option<(WorkspaceId, BoardColumn, Option<WorkspaceId>)> {
        let spot = self.over.take()?;
        let others = other_workspaces(columns, spot.column, spot.workspace);
        let from = columns.iter().find_map(|column| {
            column
                .workspaces()
                .position(|id| id == spot.workspace)
                .map(|index| (column.kind, index))
        });
        if from == Some((spot.column, spot.index)) {
            return None;
        }
        self.pending = Some(spot);
        Some((spot.workspace, spot.column, others.get(spot.index).copied()))
    }

    /// The daemon answered the pending move, either way.
    pub(crate) fn settled(&mut self) -> bool {
        self.pending.take().is_some()
    }

    /// `column`'s cards as the Board draws them now: the daemon's order,
    /// with the dragged or pending card taken out and its spot, if it is
    /// in this column, marked by `None`.
    pub(crate) fn shown(&self, columns: &[Column; 5], column: BoardColumn) -> Vec<Option<CardRef>> {
        let spot = self.over.or(self.pending);
        let Some(spot) = spot else {
            return columns
                .iter()
                .find(|kind| kind.kind == column)
                .map(|column| column.cards.iter().copied().map(Some).collect())
                .unwrap_or_default();
        };
        let mut shown: Vec<Option<CardRef>> = other_cards(columns, column, spot.workspace)
            .into_iter()
            .map(Some)
            .collect();
        if spot.column == column {
            shown.insert(spot.index.min(shown.len()), None);
        }
        shown
    }
}

/// `column`'s Workspaces but `workspace`, in order.
fn other_workspaces(
    columns: &[Column; 5],
    column: BoardColumn,
    workspace: WorkspaceId,
) -> Vec<WorkspaceId> {
    columns
        .iter()
        .find(|kind| kind.kind == column)
        .map(|column| column.workspaces().filter(|id| *id != workspace).collect())
        .unwrap_or_default()
}

/// `column`'s cards but `workspace`, in order.
fn other_cards(columns: &[Column; 5], column: BoardColumn, workspace: WorkspaceId) -> Vec<CardRef> {
    columns
        .iter()
        .find(|kind| kind.kind == column)
        .map(|column| {
            column
                .cards
                .iter()
                .copied()
                .filter(|card| *card != CardRef::Workspace(workspace))
                .collect()
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use ensemblr_core::BoardColumn;

    use super::BoardState;
    use crate::model::board::{COLUMNS, CardRef, Column};
    use crate::model::workspaces::testing::workspace_id;

    fn board() -> [Column; 5] {
        COLUMNS.map(|kind| Column {
            kind,
            cards: match kind {
                BoardColumn::InProgress => vec![
                    CardRef::Workspace(workspace_id(1)),
                    CardRef::Workspace(workspace_id(2)),
                ],
                BoardColumn::InReview => vec![CardRef::Workspace(workspace_id(3))],
                _ => Vec::new(),
            },
        })
    }

    #[test]
    fn a_drop_names_the_card_it_lands_before_and_waits_there() {
        let board = board();
        let mut state = BoardState::default();
        state.drag_over(workspace_id(1), BoardColumn::InReview, 0);

        let request = state.drop(&board);

        assert_eq!(
            request,
            Some((
                workspace_id(1),
                BoardColumn::InReview,
                Some(workspace_id(3))
            ))
        );
        assert_eq!(
            state.shown(&board, BoardColumn::InReview),
            [None, Some(CardRef::Workspace(workspace_id(3)))]
        );
        assert_eq!(
            state.shown(&board, BoardColumn::InProgress),
            [Some(CardRef::Workspace(workspace_id(2)))]
        );
        assert!(state.settled());
        assert_eq!(
            state.shown(&board, BoardColumn::InReview),
            [Some(CardRef::Workspace(workspace_id(3)))]
        );
    }

    #[test]
    fn drops_within_a_column_only_move_to_a_different_gap() {
        let board = board();
        let cases = [
            (1, None),
            (
                0,
                Some((
                    workspace_id(2),
                    BoardColumn::InProgress,
                    Some(workspace_id(1)),
                )),
            ),
        ];
        for (gap, expected) in cases {
            let mut state = BoardState::default();
            state.drag_over(workspace_id(2), BoardColumn::InProgress, gap);
            assert_eq!(state.drop(&board), expected, "gap {gap}");
            if expected.is_none() {
                assert_eq!(state.pending, None);
            }
        }
    }

    #[test]
    fn cancelling_puts_the_card_back() {
        let board = board();
        let mut state = BoardState::default();
        state.drag_over(workspace_id(1), BoardColumn::Done, 0);
        assert!(state.cancel());
        assert_eq!(
            state.shown(&board, BoardColumn::InProgress),
            [
                Some(CardRef::Workspace(workspace_id(1))),
                Some(CardRef::Workspace(workspace_id(2)))
            ]
        );
    }

    #[test]
    fn tracker_issues_stay_in_the_backlog_during_a_workspace_drag() {
        let mut board = board();
        board[0].cards.push(CardRef::Issue(7));
        let mut state = BoardState::default();
        state.drag_over(workspace_id(1), BoardColumn::InReview, 0);

        assert_eq!(
            state.shown(&board, BoardColumn::Backlog),
            [Some(CardRef::Issue(7))]
        );
    }
}
