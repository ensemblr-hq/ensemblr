//! Linear's pickers: the toolbar's filters and the editor's State,
//! Assignee and Priority, each a menu of its choices with the current one
//! ticked. A pick writes once; picking the current choice writes nothing.

use std::rc::Rc;

use ensemblr_client::integrations::{Assignee, IssuePatch, LinearIssueDetail, LinearMetadata};
use ensemblr_ui::menu::{Menu, Row};
use ensemblr_ui::parts::Dense as _;
use gpui::{App, Entity, IntoElement, SharedString};
use gpui_component::Disableable as _;
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::menu::DropdownMenu as _;

use crate::state::app::AppState;
use crate::strings::integrations::linear as words;

/// A choice: what it sets, and its words.
pub(super) type Choice<T> = (T, String);

/// A button reading `label` that opens a menu of `choices`, `current`
/// ticked; picking another runs `pick` with it.
pub(super) fn picker<T: Clone + PartialEq + 'static>(
    id: &'static str,
    label: impl Into<SharedString>,
    choices: Vec<Choice<T>>,
    current: Option<T>,
    pick: impl Fn(T, &mut App) + 'static,
) -> impl IntoElement {
    let pick = Rc::new(pick);
    let choices = Rc::new(choices);
    Button::new(id)
        .ghost()
        .dense()
        .label(label.into())
        .dropdown_caret(true)
        .disabled(choices.is_empty())
        .dropdown_menu(move |menu, window, cx| {
            choices
                .iter()
                .fold(Menu::new(), |rows, (value, words)| {
                    let ticked = current.as_ref() == Some(value);
                    let (pick, value) = (Rc::clone(&pick), value.clone());
                    rows.row(
                        Row::new(words.clone())
                            .checked(ticked)
                            .on_click(move |_, _, cx| {
                                if !ticked {
                                    pick(value.clone(), cx);
                                }
                            }),
                    )
                })
                .build(menu, window, cx)
        })
}

/// The editor's write of `patch` to the open issue.
fn write(app: &Entity<AppState>, patch: IssuePatch, cx: &mut App) {
    app.update(cx, |app, cx| app.update_linear_issue(patch, cx));
}

/// The issue's State: its team's states, else every team's.
pub(super) fn state(
    app: &Entity<AppState>,
    detail: &LinearIssueDetail,
    metadata: Option<&LinearMetadata>,
) -> impl IntoElement {
    let team = detail.issue.container.as_ref().map(|team| team.id.as_str());
    let teams = metadata.map_or(&[][..], |metadata| metadata.teams.as_slice());
    let own: Vec<_> = teams
        .iter()
        .filter(|candidate| Some(candidate.id.as_str()) == team)
        .collect();
    let teams = if own.is_empty() {
        teams.iter().collect()
    } else {
        own
    };
    let choices: Vec<Choice<String>> = teams
        .into_iter()
        .flat_map(|team| team.states.iter())
        .map(|state| (state.id.clone(), state.name.clone()))
        .collect();
    let label = if choices.is_empty() {
        words::NO_STATES.to_string()
    } else {
        detail.state_name.clone()
    };
    let app = app.clone();
    picker(
        "linear-state",
        label,
        choices,
        Some(detail.state_id.clone()),
        move |state, cx| {
            let patch = IssuePatch {
                state: Some(state),
                ..IssuePatch::default()
            };
            write(&app, patch, cx);
        },
    )
}

/// The issue's Assignee: nobody, then the account's users.
pub(super) fn assignee(
    app: &Entity<AppState>,
    detail: &LinearIssueDetail,
    metadata: Option<&LinearMetadata>,
) -> impl IntoElement {
    let users = metadata.map_or(&[][..], |metadata| metadata.users.as_slice());
    let choices: Vec<Choice<Assignee>> =
        std::iter::once((Assignee::Nobody, words::UNASSIGNED.to_string()))
            .chain(users.iter().map(|user| {
                (
                    Assignee::User {
                        id: user.id.clone(),
                    },
                    user.name.clone(),
                )
            }))
            .collect();
    let person = detail.issue.assignee.as_ref();
    let current = person.map_or(Assignee::Nobody, |person| Assignee::User {
        id: person.id.clone(),
    });
    let label = person.map_or_else(
        || words::UNASSIGNED.to_string(),
        |person| person.name.clone(),
    );
    let app = app.clone();
    picker(
        "linear-assignee-pick",
        label,
        choices,
        Some(current),
        move |assignee, cx| {
            let patch = IssuePatch {
                assignee: Some(assignee),
                ..IssuePatch::default()
            };
            write(&app, patch, cx);
        },
    )
}

/// The issue's Priority, in Linear's words.
pub(super) fn priority(app: &Entity<AppState>, current: u8) -> impl IntoElement {
    // Linear lists Urgent first and No priority last.
    let choices = [1, 2, 3, 4, 0]
        .into_iter()
        .map(|level| (level, words::priority(level).to_owned()))
        .collect();
    let app = app.clone();
    picker(
        "linear-priority",
        words::priority(current),
        choices,
        Some(current),
        move |level, cx| {
            let patch = IssuePatch {
                priority: Some(level),
                ..IssuePatch::default()
            };
            write(&app, patch, cx);
        },
    )
}

#[cfg(test)]
mod tests {
    use crate::strings::integrations::linear as words;

    #[test]
    fn priority_reads_in_linears_words_never_a_number() {
        let said: Vec<_> = (0..=4).map(words::priority).collect();
        assert_eq!(said, ["No priority", "Urgent", "High", "Medium", "Low"]);
    }
}
