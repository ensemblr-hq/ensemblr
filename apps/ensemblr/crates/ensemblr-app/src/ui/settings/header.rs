//! Settings names the Environment it edits (phase 19 §7.1): beside a pane's
//! title, a picker named for that Environment's Machine, and Copy settings
//! to… beside it. A user with only this computer sees neither. A Repository
//! pane has the picker alone, when several computers hold its repository.

use std::rc::Rc;

use ensemblr_core::{EnvironmentId, ProjectId};
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::tooltip::Tipped as _;
use gpui::{
    Action as _, Anchor, AnyElement, App, Entity, InteractiveElement as _, IntoElement as _,
    ParentElement as _, Styled as _, div,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::{IconName, h_flex};

use super::nav;
use crate::command::environments::CopySettings;
use crate::model::project;
use crate::model::settings::Route;
use crate::state::app::AppState;
use crate::state::environments::list::Choice;
use crate::strings::environments as words;

/// The Environment Settings names now (`None`: this computer's), kept where
/// the commands can read it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Editing(pub(crate) Option<EnvironmentId>);

impl gpui::Global for Editing {}

/// Fixtures start Settings on this Environment.
#[cfg(any(test, feature = "ui-snapshots"))]
pub(crate) struct StartEditing(pub(crate) EnvironmentId);

#[cfg(any(test, feature = "ui-snapshots"))]
impl gpui::Global for StartEditing {}

/// Another Environment's config, for scenes and tests: a config Settings
/// makes for another Environment starts with it.
#[cfg(any(test, feature = "ui-snapshots"))]
pub(crate) struct ElsewhereFixture(pub(crate) ensemblr_client::settings::ConfigSnapshot);

#[cfg(any(test, feature = "ui-snapshots"))]
impl gpui::Global for ElsewhereFixture {}

/// Picks an Environment to edit: `None` is this computer.
pub(super) type Pick = Rc<dyn Fn(Option<EnvironmentId>, &mut App)>;

/// The Environment Settings edits, among `choices`: the own one when none is
/// named, or the one named has gone.
pub(crate) fn editing(choices: &[Choice], env: Option<EnvironmentId>) -> Option<&Choice> {
    env.and_then(|env| {
        choices
            .iter()
            .find(|choice| choice.id == env && !choice.own)
    })
    .or_else(|| choices.iter().find(|choice| choice.own))
}

/// The picker and Copy settings to…, for the right of a pane's title, or
/// nothing while there is one Environment.
pub(super) fn switcher(
    app: &Entity<AppState>,
    env: Option<EnvironmentId>,
    pick: &Pick,
    cx: &App,
) -> Option<AnyElement> {
    let choices = app.read(cx).environment_choices();
    if choices.len() < 2 {
        return None;
    }
    let shown = editing(&choices, env)?.clone();
    let picker = {
        let pick = Rc::clone(pick);
        crate::ui::environments::picker::picker(
            "settings-environment",
            words::SWITCH_TIP.get(),
            choices.clone(),
            &shown,
            Anchor::TopRight,
            move |entry: &Choice, cx: &mut App| {
                pick(if entry.own { None } else { Some(entry.id) }, cx);
            },
        )
    };
    let copy = Button::new("settings-copy")
        .debug_selector(|| "settings-copy".to_owned())
        .ghost()
        .icon(IconName::Copy)
        .tip(words::COPY_TIP)
        .on_click(|_, window, cx| window.dispatch_action(CopySettings.boxed_clone(), cx));
    Some(
        h_flex()
            .debug_selector(|| "environment-settings-switcher".to_owned())
            .flex_none()
            .items_center()
            .gap_1()
            .child(
                div()
                    .relative()
                    .probe("settings-environment-switcher")
                    .child(picker),
            )
            .child(copy)
            .into_any_element(),
    )
}

/// Which computer's copy of `project` the Repository pane of `route` shows,
/// as a picker for the right of its title. Picking another computer opens
/// the pane on that computer's clone.
///
/// Returns `None` when fewer than two connected Environments of `app`, read
/// through `cx`, hold a clone, unless another computer's copy of the repository
/// `route` picked stands in as `project`: then the picker stays to name the
/// computer edits go to. A pane that fell back to an unrelated repository has
/// no such picker.
pub(super) fn copies(
    app: &Entity<AppState>,
    route: Route,
    project: ProjectId,
    cx: &App,
) -> Option<AnyElement> {
    let state = app.read(cx);
    let held = project::merge(state.project_stores())
        .into_iter()
        .find(|held| held.holds(project))?;
    let choices: Vec<Choice> = state
        .environment_choices()
        .into_iter()
        .filter(|choice| held.clone_in(choice.id).is_some())
        .collect();
    let stands_in = route
        .project
        .is_some_and(|picked| picked != project && state.connected_copy(picked) == Some(project));
    if choices.len() < 2 && !stands_in {
        return None;
    }
    let env = state.project_key(project).env;
    let shown = choices.iter().find(|choice| choice.id == env)?.clone();
    let app = app.clone();
    Some(
        div()
            .flex_none()
            .child(crate::ui::environments::picker::picker(
                "settings-repository-environment",
                words::SWITCH_TIP.get(),
                choices,
                &shown,
                Anchor::TopRight,
                move |entry: &Choice, cx: &mut App| {
                    let clone = held.clone_in(entry.id).filter(|_| entry.id != env);
                    if let Some(clone) = clone {
                        let route = Route {
                            pane: route.pane,
                            project: Some(clone.id),
                        };
                        nav::show(&app, route, cx);
                    }
                },
            ))
            .into_any_element(),
    )
}
