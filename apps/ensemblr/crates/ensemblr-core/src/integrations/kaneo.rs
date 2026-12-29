//! Kaneo's columns, directive targets and repository claims (ADR 0254).
use super::IssueState;
use serde::{Deserialize, Serialize};

/// A column as the daemon's metadata describes it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KaneoColumn {
    /// Opaque id used for edits.
    pub id: String,
    /// Stable state slug.
    pub slug: String,
    /// Board order.
    pub position: f64,
    /// Whether Kaneo marks it final.
    pub is_final: bool,
}

/// The pure state rules used by reads, directives and close-out.
#[derive(Debug)]
pub struct KaneoStates;

/// A repository claim: a project key (case insensitive) or an exact id.
pub type KaneoProjectClaim = String;

impl KaneoStates {
    /// Maps `slug` and `is_final` to the shared issue state. A custom column
    /// with the word `triage` between the dashes of its slug is triage.
    #[must_use]
    pub fn state(slug: &str, is_final: bool) -> IssueState {
        match slug {
            "canceled" | "cancelled" | "duplicate" | "archived" => IssueState::Canceled,
            _ if is_final => IssueState::Completed,
            "planned" => IssueState::Backlog,
            "to-do" => IssueState::Unstarted,
            "done" => IssueState::Completed,
            _ if slug.split('-').any(|word| word == "triage") => IssueState::Triage,
            _ => IssueState::Started,
        }
    }

    /// Selects the work-start target from `columns`, preferring in-progress.
    #[must_use]
    pub fn started(columns: &[KaneoColumn]) -> Option<&KaneoColumn> {
        columns
            .iter()
            .filter(|c| !c.is_final && Self::state(&c.slug, c.is_final) == IssueState::Started)
            .min_by(|a, b| {
                (a.slug != "in-progress")
                    .cmp(&(b.slug != "in-progress"))
                    .then_with(|| a.position.total_cmp(&b.position))
            })
    }

    /// Selects in-review from `columns`, or returns none when absent or final.
    #[must_use]
    pub fn review(columns: &[KaneoColumn]) -> Option<&KaneoColumn> {
        columns
            .iter()
            .filter(|c| c.slug == "in-review" && !c.is_final)
            .min_by(|a, b| a.position.total_cmp(&b.position))
    }

    /// Selects the first final column in `columns` for close-out.
    #[must_use]
    pub fn completed(columns: &[KaneoColumn]) -> Option<&KaneoColumn> {
        columns
            .iter()
            .filter(|c| c.is_final && Self::state(&c.slug, c.is_final) == IssueState::Completed)
            .min_by(|a, b| a.position.total_cmp(&b.position))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Verifies slugs and custom final columns follow adr 0254; takes no inputs and returns nothing.
    #[test]
    fn slugs_and_custom_final_columns_follow_adr_0254() {
        for (slug, final_column, expected) in [
            ("planned", false, IssueState::Backlog),
            ("planned", true, IssueState::Completed),
            ("in-review", true, IssueState::Completed),
            ("to-do", false, IssueState::Unstarted),
            ("in-progress", false, IssueState::Started),
            ("in-review", false, IssueState::Started),
            ("done", false, IssueState::Completed),
            ("archived", false, IssueState::Canceled),
            ("canceled", true, IssueState::Canceled),
            ("cancelled", false, IssueState::Canceled),
            ("duplicate", true, IssueState::Canceled),
            ("shipped", true, IssueState::Completed),
            ("waiting", false, IssueState::Started),
            ("needs-triage", false, IssueState::Triage),
            ("triage", false, IssueState::Triage),
            ("needs-triage", true, IssueState::Completed),
            ("triaged", false, IssueState::Started),
        ] {
            assert_eq!(KaneoStates::state(slug, final_column), expected);
        }
    }

    /// Verifies targets prefer slugs and fall back in board order; takes no inputs and returns nothing.
    #[test]
    fn targets_prefer_slugs_and_fall_back_in_board_order() {
        let columns = [
            KaneoColumn {
                id: "cancel".into(),
                slug: "canceled".into(),
                position: -1.0,
                is_final: true,
            },
            KaneoColumn {
                id: "wait".into(),
                slug: "waiting".into(),
                position: 0.0,
                is_final: false,
            },
            KaneoColumn {
                id: "work".into(),
                slug: "in-progress".into(),
                position: 2.0,
                is_final: false,
            },
            KaneoColumn {
                id: "ship".into(),
                slug: "shipped".into(),
                position: 3.0,
                is_final: true,
            },
        ];
        assert_eq!(
            KaneoStates::started(&columns).map(|c| c.id.as_str()),
            Some("work")
        );
        assert!(KaneoStates::review(&columns).is_none());
        assert_eq!(
            KaneoStates::completed(&columns).map(|c| c.id.as_str()),
            Some("ship")
        );
        assert_eq!(
            KaneoStates::started(&columns[1..2]).map(|c| c.id.as_str()),
            Some("wait")
        );
    }
    /// Verifies a triage column is never the work-start target; takes no inputs and returns nothing.
    #[test]
    fn a_triage_column_is_never_the_started_target() {
        let column = |id: &str, slug: &str, position| KaneoColumn {
            id: id.into(),
            slug: slug.into(),
            position,
            is_final: false,
        };
        let columns = [
            column("sort", "needs-triage", 0.0),
            column("wait", "waiting", 1.0),
        ];
        assert_eq!(
            KaneoStates::started(&columns).map(|c| c.id.as_str()),
            Some("wait")
        );
        assert!(KaneoStates::started(&columns[..1]).is_none());
    }

    /// Verifies fractional column order and the optional review target; takes no inputs and returns nothing.
    #[test]
    fn fractional_positions_and_review_targets_are_preserved() {
        let columns = [
            KaneoColumn {
                id: "later".into(),
                slug: "waiting".into(),
                position: 0.75,
                is_final: false,
            },
            KaneoColumn {
                id: "earlier".into(),
                slug: "blocked".into(),
                position: 0.25,
                is_final: false,
            },
            KaneoColumn {
                id: "review".into(),
                slug: "in-review".into(),
                position: 1.5,
                is_final: false,
            },
        ];
        assert_eq!(
            KaneoStates::started(&columns).map(|c| c.id.as_str()),
            Some("earlier")
        );
        assert_eq!(
            KaneoStates::review(&columns).map(|c| c.id.as_str()),
            Some("review")
        );
    }
}
