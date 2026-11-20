//! A short list of Environments to pick one from, for the copy dialogs: radios
//! with the Machine's name and how it is reached, operable from the keyboard.

use std::rc::Rc;

use ensemblr_core::EnvironmentId;
use ensemblr_ui::settings_parts::choices::{self, RadioFocus, Radios};
use gpui::{AnyElement, App, Entity, Window};

use crate::state::app::AppState;
use crate::state::environments::list::Choice;

/// What picking a row does.
pub(crate) type OnPick = Rc<dyn Fn(EnvironmentId, &mut App)>;

/// `route`'s targets as radios, the selected one checked: one Tab stop on
/// `focus`, arrows move, Space or Enter pick. `prefix` keeps the list's id
/// apart from another list's.
pub(crate) fn list(
    prefix: &'static str,
    route: &Route,
    focus: &RadioFocus,
    on_pick: &OnPick,
    window: &Window,
    cx: &App,
) -> AnyElement {
    let app = route.app.read(cx);
    let rows = route
        .targets
        .iter()
        .map(|choice| choices::Choice {
            label: choice.name.clone().into(),
            detail: app.environment_route(choice.id).unwrap_or_default().into(),
            enabled: true,
        })
        .collect();
    let ids: Vec<EnvironmentId> = route.targets.iter().map(|choice| choice.id).collect();
    let pick = Rc::clone(on_pick);
    choices::radios(
        Radios {
            id: prefix,
            focus,
            chosen: route
                .selected
                .and_then(|selected| ids.iter().position(|id| *id == selected)),
            locked: route.busy,
        },
        rows,
        move |index, _, cx| {
            if let Some(id) = ids.get(index) {
                pick(*id, cx);
            }
        },
        window,
        cx,
    )
}

/// What a copy dialog holds about where the copy goes: the app, the
/// Environment copied from, those it can go to and the one picked.
pub(crate) struct Route {
    pub(crate) app: Entity<AppState>,
    pub(crate) from: Choice,
    pub(crate) targets: Vec<Choice>,
    pub(crate) selected: Option<EnvironmentId>,
    /// Whether a copy is running.
    pub(crate) busy: bool,
    /// What went wrong with the last copy.
    pub(crate) error: Option<String>,
}

impl Route {
    /// A route with the first target picked.
    pub(crate) fn new(app: Entity<AppState>, from: Choice, targets: Vec<Choice>) -> Self {
        let selected = targets.first().map(|target| target.id);
        Self {
            app,
            from,
            targets,
            selected,
            busy: false,
            error: None,
        }
    }
}
