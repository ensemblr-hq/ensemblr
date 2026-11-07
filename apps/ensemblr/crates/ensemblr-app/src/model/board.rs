//! The Board's columns from the summaries, sorted by `(rank, id)`, and how
//! many columns fit expanded (the design language, §3.4; phase 7,
//! Builder B). The app keeps no Board order of its own (ADR 0105).

use ensemblr_core::{BoardColumn, ProjectId, WorkspaceId};

use crate::model::sidebar::matches;
use crate::model::workspaces::Store;

/// The five columns, left to right.
pub(crate) const COLUMNS: [BoardColumn; 5] = [
    BoardColumn::Backlog,
    BoardColumn::InProgress,
    BoardColumn::InReview,
    BoardColumn::Done,
    BoardColumn::Canceled,
];

/// An expanded column's narrowest.
pub(crate) const EXPANDED_MIN: f32 = 212.;

/// A collapsed column's width.
pub(crate) const COLLAPSED: f32 = 132.;

/// Between two columns.
pub(crate) const GAP: f32 = 12.;

/// Around the columns, each side.
pub(crate) const PADDING: f32 = 16.;

/// The shortest a card gets: a one-line name over its status and its
/// Project's line (`ui::board::card`'s test holds it). A card grows with
/// its content from there.
pub(crate) const CARD_MIN_HEIGHT: f32 = 82.;

/// Under each card, before the next.
pub(crate) const CARD_GAP: f32 = 8.;

/// What a card shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CardRef {
    /// A Workspace.
    Workspace(WorkspaceId),
    /// A Tracker issue on the Backlog (phase 14): its index among the
    /// Backlog's issues as `model::trackers::Backlog` holds them.
    Issue(u32),
}

/// One column and its cards, in the Board's order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Column {
    /// Which.
    pub(crate) kind: BoardColumn,
    /// Its cards, by `(rank, id)`.
    pub(crate) cards: Vec<CardRef>,
}

impl Column {
    /// The Workspaces it holds, in order.
    pub(crate) fn workspaces(&self) -> impl Iterator<Item = WorkspaceId> + '_ {
        self.cards.iter().filter_map(|card| match card {
            CardRef::Workspace(id) => Some(*id),
            CardRef::Issue(_) => None,
        })
    }

    #[cfg(test)]
    fn issues(&self) -> impl Iterator<Item = usize> + '_ {
        self.cards.iter().filter_map(|card| match card {
            CardRef::Issue(index) => usize::try_from(*index).ok(),
            CardRef::Workspace(_) => None,
        })
    }
}

/// `columns` with the Backlog's Tracker issues `issues` (indexes among
/// the Backlog's, in the toolbar's order) after its Workspaces' cards.
pub(crate) fn with_issues(mut columns: [Column; 5], issues: &[usize]) -> [Column; 5] {
    if let Some(backlog) = columns
        .iter_mut()
        .find(|column| column.kind == BoardColumn::Backlog)
    {
        backlog.cards.extend(
            issues
                .iter()
                .filter_map(|index| u32::try_from(*index).ok())
                .map(CardRef::Issue),
        );
    }
    columns
}

/// The live Workspaces in each column, by `(rank, id)`, that match
/// `filter` and belong to `facet` when one is chosen.
pub(crate) fn columns(store: &Store, filter: &str, facet: Option<ProjectId>) -> [Column; 5] {
    COLUMNS.map(|kind| {
        let mut cards: Vec<_> = store
            .live()
            .filter(|workspace| workspace.column == kind)
            .filter(|workspace| facet.is_none_or(|facet| workspace.project == facet))
            .filter(|workspace| matches(store, workspace, filter))
            .map(|workspace| (workspace.rank.as_str(), workspace.id))
            .collect();
        cards.sort_unstable();
        Column {
            kind,
            cards: cards
                .into_iter()
                .map(|(_, id)| CardRef::Workspace(id))
                .collect(),
        }
    })
}

/// How many columns are expanded in a panel `panel_inner` wide: the most
/// with `n × 212 + (5 − n) × 132 + 48 ≤ panel_inner − 32`, never fewer
/// than three; Canceled collapses first, then Done.
pub(crate) fn expanded(panel_inner: f32) -> u8 {
    (3..=5u8)
        .rev()
        .find(|n| {
            let n = f32::from(*n);
            n * EXPANDED_MIN + (5. - n) * COLLAPSED + 4. * GAP <= panel_inner - 2. * PADDING
        })
        .unwrap_or(3)
}

/// Whether `column` is expanded when `count` are: the leftmost `count`.
pub(crate) fn is_expanded(column: BoardColumn, count: u8) -> bool {
    COLUMNS
        .iter()
        .position(|kind| *kind == column)
        .is_some_and(|at| at < usize::from(count))
}

/// An expanded column's width when `count` share `panel_inner`: what is
/// left after the collapsed ones, the gaps and the padding, at least 212.
pub(crate) fn expanded_width(panel_inner: f32, count: u8) -> f32 {
    let count = f32::from(count.max(1));
    let shared = panel_inner - 2. * PADDING - 4. * GAP - (5. - count) * COLLAPSED;
    (shared / count).floor().max(EXPANDED_MIN)
}

/// The wells' whole width, the padding on both sides included, for wells
/// `widths` wide (`None` collapsed).
pub(crate) fn content_width(widths: &[Option<f32>; 5]) -> f32 {
    widths
        .iter()
        .map(|width| width.unwrap_or(COLLAPSED))
        .sum::<f32>()
        + 4. * GAP
        + 2. * PADDING
}

/// Where the wells' sideways scroll starts so a well `width` wide from
/// `left` is wholly in view, the padding beside it too, in a view `view`
/// wide now scrolled to `start`; at most `max`. A well already in view
/// leaves the scroll where it is.
pub(crate) fn reveal(start: f32, view: f32, (left, width): (f32, f32), max: f32) -> f32 {
    let wanted = if left - PADDING < start {
        left - PADDING
    } else if left + width + PADDING > start + view {
        left + width + PADDING - view
    } else {
        start
    };
    wanted.clamp(0., max.max(0.))
}

/// The wells' widths in a Board `inner` wide with none opened: `None`
/// collapsed.
#[cfg(test)]
pub(crate) fn widths_for(inner: f32) -> [Option<f32>; 5] {
    let count = expanded(inner);
    let width = expanded_width(inner, count);
    COLUMNS.map(|kind| is_expanded(kind, count).then_some(width))
}

/// Where a card dragged over a column at `y` goes, given the middles of
/// the cards already there, top to bottom: past every card whose middle
/// is above `y`. Cards scrolled above the list count as `f32::NEG_INFINITY`.
pub(crate) fn drop_index(y: f32, middles: &[f32]) -> usize {
    middles.iter().take_while(|middle| **middle < y).count()
}

/// The card a drop at `index` goes before, in a column whose cards are
/// `cards` with the dragged one already left out; `None` is the end.
pub(crate) fn before(cards: &[WorkspaceId], index: usize) -> Option<WorkspaceId> {
    cards.get(index).copied()
}

/// A way the keyboard moves on the Board.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Direction {
    /// To the column on the left.
    Left,
    /// To the column on the right.
    Right,
    /// Up the column.
    Up,
    /// Down the column.
    Down,
}

/// Where `workspace` is: its column's place among the five, and its own
/// in that column.
pub(crate) fn position(columns: &[Column; 5], workspace: WorkspaceId) -> Option<(usize, usize)> {
    columns.iter().enumerate().find_map(|(at, column)| {
        column
            .workspaces()
            .position(|id| id == workspace)
            .map(|index| (at, index))
    })
}

/// Where the selection goes from `from` in `direction`: up or down its
/// column, or to the same height in the nearest column that has cards.
/// With nothing selected, the first card there is.
pub(crate) fn step(
    columns: &[Column; 5],
    from: Option<WorkspaceId>,
    direction: Direction,
) -> Option<WorkspaceId> {
    let first = || columns.iter().find_map(|column| column.workspaces().next());
    let Some((at, index)) = from.and_then(|from| position(columns, from)) else {
        return first();
    };
    let cards: Vec<WorkspaceId> = columns.get(at)?.workspaces().collect();
    match direction {
        Direction::Up => cards.get(index.checked_sub(1)?).copied(),
        Direction::Down => cards.get(index + 1).copied(),
        Direction::Left | Direction::Right => {
            let mut next = at;
            loop {
                next = match direction {
                    Direction::Left => next.checked_sub(1)?,
                    _ => Some(next + 1).filter(|next| *next < columns.len())?,
                };
                let there: Vec<WorkspaceId> = columns.get(next)?.workspaces().collect();
                if let Some(last) = there.len().checked_sub(1) {
                    return there.get(index.min(last)).copied();
                }
            }
        }
    }
}

/// The `SetColumn` that moves `workspace` one step in `direction`: up or
/// down past its neighbour, or into the next column at the same height;
/// `None` at an edge.
pub(crate) fn keyboard_move(
    columns: &[Column; 5],
    workspace: WorkspaceId,
    direction: Direction,
) -> Option<(BoardColumn, Option<WorkspaceId>)> {
    let (at, index) = position(columns, workspace)?;
    let column = columns.get(at)?;
    let cards: Vec<WorkspaceId> = column.workspaces().collect();
    let kind = column.kind;
    match direction {
        Direction::Up => Some((kind, Some(*cards.get(index.checked_sub(1)?)?))),
        Direction::Down => {
            cards.get(index + 1)?;
            Some((kind, cards.get(index + 2).copied()))
        }
        Direction::Left | Direction::Right => {
            let next = match direction {
                Direction::Left => at.checked_sub(1)?,
                _ => Some(at + 1).filter(|next| *next < columns.len())?,
            };
            let column = columns.get(next)?;
            let there: Vec<WorkspaceId> = column.workspaces().collect();
            Some((column.kind, there.get(index).copied()))
        }
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_client::WorkspacesEvent;
    use ensemblr_core::BoardColumn;

    use super::{
        CardRef, Column, Direction, before, columns, drop_index, expanded, expanded_width,
        is_expanded, keyboard_move, step,
    };
    use crate::model::workspaces::testing::{project, project_id, workspace, workspace_id};
    use crate::model::workspaces::{Everything, Store};

    #[test]
    fn the_expanded_column_count_follows_the_design_table() {
        // Window, panel inner width, expanded, column width.
        for (window, inner, count, width) in [
            (960., 700., 3, 212.),
            (1280., 1020., 3, 225.),
            (1440., 1180., 5, 220.),
            (1920., 1660., 5, 316.),
            (2560., 2300., 5, 444.),
        ] {
            assert_eq!(expanded(inner), count, "at {window}");
            assert!(
                (expanded_width(inner, count) - width).abs() < 1.,
                "at {window}: {}",
                expanded_width(inner, count)
            );
        }
    }

    #[test]
    fn revealing_a_well_scrolls_it_wholly_into_view_and_no_further() {
        use super::reveal;
        // A view 700 wide at the start: a well from 500 to 712 needs 28 more.
        assert!((reveal(0., 700., (500., 212.), 400.) - 28.).abs() < 0.01);
        // One in view stays put.
        assert!((reveal(100., 700., (300., 212.), 400.) - 100.).abs() < 0.01);
        // One to the left scrolls back to it, padding and all.
        assert!((reveal(300., 700., (16., 212.), 400.)).abs() < 0.01);
        // Never past the end.
        assert!((reveal(0., 700., (900., 132.), 280.) - 280.).abs() < 0.01);
    }

    #[test]
    fn five_wells_overflow_the_narrowest_board_only() {
        use super::{content_width, widths_for};
        assert!(content_width(&widths_for(700.)) > 700.);
        assert!(content_width(&widths_for(1180.)) <= 1180.);
        assert!(content_width(&widths_for(2300.)) <= 2300.);
    }

    #[test]
    fn canceled_collapses_first_then_done() {
        assert!(is_expanded(BoardColumn::Done, 4));
        assert!(!is_expanded(BoardColumn::Canceled, 4));
        assert!(!is_expanded(BoardColumn::Done, 3));
        assert!(is_expanded(BoardColumn::InReview, 3));
    }

    #[test]
    fn cards_sort_by_rank_then_id_and_the_never_moved_first() {
        let mut store = Store::default();
        let mut a = workspace(1, 1, "A");
        a.rank = "V".to_owned();
        let b = workspace(2, 1, "B");
        let mut c = workspace(3, 2, "C");
        c.rank = "F".to_owned();
        let mut done = workspace(4, 1, "D");
        done.column = BoardColumn::Done;
        store.reset(Everything {
            projects: vec![project(1, "ensemblr"), project(2, "concierge")],
            workspaces: vec![a, b, c, done],
            ..Everything::default()
        });

        let columns = columns(&store, "", None);
        assert_eq!(
            columns[1].cards,
            [
                CardRef::Workspace(workspace_id(2)),
                CardRef::Workspace(workspace_id(3)),
                CardRef::Workspace(workspace_id(1))
            ]
        );
        assert_eq!(columns[3].cards, [CardRef::Workspace(workspace_id(4))]);
        let faceted = super::columns(&store, "", Some(project_id(2)));
        assert_eq!(faceted[1].cards, [CardRef::Workspace(workspace_id(3))]);
        store.apply(WorkspacesEvent::WorkspaceRemoved(workspace_id(3)));
        assert_eq!(super::columns(&store, "", None)[1].cards.len(), 2);
    }

    #[test]
    fn issue_cards_come_after_the_backlogs_workspaces_and_only_there() {
        let mut store = Store::default();
        store.reset(Everything {
            projects: vec![project(1, "ensemblr")],
            workspaces: vec![{
                let mut waiting = workspace(1, 1, "A");
                waiting.column = BoardColumn::Backlog;
                waiting
            }],
            ..Everything::default()
        });

        let board = super::with_issues(columns(&store, "", None), &[2, 0]);

        assert_eq!(
            board[0].cards,
            [
                CardRef::Workspace(workspace_id(1)),
                CardRef::Issue(2),
                CardRef::Issue(0)
            ]
        );
        assert_eq!(board[0].workspaces().collect::<Vec<_>>(), [workspace_id(1)]);
        assert_eq!(board[0].issues().collect::<Vec<_>>(), [2, 0]);
        assert!(
            board[1..]
                .iter()
                .all(|column| column.issues().next().is_none())
        );
    }

    #[test]
    fn a_drop_lands_at_the_nearest_gap() {
        // Cards of different heights: the gaps fall between their middles.
        let middles = [f32::NEG_INFINITY, 40., 140., 300.];
        for (position, expected) in [(-10., 1), (39., 1), (41., 2), (299., 3), (10_000., 4)] {
            assert_eq!(drop_index(position, &middles), expected, "{position}");
        }
        let cards = [workspace_id(1), workspace_id(2)];
        assert_eq!(before(&cards, 1), Some(workspace_id(2)));
        assert_eq!(before(&cards, 2), None);
    }

    fn board() -> [Column; 5] {
        let column = |kind, ids: &[u128]| Column {
            kind,
            cards: ids
                .iter()
                .map(|n| CardRef::Workspace(workspace_id(*n)))
                .collect(),
        };
        [
            column(BoardColumn::Backlog, &[1, 2]),
            column(BoardColumn::InProgress, &[]),
            column(BoardColumn::InReview, &[3, 4, 5]),
            column(BoardColumn::Done, &[]),
            column(BoardColumn::Canceled, &[]),
        ]
    }

    #[test]
    fn the_selection_skips_empty_columns_and_keeps_its_height() {
        let board = board();
        assert_eq!(step(&board, None, Direction::Down), Some(workspace_id(1)));
        assert_eq!(
            step(&board, Some(workspace_id(2)), Direction::Right),
            Some(workspace_id(4))
        );
        assert_eq!(
            step(&board, Some(workspace_id(5)), Direction::Left),
            Some(workspace_id(2))
        );
        assert_eq!(step(&board, Some(workspace_id(3)), Direction::Up), None);
        assert_eq!(step(&board, Some(workspace_id(3)), Direction::Right), None);
    }

    #[test]
    fn keyboard_moves_name_the_card_they_go_before() {
        let board = board();
        assert_eq!(
            keyboard_move(&board, workspace_id(4), Direction::Up),
            Some((BoardColumn::InReview, Some(workspace_id(3))))
        );
        assert_eq!(
            keyboard_move(&board, workspace_id(3), Direction::Down),
            Some((BoardColumn::InReview, Some(workspace_id(5))))
        );
        assert_eq!(
            keyboard_move(&board, workspace_id(4), Direction::Down),
            Some((BoardColumn::InReview, None))
        );
        assert_eq!(
            keyboard_move(&board, workspace_id(5), Direction::Down),
            None
        );
        assert_eq!(
            keyboard_move(&board, workspace_id(2), Direction::Right),
            Some((BoardColumn::InProgress, None))
        );
        assert_eq!(
            keyboard_move(&board, workspace_id(1), Direction::Left),
            None
        );
    }
}
