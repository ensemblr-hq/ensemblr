//! The Board's words: column names, empty wells, the card's line 3 (phase
//! 7, Builder B), from the catalogue's `board.ftl`.

use ensemblr_core::BoardColumn;
use ensemblr_lang::Msg;

use crate::strings::{msg, tr, tr_with};

/// A column's name.
pub(crate) fn column(column: BoardColumn) -> &'static str {
    match column {
        BoardColumn::Backlog => tr("board-column-backlog"),
        BoardColumn::InProgress => tr("board-column-in-progress"),
        BoardColumn::InReview => tr("board-column-in-review"),
        BoardColumn::Done => tr("board-column-done"),
        BoardColumn::Canceled => tr("board-column-canceled"),
    }
}

/// What an empty column says in its dashed box.
pub(crate) fn empty(column: BoardColumn) -> &'static str {
    match column {
        BoardColumn::Backlog => tr("board-empty-backlog"),
        BoardColumn::InProgress => tr("board-empty-in-progress"),
        BoardColumn::InReview => tr("board-empty-in-review"),
        BoardColumn::Done => tr("board-empty-done"),
        BoardColumn::Canceled => tr("board-empty-canceled"),
    }
}

/// The column navigator, shown where the columns don't all fit.
pub(crate) const COLUMNS: Msg = msg("board-columns");
/// The one menu a narrow Board folds its issue view, team and columns into.
pub(crate) const FILTERS: Msg = msg("board-filters");
/// The column navigator's tooltip.
pub(crate) const COLUMNS_TIP: Msg = msg("board-columns-tip");

/// The toolbar's filter placeholder.
pub(crate) const FILTER_PLACEHOLDER: Msg = msg("board-filter-placeholder");
/// The project facet with none chosen.
pub(crate) const ALL_PROJECTS: Msg = msg("board-all-projects");
/// The toolbar's one primary button.
pub(crate) const NEW_WORKSPACE: Msg = msg("board-new-workspace");
/// A filter that matches no card.
pub(crate) const NO_MATCHES: Msg = msg("board-no-matches");
/// The pickup mark's tooltip, naming the pickup.
pub(crate) fn pickup_tip(pickup: &str) -> String {
    tr_with("board-pickup-tip", &[("pickup", pickup.into())])
}

/// The Filters button while only pickups' Workspaces show.
pub(crate) const FILTERS_PICKUPS: Msg = msg("board-filters-pickups");
/// The Filters menu's heading over which Workspaces show.
pub(crate) const WORKSPACES: Msg = msg("board-workspaces");
/// Every Workspace and issue.
pub(crate) const WORKSPACES_ALL: Msg = msg("board-workspaces-all");
/// Only the Workspaces pickups started.
pub(crate) const WORKSPACES_PICKUPS: Msg = msg("board-workspaces-pickups");

/// What a Backlog issue's card says while `workspace`'s batch holds it.
pub(crate) fn issue_held(workspace: &str) -> String {
    tr_with("board-issue-held", &[("workspace", workspace.into())])
}

/// A held issue's menu row that opens the Workspace holding it.
pub(crate) fn issue_open(workspace: &str) -> String {
    tr_with("board-issue-open", &[("workspace", workspace.into())])
}
