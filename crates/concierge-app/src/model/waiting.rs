//! The line under the Task header while changes that widen what the Task
//! can do wait for the turn at work to end (ADR 0083): "Moves into Taxes
//! and switches to Full access when this turn ends."

use concierge_client::WaitingChange;
use concierge_core::ProjectId;

/// What the Task header says about `changes`, or `None` when none waits.
/// `project_name` names a Project the app knows.
pub(crate) fn waiting_line<'a>(
    changes: &[WaitingChange],
    project_name: impl Fn(ProjectId) -> Option<&'a str>,
) -> Option<String> {
    let phrases: Vec<String> = changes
        .iter()
        .map(|change| match *change {
            WaitingChange::Project { project } => project_name(project).map_or_else(
                || "moves into its new Project".to_owned(),
                |name| format!("moves into {name}"),
            ),
            WaitingChange::AccessLevel { level } => format!("switches to {level}"),
            WaitingChange::Grant { grant } => format!("switches on {grant}"),
            WaitingChange::Connectors => "takes its new Connector settings".to_owned(),
            WaitingChange::Writable => "makes a Folder read and write".to_owned(),
        })
        .collect();
    let (last, rest) = phrases.split_last()?;
    let joined = if rest.is_empty() {
        last.clone()
    } else {
        format!("{} and {last}", rest.join(", "))
    };
    Some(format!("{} when this turn ends.", capitalized(&joined)))
}

/// `text` with its first letter in upper case.
fn capitalized(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

#[cfg(test)]
mod tests {
    use concierge_client::WaitingChange;
    use concierge_core::{AccessLevel, Grant, ProjectId};

    use super::waiting_line;

    fn taxes() -> ProjectId {
        "0190f0e2-6c1e-7b1a-9f00-000000000007".parse().unwrap()
    }

    fn named(id: ProjectId) -> Option<&'static str> {
        (id == taxes()).then_some("Taxes")
    }

    #[test]
    fn nothing_waiting_says_nothing() {
        assert_eq!(waiting_line(&[], named), None);
    }

    #[test]
    fn a_move_into_a_project_names_it() {
        let changes = [WaitingChange::Project { project: taxes() }];

        assert_eq!(
            waiting_line(&changes, named).as_deref(),
            Some("Moves into Taxes when this turn ends.")
        );
    }

    #[test]
    fn a_project_the_app_does_not_know_yet_goes_unnamed() {
        let changes = [WaitingChange::Project {
            project: "0190f0e2-6c1e-7b1a-9f00-000000000008".parse().unwrap(),
        }];

        assert_eq!(
            waiting_line(&changes, named).as_deref(),
            Some("Moves into its new Project when this turn ends.")
        );
    }

    #[test]
    fn several_changes_are_said_in_one_line() {
        let changes = [
            WaitingChange::Project { project: taxes() },
            WaitingChange::AccessLevel {
                level: AccessLevel::FullAccess,
            },
            WaitingChange::Grant {
                grant: Grant::BrowserControl,
            },
            WaitingChange::Connectors,
        ];

        assert_eq!(
            waiting_line(&changes, named).as_deref(),
            Some(
                "Moves into Taxes, switches to Full access, switches on Browser control \
                 and takes its new Connector settings when this turn ends."
            )
        );
    }

    #[test]
    fn a_folder_made_read_and_write_waits_for_the_turn() {
        assert_eq!(
            waiting_line(&[WaitingChange::Writable], named).as_deref(),
            Some("Makes a Folder read and write when this turn ends.")
        );
    }
}
