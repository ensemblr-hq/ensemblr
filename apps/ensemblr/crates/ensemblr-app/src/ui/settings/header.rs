//! Settings names the Environment it edits (phase 19 §7.1): beside a pane's
//! title, a picker named for that Environment's Machine, and Copy settings
//! to… beside it. A user with only this computer sees neither.

use std::rc::Rc;

use ensemblr_core::EnvironmentId;
use ensemblr_ui::menu::Menu;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::settings_parts::choices::{MENU_WIDTH, choice, choice_extra};
use ensemblr_ui::tooltip::Tipped as _;
use gpui::{
    Action as _, Anchor, AnyElement, App, Entity, InteractiveElement as _, IntoElement as _,
    ParentElement as _, Styled as _, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::menu::DropdownMenu as _;
use gpui_component::{Icon, IconName, h_flex};

use crate::command::environments::CopySettings;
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
        let choices = choices.clone();
        let current = shown.id;
        // The composer's Environment picker's look: the same object, picked
        // the same way.
        Button::new("settings-environment")
            .debug_selector(|| "settings-environment".to_owned())
            .ghost()
            .icon(Icon::default().path("icons/server.svg"))
            .label(shown.name.clone())
            .dropdown_caret(true)
            .tip(words::SWITCH_TIP)
            .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, window, cx| {
                choices
                    .iter()
                    .fold(Menu::new(), |rows, entry| {
                        let (pick, id, own) = (Rc::clone(&pick), entry.id, entry.own);
                        let detail = if entry.ready {
                            ""
                        } else {
                            words::SWITCH_OFFLINE
                        };
                        let item = choice(
                            MENU_WIDTH,
                            entry.name.clone(),
                            detail,
                            entry.id == current,
                            !entry.ready,
                        )
                        .on_click(move |_, _, cx| pick(if own { None } else { Some(id) }, cx));
                        rows.tall_item(item, choice_extra(MENU_WIDTH, 0., detail))
                    })
                    .build(menu.min_w(px(MENU_WIDTH)), window, cx)
            })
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
