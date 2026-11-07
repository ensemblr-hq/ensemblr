//! The Board's words: column names, empty wells, the card's line 3 (phase
//! 7, Builder B).

use ensemblr_core::BoardColumn;

/// A column's name.
pub(crate) const fn column(column: BoardColumn) -> &'static str {
    match column {
        BoardColumn::Backlog => "Backlog",
        BoardColumn::InProgress => "In progress",
        BoardColumn::InReview => "In review",
        BoardColumn::Done => "Done",
        BoardColumn::Canceled => "Canceled",
    }
}

/// What an empty column says in its dashed box.
pub(crate) const fn empty(column: BoardColumn) -> &'static str {
    match column {
        BoardColumn::Backlog => "Nothing waiting to start.",
        BoardColumn::InProgress => "Nothing in progress.",
        BoardColumn::InReview => "Nothing in review.",
        BoardColumn::Done => "Nothing done yet.",
        BoardColumn::Canceled => "Nothing canceled.",
    }
}

/// The column navigator, shown where the columns don't all fit.
pub(crate) const COLUMNS: &str = "Columns";
/// The one menu a narrow Board folds its issue view, team and columns into.
pub(crate) const FILTERS: &str = "Filters";
/// The column navigator's tooltip.
pub(crate) const COLUMNS_TIP: &str = "Go to a column";

/// A paged Board's rail: how many columns lie past it.
pub(crate) fn more_columns(count: usize) -> String {
    format!("+{count}")
}

/// A paged Board's rail's tooltip: the columns it shows next.
pub(crate) fn more_columns_tip(names: &[&str]) -> String {
    format!("Show {}", names.join(", "))
}

/// The toolbar's filter placeholder.
pub(crate) const FILTER_PLACEHOLDER: &str = "Filter cards";
/// The project facet with none chosen.
pub(crate) const ALL_PROJECTS: &str = "All projects";
/// The toolbar's one primary button.
pub(crate) const NEW_WORKSPACE: &str = "New workspace";
/// A filter that matches no card.
pub(crate) const NO_MATCHES: &str = "No cards match.";
