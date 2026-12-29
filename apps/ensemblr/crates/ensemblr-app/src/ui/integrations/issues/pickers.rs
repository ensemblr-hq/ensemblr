//! Linear's pickers: the toolbar's filters and the editor's State,
//! Assignee and Priority, each a menu of its choices with the current one
//! ticked. A pick writes once; picking the current choice writes nothing.

use std::rc::Rc;

use ensemblr_client::integrations::{Assignee, IssueDetail, IssueMetadata, IssuePatch};
use ensemblr_core::integrations::Person;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::settings_parts::choices::{Lead, PickRow, pick_button};
use ensemblr_ui::tooltip::Tipped as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    Anchor, App, Entity, IntoElement, ParentElement as _, SharedString, Styled as _, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::{ActiveTheme as _, Icon, Sizable as _};

use crate::model::issues::forge_open::ForgeOpen;
use crate::state::app::AppState;
use crate::strings::integrations::linear as words;

/// A choice: what it sets, and its words.
pub(crate) type Choice<T> = (T, String);

/// How wide a row's mark is: a small icon.
const MARK_WIDTH: f32 = 14.;

/// A tracker's mark: its icon's path and its name.
pub(crate) type TrackerMark = Option<(&'static str, ensemblr_lang::Msg)>;

/// A button reading `label` that opens a menu of `choices`, `current`
/// ticked; picking another runs `pick` with it.
pub(super) fn picker<T: Clone + PartialEq + 'static>(
    id: &'static str,
    label: impl Into<SharedString>,
    choices: Vec<Choice<T>>,
    current: T,
    pick: impl Fn(T, &mut App) + 'static,
) -> impl IntoElement {
    pick_button(
        Button::new(id).ghost().dense().probe(id),
        label,
        Anchor::TopLeft,
        false,
        choices,
        move |_, (value, words), _| PickRow::plain(words.clone(), *value == current),
        move |(value, _), _, cx| pick(value.clone(), cx),
    )
}

/// [`picker`] for names that belong to a tracker: the button leads with the
/// mark `mark` gives `current` and each row with its own, off while
/// `blocked`.
///
/// The button's tooltip names the tracker, since a menu row has no tooltip of
/// its own, and the choice too when `label` shortens it. A row with no mark
/// keeps the mark's room.
pub(crate) fn marked_picker<T: Clone + PartialEq + 'static>(
    id: &'static str,
    label: &str,
    blocked: bool,
    choices: Vec<Choice<T>>,
    mark: impl Fn(&T) -> TrackerMark + 'static,
    current: T,
    pick: impl Fn(T, &mut App) + 'static,
) -> impl IntoElement {
    let whole = choices
        .iter()
        .find(|(value, words)| *value == current && words != label)
        .map(|(_, words)| words.clone());
    let button =
        Button::new(id)
            .ghost()
            .dense()
            .when_some(mark(&current), |button, (icon, tracker)| {
                let tip = whole.map_or_else(
                    || tracker.to_string(),
                    |whole| format!("{} · {whole}", tracker.get()),
                );
                button.icon(Icon::default().path(icon)).tip(tip)
            });
    pick_button(
        button,
        label.to_owned(),
        Anchor::TopLeft,
        blocked,
        choices,
        move |index, (value, words), _| PickRow {
            lead: Some(mark_lead(id, index, mark(value))),
            ..PickRow::plain(words.clone(), *value == current)
        },
        move |(value, _), _, cx| pick(value.clone(), cx),
    )
}

/// The lead of the row at `index` of the picker `id`: `mark`'s icon, or its
/// room when there is none. `id` and `index` name the icon for a test.
fn mark_lead(id: &'static str, index: usize, mark: TrackerMark) -> Lead {
    Lead {
        width: MARK_WIDTH,
        draw: Rc::new(move |_, cx| {
            let Some((path, _)) = mark else {
                return div().flex_none().w(px(MARK_WIDTH)).into_any_element();
            };
            div()
                .flex_none()
                .probe(format!("{id}-mark-{index}"))
                .child(
                    Icon::default()
                        .path(path)
                        .small()
                        .text_color(cx.theme().muted_foreground),
                )
                .into_any_element()
        }),
    }
}

/// Returns everyone `open` has: its assignees, then those who may be given it
/// and don't have it.
pub(super) fn people(open: &ForgeOpen) -> Vec<Person> {
    let unheld = open
        .assignable
        .iter()
        .filter(|person| !open.assignees.iter().any(|held| held.id == person.id));
    open.assignees.iter().chain(unheld).cloned().collect()
}

/// Returns a button reading `label` that opens a menu ticking those of
/// `open` who have the issue. Picking a person puts them on the issue or takes
/// them off it, and nobody else; it is off while `blocked`.
pub(super) fn forge_assignees(
    app: &Entity<AppState>,
    open: &ForgeOpen,
    label: String,
    blocked: bool,
) -> impl IntoElement {
    let held: Vec<String> = open
        .assignees
        .iter()
        .map(|person| person.id.clone())
        .collect();
    let choices = people(open);
    let checked = held.clone();
    let app = app.clone();
    pick_button(
        Button::new("forge-assignees-pick")
            .ghost()
            .dense()
            .tip(label.clone())
            .probe("forge-assignees-pick"),
        label,
        Anchor::TopLeft,
        blocked,
        choices,
        move |_, person: &Person, _| PickRow {
            toggle: true,
            ..PickRow::plain(person.name.clone(), checked.contains(&person.id))
        },
        move |person, _, cx| {
            let assigned = !held.contains(&person.id);
            let id = person.id.clone();
            app.update(cx, |app, cx| app.tick_forge_assignee(id, assigned, cx));
        },
    )
}

/// Returns a button reading Open or Closed for the issue of `detail`, which
/// picks the other; it is off while `blocked`. Closing means completed.
pub(super) fn forge_state(
    app: &Entity<AppState>,
    detail: &IssueDetail,
    blocked: bool,
) -> impl IntoElement {
    let open = !detail.issue.state.is_terminal();
    let named = |open: bool| {
        if open {
            words::state(ensemblr_core::integrations::IssueState::Open)
        } else {
            crate::strings::integrations::forge_issues::CLOSED.get()
        }
    };
    let app = app.clone();
    pick_button(
        Button::new("forge-state-pick")
            .ghost()
            .dense()
            .probe("forge-state-pick"),
        named(open),
        Anchor::TopLeft,
        blocked,
        [true, false],
        move |_, value: &bool, _| PickRow::plain(named(*value), *value == open),
        move |value, _, cx| {
            let value = *value;
            app.update(cx, |app, cx| app.set_forge_issue_open(value, cx));
        },
    )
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
        detail.state_id.clone(),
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
        current,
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
        current,
        move |level, cx| {
            let patch = IssuePatch {
                priority: Some(level),
                ..IssuePatch::default()
            };
            write(&app, patch, cx);
        },
    )
}
