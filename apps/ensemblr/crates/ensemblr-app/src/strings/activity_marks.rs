//! The words of the marks a Session's live work leaves on its chat tab and
//! its Agents row (phase 22).

use crate::model::activity_marks::Marks;

/// The tip of a mark: what runs and what is set, one line each.
pub(crate) fn tip(marks: Marks) -> String {
    let mut lines = Vec::new();
    match marks.tasks {
        0 => {}
        1 => lines.push("1 background task running".to_owned()),
        count => lines.push(format!("{count} background tasks running")),
    }
    if marks.goal {
        lines.push("Goal active".to_owned());
    }
    if marks.stale {
        lines.push("Status unknown: contact with the Harness was lost".to_owned());
    }
    lines.join("\n")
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
}
