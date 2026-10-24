//! The Board's words: column names, empty wells, the card's line 3 (phase
//! 7, Builder B).

use ensemblr_client::ChangeTotals;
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

/// The toolbar's filter placeholder.
pub(crate) const FILTER_PLACEHOLDER: &str = "Filter cards";
/// The project facet with none chosen.
pub(crate) const ALL_PROJECTS: &str = "All projects";
/// The toolbar's one primary button.
pub(crate) const NEW_WORKSPACE: &str = "New workspace";
/// A filter that matches no card.
pub(crate) const NO_MATCHES: &str = "No cards match.";

/// A card's change stats: `+412 −38`, a zero side left out, a dash before
/// they are known (the design language, §2.4).
pub(crate) fn changes(changes: Option<&ChangeTotals>) -> String {
    match changes {
        None => "\u{2014}".to_owned(),
        Some(totals) if totals.added == 0 && totals.removed == 0 => "\u{00b1}0".to_owned(),
        Some(totals) => {
            let added = (totals.added > 0).then(|| format!("+{}", totals.added));
            let removed = (totals.removed > 0).then(|| format!("\u{2212}{}", totals.removed));
            [added, removed]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join(" ")
        }
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_client::ChangeTotals;

    use super::changes;

    fn totals(added: u64, removed: u64) -> ChangeTotals {
        ChangeTotals {
            files: 3,
            added,
            removed,
            ahead: 1,
            behind: 0,
        }
    }

    #[test]
    fn stats_leave_out_a_zero_side_and_dash_the_unknown() {
        assert_eq!(changes(Some(&totals(412, 38))), "+412 \u{2212}38");
        assert_eq!(changes(Some(&totals(188, 0))), "+188");
        assert_eq!(changes(Some(&totals(0, 7))), "\u{2212}7");
        assert_eq!(changes(Some(&totals(0, 0))), "\u{00b1}0");
        assert_eq!(changes(None), "\u{2014}");
    }
}
