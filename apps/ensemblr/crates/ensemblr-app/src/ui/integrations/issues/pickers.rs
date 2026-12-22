//! Linear's pickers: the toolbar's filters and the editor's State,
//! Assignee and Priority, each a menu of its choices with the current one
//! ticked. A pick writes once; picking the current choice writes nothing.

use std::rc::Rc;

use ensemblr_client::integrations::{Assignee, IssueDetail, IssueMetadata, IssuePatch};
use ensemblr_ui::menu::{Menu, Row};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::tooltip::Tipped as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    App, ClickEvent, Entity, IntoElement, ParentElement as _, SharedString, Styled as _, Window,
    div, px, rems,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_component::{ActiveTheme as _, Disableable as _, Icon, Sizable as _, h_flex};

use crate::state::app::AppState;
use crate::strings::integrations::linear as words;

/// A choice: what it sets, and its words.
pub(super) type Choice<T> = (T, String);

/// The widest a marked picker's name draws before it is cut with an ellipsis.
const MARKED_NAME: f32 = 180.;

/// A tracker's mark: its icon's path and its name.
pub(super) type TrackerMark = Option<(&'static str, ensemblr_lang::Msg)>;

/// A button reading `label` that opens a menu of `choices`, `current`
/// ticked; picking another runs `pick` with it.
pub(super) fn picker<T: Clone + PartialEq + 'static>(
    id: &'static str,
    label: impl Into<SharedString>,
    choices: Vec<Choice<T>>,
    current: Option<T>,
    pick: impl Fn(T, &mut App) + 'static,
) -> impl IntoElement {
    let disabled = choices.is_empty();
    let button = Button::new(id).label(label.into()).disabled(disabled);
    menu_of(button, choices, None, |_| None, current, pick)
}

/// [`picker`] for names that belong to a tracker: the button leads with
/// `shown`'s mark and each row with `mark`'s, and a long name is cut.
///
/// The button's tooltip names the tracker, since a menu row has no tooltip of
/// its own.
pub(super) fn marked_picker<T: Clone + PartialEq + 'static>(
    id: &'static str,
    label: &str,
    shown: TrackerMark,
    choices: Vec<Choice<T>>,
    mark: impl Fn(&T) -> TrackerMark + 'static,
    current: Option<T>,
    pick: impl Fn(T, &mut App) + 'static,
) -> impl IntoElement {
    let button = Button::new(id)
        .disabled(choices.is_empty())
        .when_some(shown, |button, (icon, tracker)| {
            button.icon(Icon::default().path(icon)).tip(tracker.get())
        })
        .child(
            div()
                .max_w(px(MARKED_NAME))
                .truncate()
                .child(SharedString::from(label.to_owned())),
        );
    menu_of(button, choices, Some(id), mark, current, pick)
}

/// A menu row reading `words` after its tracker's `mark`, ticked when
/// `ticked`: the mark sits in the row's content, so the check keeps the icon
/// slot, as the quick start owner menu draws them. A row with no mark keeps
/// its room. `id` and `index` name the mark for a test.
fn marked_item(
    id: &'static str,
    index: usize,
    words: String,
    mark: TrackerMark,
    ticked: bool,
) -> PopupMenuItem {
    PopupMenuItem::element(move |_, cx| {
        let icon = mark.map(|(path, _)| {
            div().flex_none().probe(format!("{id}-mark-{index}")).child(
                Icon::default()
                    .path(path)
                    .small()
                    .text_color(cx.theme().muted_foreground),
            )
        });
        h_flex()
            .gap(px(ensemblr_ui::space::INLINE))
            .child(icon.unwrap_or_else(|| div().flex_none().w(rems(MARK_ROOM))))
            .child(SharedString::from(words.clone()))
    })
    .checked(ticked)
}

/// The width of a small icon, held by a row with no mark.
const MARK_ROOM: f32 = 0.875;

/// Dresses `button` as a toolbar picker over `choices`, as [`picker`] says.
/// `marks` is the picker's id when its rows lead with `mark`'s icon.
fn menu_of<T: Clone + PartialEq + 'static>(
    button: Button,
    choices: Vec<Choice<T>>,
    marks: Option<&'static str>,
    mark: impl Fn(&T) -> TrackerMark + 'static,
    current: Option<T>,
    pick: impl Fn(T, &mut App) + 'static,
) -> impl IntoElement {
    let pick = Rc::new(pick);
    let choices = Rc::new(choices);
    button
        .ghost()
        .dense()
        .dropdown_caret(true)
        .dropdown_menu(move |menu, window, cx| {
            choices
                .iter()
                .enumerate()
                .fold(Menu::new(), |rows, (index, (value, words))| {
                    let ticked = current.as_ref() == Some(value);
                    let (pick, value) = (Rc::clone(&pick), value.clone());
                    let mark = mark(&value);
                    let run = move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                        if !ticked {
                            pick(value.clone(), cx);
                        }
                    };
                    match marks {
                        Some(id) => rows.item_with_icon(
                            marked_item(id, index, words.clone(), mark, ticked).on_click(run),
                        ),
                        None => rows.row(Row::new(words.clone()).checked(ticked).on_click(run)),
                    }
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
    detail: &IssueDetail,
    metadata: Option<&IssueMetadata>,
) -> impl IntoElement {
    let team = detail.issue.container.as_ref().map(|team| team.id.as_str());
    let teams = metadata.map_or(&[][..], |metadata| metadata.containers.as_slice());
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
    detail: &IssueDetail,
    metadata: Option<&IssueMetadata>,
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
