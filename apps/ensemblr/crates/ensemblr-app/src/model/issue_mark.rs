//! Which mark an issue's state and a Board column's header draw: one set
//! for both, so an issue reads like the column it would sit in (ADR 0148).
//! The marks themselves are `ensemblr_ui::status_mark`'s.

use ensemblr_core::BoardColumn;
use ensemblr_core::integrations::{IssueState, TrackerIssue};
pub(crate) use ensemblr_ui::status_mark::IssueShape;

use crate::strings::integrations::linear as words;

/// The mark on `column`'s header.
pub(crate) const fn column_shape(column: BoardColumn) -> IssueShape {
    match column {
        BoardColumn::Backlog => IssueShape::Backlog,
        BoardColumn::InProgress => IssueShape::Started,
        BoardColumn::InReview => IssueShape::InReview,
        BoardColumn::Done => IssueShape::Done,
        BoardColumn::Canceled => IssueShape::Canceled,
    }
}

/// The mark of an issue in workflow type `state` whose state is named
/// `name`. Linear has no review type: a started state whose name says
/// review (`In Review`) is the In review column's.
pub(crate) fn issue_shape(state: IssueState, name: &str) -> IssueShape {
    match state {
        IssueState::Triage => IssueShape::Triage,
        IssueState::Backlog => IssueShape::Backlog,
        IssueState::Unstarted | IssueState::Open => IssueShape::Todo,
        IssueState::Started if name.to_lowercase().contains("review") => IssueShape::InReview,
        IssueState::Started => IssueShape::Started,
        IssueState::Completed => IssueShape::Done,
        IssueState::Canceled => IssueShape::Canceled,
    }
}

/// `issue`'s mark.
pub(crate) fn of_issue(issue: &TrackerIssue) -> IssueShape {
    issue_shape(issue.state, &issue.state_name)
}

/// Returns the name the state of `issue` goes by: Linear's own, or, for a
/// GitHub or GitLab issue or a row cached before names were kept, its workflow
/// type's. Without a name, a completed or canceled state is Closed.
pub(crate) fn state_label(issue: &TrackerIssue) -> &str {
    if !issue.state_name.is_empty() {
        &issue.state_name
    } else if issue.state.is_terminal() {
        crate::strings::integrations::forge_issues::CLOSED.get()
    } else {
        words::state(issue.state)
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_core::BoardColumn;
    use ensemblr_core::integrations::IssueState;

    use super::{IssueShape, column_shape, issue_shape};

    #[test]
    fn an_issue_reads_like_the_column_it_would_sit_in() {
        assert_eq!(
            issue_shape(IssueState::Backlog, "Backlog"),
            column_shape(BoardColumn::Backlog)
        );
        assert_eq!(
            issue_shape(IssueState::Started, "In Progress"),
            column_shape(BoardColumn::InProgress)
        );
        assert_eq!(
            issue_shape(IssueState::Started, "In Review"),
            column_shape(BoardColumn::InReview)
        );
        assert_eq!(
            issue_shape(IssueState::Completed, "Done"),
            column_shape(BoardColumn::Done)
        );
        assert_eq!(
            issue_shape(IssueState::Canceled, "Duplicate"),
            column_shape(BoardColumn::Canceled)
        );
    }

    #[test]
    fn only_a_started_state_named_for_review_is_in_review() {
        assert_eq!(
            issue_shape(IssueState::Started, "code review"),
            IssueShape::InReview
        );
        assert_eq!(issue_shape(IssueState::Started, ""), IssueShape::Started);
        assert_eq!(
            issue_shape(IssueState::Unstarted, "Ready for review"),
            IssueShape::Todo
        );
        assert_eq!(issue_shape(IssueState::Open, ""), IssueShape::Todo);
    }
}
