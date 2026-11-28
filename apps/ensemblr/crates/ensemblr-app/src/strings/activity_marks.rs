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

/// The tip of the mark inside "N more": the counts are the hidden chats'
/// together, so it says so.
pub(crate) fn hidden_tip(marks: Marks) -> String {
    format!("In the chats not shown:\n{}", tip(marks))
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
