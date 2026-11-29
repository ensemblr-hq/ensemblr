//! The words of the marks a Session's live work leaves on its chat tab and
//! its Agents row (phase 22), from the catalogue's `activity_marks.ftl`.

use crate::model::activity_marks::Marks;
use crate::strings::{tr, tr_with};

/// The tip of a mark: what runs and what is set, one line each.
pub(crate) fn tip(marks: Marks) -> String {
    let mut lines = Vec::new();
    if marks.tasks > 0 {
        lines.push(tr_with(
            "activity-marks-tasks",
            &[("count", marks.tasks.into())],
        ));
    }
    if marks.goal {
        lines.push(tr("activity-marks-goal").to_owned());
    }
    if marks.stale {
        lines.push(tr("activity-marks-stale").to_owned());
    }
    lines.join("\n")
}

/// The tip of the mark inside "N more": the counts are the hidden chats'
/// together, so it says so.
pub(crate) fn hidden_tip(marks: Marks) -> String {
    tr_with("activity-marks-hidden", &[("tip", tip(marks).into())])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tip_counts_tasks_and_names_the_goal() {
        let tip = tip(Marks {
            tasks: 2,
            goal: true,
            stale: false,
        });
        assert_eq!(tip, "2 background tasks running\nGoal active");
    }

    #[test]
    fn the_hidden_tip_says_whose_counts_they_are() {
        let tip = hidden_tip(Marks {
            tasks: 3,
            goal: false,
            stale: false,
        });
        assert_eq!(tip, "In the chats not shown:\n3 background tasks running");
    }
}
