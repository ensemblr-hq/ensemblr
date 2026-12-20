//! Linear workflow rules behind the Tracker seam.

use ensemblr_core::integrations::{IssueState, WorkflowState};

/// The state of Linear's workflow type `kind`; `None` for one it
/// doesn't know, which every rule treats as unsafe.
pub(super) fn of_linear(kind: &str) -> Option<IssueState> {
    Some(match kind {
        "triage" => IssueState::Triage,
        "backlog" => IssueState::Backlog,
        "unstarted" => IssueState::Unstarted,
        "started" => IssueState::Started,
        "completed" => IssueState::Completed,
        "canceled" => IssueState::Canceled,
        _ => return None,
    })
}

/// The state a merge moves a team's issue to: a completed one, the one
/// named Done if there is one, else the first by position.
#[must_use]
pub(super) fn completed_state(states: &[WorkflowState]) -> Option<&WorkflowState> {
    let completed = states.iter().filter(|state| state.kind == "completed");
    completed
        .clone()
        .find(|state| state.name.eq_ignore_ascii_case("done"))
        .or_else(|| completed.min_by(|a, b| a.position.total_cmp(&b.position)))
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Builds a workflow state from `name`, `kind` and `position`; returns the test state.
    fn state(name: &str, kind: &str, position: f64) -> WorkflowState {
        WorkflowState {
            id: name.to_lowercase(),
            name: name.to_owned(),
            kind: kind.to_owned(),
            position,
        }
    }

    /// Checks completed-state selection; takes no inputs and returns nothing.
    #[test]
    fn the_completed_state_is_done_else_the_first_completed_one() {
        let states = [
            state("Shipped", "completed", 2.0),
            state("Done", "completed", 3.0),
            state("Canceled", "canceled", 1.0),
        ];
        assert_eq!(completed_state(&states).unwrap().name, "Done");
        let without_done = [
            state("Shipped", "completed", 2.0),
            state("Released", "completed", 1.0),
        ];
        assert_eq!(completed_state(&without_done).unwrap().name, "Released");
        assert!(completed_state(&[state("Todo", "unstarted", 0.0)]).is_none());
    }

    /// Checks terminal and unknown workflow types; takes no inputs and returns nothing.
    #[test]
    fn only_completed_and_canceled_are_terminal_and_unknown_types_are_none() {
        assert!(of_linear("completed").unwrap().is_terminal());
        assert!(of_linear("canceled").unwrap().is_terminal());
        assert!(!of_linear("started").unwrap().is_terminal());
        assert_eq!(of_linear("paused"), None);
    }
}
