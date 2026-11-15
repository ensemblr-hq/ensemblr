//! Settings names the Environment it edits (phase 19 §7.1): "Settings ·
//! Studio Mac" with a switcher over the Environments, and "Copy settings
//! to…" beside it. A user with only this computer sees none of it.

use std::rc::Rc;

use ensemblr_core::EnvironmentId;
use ensemblr_ui::menu::Menu;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::settings_parts::choices::{MENU_WIDTH, choice, choice_extra};
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::{
    Action as _, Anchor, AnyElement, App, Entity, InteractiveElement as _, IntoElement as _,
    ParentElement as _, Styled as _, Window, div, px,
};
use gpui_component::button::Button;
use gpui_component::menu::DropdownMenu as _;
use gpui_component::{ActiveTheme as _, Icon, IconName, h_flex, v_flex};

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

/// The bar over the panes, or nothing while there is one Environment.
pub(super) fn bar(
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
    let switcher = {
        let pick = Rc::clone(pick);
        let choices = choices.clone();
        let current = shown.clone();
        Button::new("settings-environment")
            .debug_selector(|| "settings-environment".to_owned())
            .outline()
            .dense()
            .label(words::SWITCH)
            .icon(IconName::ChevronsUpDown)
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
                            entry.id == current.id,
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
        .outline()
        .dense()
        .label(crate::strings::copy::SETTINGS_TITLE)
        .on_click(|_, window, cx| window.dispatch_action(CopySettings.boxed_clone(), cx));
    Some(
        h_flex()
            .debug_selector(|| "environment-settings-header".to_owned())
            .w_full()
            .items_center()
            .justify_between()
            .gap_3()
            .px_4()
            .child(
                div()
                    .text_section()
                    .text_color(cx.theme().muted_foreground)
                    .truncate()
                    .child(words::header(&shown.name)),
            )
            .child(
                h_flex()
                    .gap_2()
                    .child(
                        div()
                            .relative()
                            .probe("settings-environment-switcher")
                            .child(switcher),
                    )
                    .child(copy),
            )
            .into_any_element(),
    )
}

/// What shows in place of the panes while Settings names an Environment
/// other than this one: its own settings live in Ensemblr there, and this
/// computer's can be copied over.
pub(super) fn elsewhere(
    machine: &str,
    back: impl Fn(&mut Window, &mut App) + 'static,
    cx: &App,
) -> AnyElement {
    v_flex()
        .debug_selector(|| "environment-settings-elsewhere".to_owned())
        .gap_3()
        .p_4()
        .rounded_lg()
        .border_1()
        .border_color(cx.theme().border)
        .child(
            h_flex()
                .gap_2()
                .items_center()
                .child(Icon::new(IconName::Globe).text_color(cx.theme().muted_foreground))
                .child(div().text_section().child(words::elsewhere_title(machine))),
        )
        .child(
            div()
                .text_reading()
                .text_color(cx.theme().muted_foreground)
                .child(words::ELSEWHERE_BODY),
        )
        .child(
            div().child(
                Button::new("settings-back-to-own")
                    .outline()
                    .dense()
                    .label(words::BACK_TO_OWN)
                    .on_click(move |_, window, cx| back(window, cx)),
            ),
        )
        .into_any_element()
}
