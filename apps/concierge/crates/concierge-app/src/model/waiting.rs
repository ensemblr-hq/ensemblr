//! The line under the Task header while changes that widen what the Task
//! can do wait for the turn at work to end (ADR 0083): "Moves into Taxes
//! and switches to Full access when this turn ends."

use concierge_client::WaitingChange;
use concierge_core::ProjectId;

use crate::words::tr_with;

/// What the Task header says about `changes`, or `None` when none waits.
/// `project_name` names a Project the app knows.
pub(crate) fn waiting_line<'a>(
    changes: &[WaitingChange],
    project_name: impl Fn(ProjectId) -> Option<&'a str>,
) -> Option<String> {
    let phrases: Vec<String> = changes
        .iter()
        .enumerate()
        .map(|(at, change)| phrase(change, &project_name, at == 0))
        .collect();
    let (last, rest) = phrases.split_last()?;
    let joined = match rest.split_first() {
        None => last.clone(),
        Some((first, more)) => {
            let earlier = more.iter().fold(first.clone(), |list, next| {
                tr_with(
                    "main-window-waiting-comma",
                    &[
                        ("rest", list.as_str().into()),
                        ("next", next.as_str().into()),
                    ],
                )
            });
            tr_with(
                "main-window-waiting-and",
                &[
                    ("rest", earlier.as_str().into()),
                    ("last", last.as_str().into()),
                ],
            )
        }
    };
    Some(tr_with(
        "main-window-waiting-line",
        &[("changes", joined.as_str().into())],
    ))
}

/// What one waiting `change` says, in the place it takes in the line:
/// `first` for the line's start, which the catalogue writes with its own
/// capital.
fn phrase<'a>(
    change: &WaitingChange,
    project_name: &impl Fn(ProjectId) -> Option<&'a str>,
    first: bool,
) -> String {
    let place = if first { "yes" } else { "no" };
    match *change {
        WaitingChange::Project { project } => match project_name(project) {
            Some(name) => tr_with(
                "main-window-waiting-moves",
                &[("first", place.into()), ("project", name.into())],
            ),
            None => tr_with(
                "main-window-waiting-moves-unnamed",
                &[("first", place.into())],
            ),
        },
        WaitingChange::AccessLevel { level } => tr_with(
            "main-window-waiting-access-level",
            &[
                ("first", place.into()),
                ("level", ensemblr_ui::labels::access_level(level).into()),
            ],
        ),
        WaitingChange::Grant { grant } => tr_with(
            "main-window-waiting-grant",
            &[
                ("first", place.into()),
                ("grant", ensemblr_ui::labels::grant(grant).into()),
            ],
        ),
        WaitingChange::Connectors => {
            tr_with("main-window-waiting-connectors", &[("first", place.into())])
        }
        WaitingChange::Writable => {
            tr_with("main-window-waiting-writable", &[("first", place.into())])
        }
    }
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
