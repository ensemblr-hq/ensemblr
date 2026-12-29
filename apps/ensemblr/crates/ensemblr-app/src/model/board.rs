//! The Board's columns from the summaries, sorted by `(rank, id)`, and how
//! many columns fit expanded (the design language, §3.4; phase 7,
//! Builder B). The app keeps no Board order of its own (ADR 0105).

use ensemblr_client::{WorkspacePickup, WorkspaceSummary};
use ensemblr_core::forge::ForgeIssue;
use ensemblr_core::integrations::{TrackerIssue, TrackerKey};
use ensemblr_core::{BoardColumn, WorkspaceId};

use crate::model::project::AppProject;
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

/// What dropping a Tracker issue does in a column.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum IssueDrop {
    /// Start a Workspace in In progress.
    Create,
    /// Dismiss the issue from the Backlog.
    Dismiss,
}

/// Returns the outcome of dropping an issue on `column`, if it accepts issues.
pub(crate) const fn issue_drop(column: BoardColumn) -> Option<IssueDrop> {
    match column {
        BoardColumn::InProgress => Some(IssueDrop::Create),
        BoardColumn::Canceled => Some(IssueDrop::Dismiss),
        BoardColumn::Backlog | BoardColumn::InReview | BoardColumn::Done => None,
    }
}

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
/// `filter` and belong to `facet` (a clone of it on any Environment) when one
/// is chosen. The store holds every Ready Environment's, so one Board lists
/// them all.
pub(crate) fn columns(store: &Store, filter: &str, facet: Option<&AppProject>) -> [Column; 5] {
    COLUMNS.map(|kind| {
        let mut cards: Vec<_> = store
            .live()
            .filter(|workspace| workspace.column == kind)
            .filter(|workspace| facet.is_none_or(|facet| facet.holds(workspace.project)))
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

/// `columns` with only the cards of Workspaces a pickup started, as `store`
/// says; no Tracker issue's card stays.
pub(crate) fn started_by_pickups(columns: [Column; 5], store: &Store) -> [Column; 5] {
    columns.map(|column| Column {
        kind: column.kind,
        cards: column
            .cards
            .into_iter()
            .filter(|card| {
                matches!(card, CardRef::Workspace(id)
                    if store.workspace(*id).is_some_and(|summary| summary.pickup.is_some()))
            })
            .collect(),
    })
}

/// Whether `workspace` holds its issues, its own and its batch's: it doesn't
/// once its start was interrupted and it has no Session.
pub(crate) fn holds_issues(workspace: &WorkspaceSummary) -> bool {
    !workspace
        .pickup
        .as_ref()
        .is_some_and(|pickup| pickup.released)
}

/// The Workspace among `live`, the live ones of every Machine, whose pickup
/// batch holds `issue`, a forge's with its own `id` when known; the lowest id
/// when several do.
pub(crate) fn holder<'a>(
    live: impl Iterator<Item = &'a WorkspaceSummary>,
    issue: &TrackerIssue,
    id: Option<&str>,
) -> Option<&'a WorkspaceSummary> {
    live.filter(|workspace| {
        holds_issues(workspace)
            && workspace
                .pickup
                .as_ref()
                .is_some_and(|pickup| holds(pickup, issue, id))
    })
    .min_by_key(|workspace| workspace.id)
}

/// Whether the batch of `pickup` holds `issue`, a forge's with its own `id`
/// when known.
///
/// # Remarks
///
/// A forge's id outlives a rename of the repository, and tells the issue from
/// one that has its repository's old name and its number now. So the names
/// decide only while the batch's page, or `issue`, has no id.
fn holds(pickup: &WorkspacePickup, issue: &TrackerIssue, id: Option<&str>) -> bool {
    let asked = matches!(
        issue.key,
        TrackerKey::Github { .. } | TrackerKey::Gitlab { .. }
    )
    .then(|| ForgeIssue::new(&issue.url, id.map(str::to_owned)))
    .flatten();
    let named = || {
        pickup
            .issues
            .iter()
            .any(|held| same_issue(held, &issue.key))
    };
    let Some(asked) = asked else {
        return named();
    };
    let pages: Vec<(ForgeIssue, bool)> = pickup
        .pages
        .iter()
        .filter_map(|page| {
            let held = ForgeIssue::new(&page.url, page.id.clone())?;
            (held.number() == asked.number()).then_some((held, page.id.is_some()))
        })
        .collect();
    let told_by_id = id.is_some() && !pages.is_empty() && pages.iter().all(|(_, known)| *known);
    pages.iter().any(|(held, _)| held.is(&asked)) || (!told_by_id && named())
}

/// Whether `a` and `b` name one issue: a forge reads a repository's name
/// without regard to case, every other part is exact.
fn same_issue(a: &TrackerKey, b: &TrackerKey) -> bool {
    match (a, b) {
        (
            TrackerKey::Github { repo, number },
            TrackerKey::Github {
                repo: other,
                number: others,
            },
        )
        | (
            TrackerKey::Gitlab { repo, iid: number },
            TrackerKey::Gitlab {
                repo: other,
                iid: others,
            },
        ) => number == others && repo.eq_ignore_ascii_case(other),
        _ => a == b,
    }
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

/// The columns a Board too narrow for its wells shows: whole ones only,
/// side by side; the column picker over them names every column.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Page {
    /// The first column shown, an index into [`COLUMNS`].
    pub(crate) first: usize,
    /// How many are shown.
    pub(crate) count: usize,
    /// Each shown column's width.
    pub(crate) width: f32,
}

impl Page {
    /// How many columns lie past the left edge, and past the right.
    pub(crate) fn hidden(&self) -> (usize, usize) {
        (self.first, COLUMNS.len() - self.first - self.count)
    }

    /// Whether the column at `at` is shown.
    pub(crate) fn shows(&self, at: usize) -> bool {
        (self.first..self.first + self.count).contains(&at)
    }

    /// The first column of the page that shows `at`, moving as little as
    /// it can.
    pub(crate) fn revealing(&self, at: usize) -> usize {
        if at < self.first {
            at
        } else if at >= self.first + self.count {
            at + 1 - self.count
        } else {
            self.first
        }
    }
}

/// The paged layout of a Board `panel_inner` wide starting at column
/// `first`, or `None` where three expanded wells and two collapsed ones
/// fit and the Board shows all five. A page holds as many whole columns
/// as fit at least [`EXPANDED_MIN`] wide, one at least, and shares the
/// room between them.
pub(crate) fn page(panel_inner: f32, first: usize) -> Option<Page> {
    let all = 3. * EXPANDED_MIN + 2. * COLLAPSED + 4. * GAP + 2. * PADDING;
    if panel_inner >= all {
        return None;
    }
    let room = panel_inner - 2. * PADDING;
    let count = (1..COLUMNS.len())
        .rev()
        .find(|n| {
            let n = float(*n);
            n * EXPANDED_MIN + (n - 1.) * GAP <= room
        })
        .unwrap_or(1);
    let first = first.min(COLUMNS.len() - count);
    let n = float(count);
    let width = ((room - (n - 1.) * GAP) / n).floor();
    Some(Page {
        first,
        count,
        width,
    })
}

/// A small count as a width factor.
pub(crate) fn float(n: usize) -> f32 {
    f32::from(u16::try_from(n).unwrap_or(u16::MAX))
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

/// `before`, as the daemon of the moving card can place it: the first
/// card from `before` on in `order` that `same_daemon` holds, or `None`
/// (last) when none does. Another Environment's card means nothing to it.
pub(crate) fn before_on_its_daemon(
    order: impl Iterator<Item = WorkspaceId>,
    before: WorkspaceId,
    same_daemon: impl Fn(WorkspaceId) -> bool,
) -> Option<WorkspaceId> {
    order
        .skip_while(|card| *card != before)
        .find(|card| same_daemon(*card))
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
/// `None` at an edge. Up and down step past the neighbours `same_daemon`
/// holds: another Environment's card is no place its daemon can order it.
pub(crate) fn keyboard_move(
    columns: &[Column; 5],
    workspace: WorkspaceId,
    direction: Direction,
    same_daemon: impl Fn(WorkspaceId) -> bool,
) -> Option<(BoardColumn, Option<WorkspaceId>)> {
    let (at, index) = position(columns, workspace)?;
    let column = columns.get(at)?;
    let kind = column.kind;
    let cards: Vec<WorkspaceId> = column
        .workspaces()
        .filter(|card| *card == workspace || same_daemon(*card))
        .collect();
    let index = match direction {
        Direction::Up | Direction::Down => cards.iter().position(|card| *card == workspace)?,
        Direction::Left | Direction::Right => index,
    };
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
    use ensemblr_client::{IssuePage, WorkspacesEvent};
    use ensemblr_core::BoardColumn;
    use ensemblr_core::integrations::{KaneoOrganizationId, TrackerIssue, TrackerKey};

    use super::{
        CardRef, Column, Direction, before_on_its_daemon, columns, drop_index, expanded,
        expanded_width, is_expanded, keyboard_move, step,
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
    fn a_narrow_board_pages_whole_columns_and_a_wide_one_shows_all_five() {
        use super::{COLUMNS, GAP, PADDING, float, page};
        assert_eq!(page(1020., 0), None);
        assert_eq!(page(2300., 3), None);
        for inner in [560., 650., 700., 800., 979.] {
            for first in 0..COLUMNS.len() {
                let page = page(inner, first).expect("paged");
                let (left, right) = page.hidden();
                assert_eq!(left + page.count + right, COLUMNS.len());
                assert!(page.width >= 200., "{inner}: {}", page.width);
                let n = float(page.count);
                let used = n * page.width + (n - 1.) * GAP + 2. * PADDING;
                assert!(used <= inner, "{inner} from {first}: {used}");
                assert!(inner - used < n + 1., "{inner} from {first}: fills {used}");
            }
        }
        // The minimum window's Board shows two whole columns.
        assert_eq!(page(650., 0).map(|page| page.count), Some(2));
    }

    #[test]
    fn revealing_a_column_moves_the_page_as_little_as_it_can() {
        use super::page;
        let at = page(650., 0).expect("paged");
        assert_eq!(at.revealing(1), 0);
        assert_eq!(at.revealing(2), 1);
        assert_eq!(at.revealing(4), 3);
        let end = page(650., 9).expect("paged");
        assert_eq!(end.first, 3);
        assert_eq!(end.revealing(0), 0);
        assert!(end.shows(4) && !end.shows(2));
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
        let faceted = super::columns(
            &store,
            "",
            crate::model::project::of_store(&store)
                .iter()
                .find(|project| project.holds(project_id(2))),
        );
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

    /// Returns Workspace `n` of Project 1, started by the pickup `implement`
    /// with `issues`.
    fn picked(n: u128, issues: Vec<TrackerKey>) -> ensemblr_client::WorkspaceSummary {
        let mut summary = workspace(n, 1, "A");
        summary.pickup = Some(ensemblr_client::WorkspacePickup {
            automation: ensemblr_core::AutomationName::new("implement").expect("a name"),
            issues,
            pages: Vec::new(),
            released: false,
        });
        summary
    }

    #[test]
    fn a_released_batch_holds_nothing_and_an_older_one_hides_no_newer() {
        let key = github("acme/website", 7);
        let mut released = picked(2, vec![key.clone()]);
        released.pickup.as_mut().expect("a pickup").released = true;
        let live = [released, picked(3, vec![key.clone()])];
        let holding = |live: &[ensemblr_client::WorkspaceSummary]| {
            super::holder(live.iter(), &issue(key.clone()), None).map(|workspace| workspace.id)
        };

        assert_eq!(holding(&live[..1]), None);
        assert_eq!(holding(&live), Some(workspace_id(3)));
    }

    /// Returns the issue `key` names, on the page its repository spells.
    fn issue(key: TrackerKey) -> TrackerIssue {
        let url = match &key {
            TrackerKey::Github { repo, number } => {
                format!("https://github.com/{repo}/issues/{number}")
            }
            _ => String::new(),
        };
        TrackerIssue {
            key,
            url,
            ..crate::ui::create_from::testing::github_issue(1, project_id(1))
        }
    }

    /// Returns the page of issue `number` of `repo`, with the forge's `id`.
    fn page(repo: &str, number: u64, id: Option<&str>) -> IssuePage {
        IssuePage {
            url: format!("https://github.com/{repo}/issues/{number}"),
            id: id.map(str::to_owned),
        }
    }

    /// Returns GitHub issue `number` of `repo`.
    fn github(repo: &str, number: u64) -> TrackerKey {
        TrackerKey::Github {
            repo: repo.to_owned(),
            number,
        }
    }

    #[test]
    fn a_held_issue_names_its_holder_whatever_the_repository_s_case() {
        let held = [picked(
            2,
            vec![github("Acme/Website", 7), github("acme/website", 7)],
        )];
        let holding =
            |key| super::holder(held.iter(), &issue(key), None).map(|workspace| workspace.id);
        assert_eq!(holding(github("acme/WEBSITE", 7)), Some(workspace_id(2)));
        assert_eq!(holding(github("acme/website", 8)), None);
        assert_eq!(
            holding(TrackerKey::Gitlab {
                repo: "acme/website".to_owned(),
                iid: 7
            }),
            None
        );
    }

    #[test]
    fn a_batch_holds_an_issue_of_a_renamed_repository_and_no_other_under_its_old_name() {
        let mut batch = picked(3, vec![github("acme/old", 7)]);
        let holds = |batch: &ensemblr_client::WorkspaceSummary, repo: &str, id: Option<&str>| {
            super::holder([batch].into_iter(), &issue(github(repo, 7)), id).is_some()
        };
        assert!(holds(&batch, "acme/old", Some("I_7")), "no page to ask");

        batch.pickup.as_mut().expect("a pickup").pages = vec![page("acme/old", 7, Some("I_7"))];
        assert!(holds(&batch, "acme/new", Some("I_7")), "renamed");
        assert!(!holds(&batch, "acme/old", Some("I_900")), "the name reused");
        assert!(holds(&batch, "acme/old", None), "a Backlog row has no id");
        assert!(!holds(&batch, "acme/new", None));

        batch.pickup.as_mut().expect("a pickup").pages = vec![page("acme/old", 7, None)];
        assert!(
            holds(&batch, "acme/old", Some("I_7")),
            "a batch without ids"
        );
    }

    #[test]
    fn a_kaneo_key_is_exact() {
        let key = |text: &str| TrackerKey::Kaneo {
            organization: KaneoOrganizationId::new("acme"),
            key: text.to_owned(),
        };
        let held = [picked(1, vec![key("WEB-1")])];
        assert!(super::holder(held.iter(), &issue(key("WEB-1")), None).is_some());
        assert!(super::holder(held.iter(), &issue(key("web-1")), None).is_none());
    }

    #[test]
    fn an_archived_holder_holds_nothing() {
        let mut archived = picked(1, vec![github("acme/website", 7)]);
        archived.lifecycle = ensemblr_core::Lifecycle::Archived;
        let mut store = Store::default();
        store.reset(Everything {
            projects: vec![project(1, "website")],
            workspaces: vec![archived],
            ..Everything::default()
        });
        assert!(super::holder(store.live(), &issue(github("acme/website", 7)), None).is_none());
    }

    #[test]
    fn the_pickups_filter_hides_issue_cards_and_unmarked_workspaces() {
        let mut store = Store::default();
        let mut marked = picked(1, Vec::new());
        marked.column = BoardColumn::Backlog;
        let mut unmarked = workspace(2, 1, "B");
        unmarked.column = BoardColumn::Backlog;
        store.reset(Everything {
            projects: vec![project(1, "website")],
            workspaces: vec![marked, unmarked],
            ..Everything::default()
        });

        let all = super::with_issues(columns(&store, "", None), &[0]);
        let filtered = super::started_by_pickups(all, &store);

        assert_eq!(filtered[0].cards, [CardRef::Workspace(workspace_id(1))]);
    }

    /// Cards of different heights: the gaps fall between their middles.
    #[test]
    fn a_drop_lands_at_the_nearest_gap() {
        let middles = [f32::NEG_INFINITY, 40., 140., 300.];
        for (position, expected) in [(-10., 1), (39., 1), (41., 2), (299., 3), (10_000., 4)] {
            assert_eq!(drop_index(position, &middles), expected, "{position}");
        }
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
            keyboard_move(&board, workspace_id(4), Direction::Up, |_| true),
            Some((BoardColumn::InReview, Some(workspace_id(3))))
        );
        assert_eq!(
            keyboard_move(&board, workspace_id(3), Direction::Down, |_| true),
            Some((BoardColumn::InReview, Some(workspace_id(5))))
        );
        assert_eq!(
            keyboard_move(&board, workspace_id(4), Direction::Down, |_| true),
            Some((BoardColumn::InReview, None))
        );
        assert_eq!(
            keyboard_move(&board, workspace_id(5), Direction::Down, |_| true),
            None
        );
        assert_eq!(
            keyboard_move(&board, workspace_id(2), Direction::Right, |_| true),
            Some((BoardColumn::InProgress, None))
        );
        assert_eq!(
            keyboard_move(&board, workspace_id(1), Direction::Left, |_| true),
            None
        );
    }

    #[test]
    fn keyboard_moves_up_and_down_step_past_another_environment_s_cards() {
        let board = board();
        // In review holds 3 and 5 here, and 4 from another Environment.
        let local = |card| card != workspace_id(4);
        assert_eq!(
            keyboard_move(&board, workspace_id(5), Direction::Up, local),
            Some((BoardColumn::InReview, Some(workspace_id(3))))
        );
        assert_eq!(
            keyboard_move(&board, workspace_id(3), Direction::Down, local),
            Some((BoardColumn::InReview, None))
        );
        assert_eq!(
            keyboard_move(&board, workspace_id(3), Direction::Up, local),
            None
        );
    }

    #[test]
    fn a_drop_before_another_environment_s_card_goes_before_its_own_next() {
        let order = || [1, 2, 3, 4].map(workspace_id).into_iter();
        let local = |card| card == workspace_id(1) || card == workspace_id(4);
        assert_eq!(
            before_on_its_daemon(order(), workspace_id(2), local),
            Some(workspace_id(4))
        );
        assert_eq!(
            before_on_its_daemon(order(), workspace_id(4), local),
            Some(workspace_id(4))
        );
        let only_first = |card| card == workspace_id(1);
        assert_eq!(
            before_on_its_daemon(order(), workspace_id(2), only_first),
            None
        );
    }
}
