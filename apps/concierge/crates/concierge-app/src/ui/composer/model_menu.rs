//! The model picker and its menu: the models Claude offers, each with a
//! submenu of the thinking levels it offers, which the right arrow opens
//! too. A model without levels is picked as it is.

use concierge_client::ModelOption;
use concierge_core::{Harness, ThinkingLevel};
use ensemblr_ui::parts::SmallText as _;
use ensemblr_ui::tooltip::Tipped as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    App, Context, Entity, InteractiveElement as _, IntoElement, ParentElement as _, SharedString,
    Styled as _, Window, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::menu::{DropdownMenu as _, PopupMenu, PopupMenuItem};
use gpui_component::{ActiveTheme as _, Icon, IconName};

use crate::model::composer::{
    is_current_model, model_choice, offered_levels, picker_label, shown_level, shown_name,
};
use crate::model::defaults::models::THINKING_ROWS;
use crate::state::composer::ComposerState;
use crate::state::task::TaskModel;
use crate::ui::access::{MENU_WIDTH, choice, choice_extra};
use crate::ui::harness_mark::harness_mark;
use ensemblr_ui::menu::Menu;
use ensemblr_ui::settings_parts::choices::brief_choice;

/// How wide the list of models is: their names, with each one's details
/// in its submenu.
const MODELS_WIDTH: f32 = 240.;

/// How far a [`choice`]'s name sits from the menu's edge: its check column
/// and the gap after it. The note lines up with the names.
const NAME_INDENT: f32 = 20.;

/// The thinking level the Task runs at, `None` inside for its Harness's
/// default.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Running(pub(crate) Option<ThinkingLevel>);

/// What the Task runs on now, as the menu checks it.
#[derive(Debug, Clone, Default)]
struct Current {
    /// The Task's model, `None` for its Harness's default.
    model: Option<String>,
    /// The Task's thinking level, `None` for its Harness's default.
    level: Option<ThinkingLevel>,
}

/// The model and thinking level `task` runs on, after its Harness's mark
/// when `mark`, and the menu that changes them.
pub(crate) fn model_picker(
    task: &Entity<TaskModel>,
    state: &Entity<ComposerState>,
    mark: bool,
    cx: &App,
) -> impl IntoElement {
    let task = task.read(cx);
    let models = &task.options().models;
    let current = task.info().and_then(|info| info.model.as_deref());
    let level = task.info().and_then(|info| info.thinking_level);
    let empty = models.is_empty();
    let state = state.clone();
    Button::new("model")
        .ghost()
        .when(mark, |button| button.icon(harness_mark(task.harness())))
        .label(picker_label(models, current, level))
        .dropdown_caret(true)
        .loading(task.is_changing_model())
        // Never greyed out: before the Harness starts, the menu says when
        // the models come, so "Default" doesn't read as broken.
        .tip(if empty {
            format!(
                "The models show up once {} has started",
                task.harness().agent()
            )
        } else {
            "The model and thinking level this Task runs on, from its next message".to_owned()
        })
        .dropdown_menu(move |menu, window, cx| model_menu(menu, &state, window, cx))
}

/// The models Claude offers, the current one checked.
pub(crate) fn model_menu(
    menu: PopupMenu,
    state: &Entity<ComposerState>,
    window: &mut Window,
    cx: &mut Context<'_, PopupMenu>,
) -> PopupMenu {
    let task = state.read(cx).task().read(cx);
    let current = task.info().map_or_else(Current::default, |info| Current {
        model: info.model.clone(),
        level: info.thinking_level,
    });
    let harness = task.info().map_or(Harness::ClaudeCode, |info| info.harness);
    let models = task.options().models.clone();
    if models.is_empty() {
        let agent = harness.agent();
        let text = format!("The models show up once {agent} has started.");
        let extra = choice_extra(MENU_WIDTH, 0., &text);
        return Menu::new().tall_item(note(text.into()), extra).build(
            menu.min_w(px(MODELS_WIDTH)),
            window,
            cx,
        );
    }
    // The level each row is checked at: the Task's, as it runs on the
    // current model.
    let running = shown_level(&models, current.model.as_deref(), current.level);
    // Pi offers dozens of models: past half the window, the list scrolls.
    models
        .into_iter()
        .fold(Menu::new(), |rows, model| {
            let checked = is_current_model(&model, current.model.as_deref());
            if offered_levels(&model).is_empty() {
                return rows.item_with_icon(model_item(&model, checked, state));
            }
            // Every row keeps the check's column, checked or not.
            let icon = if checked {
                Icon::new(IconName::Check)
            } else {
                Icon::empty()
            };
            let name = shown_name(&model).to_owned();
            let levels = level_rows(&model, harness, checked.then_some(Running(running)), state);
            rows.submenu(name, Some(icon), window, cx, |_| levels)
        })
        .build(
            menu.min_w(px(MODELS_WIDTH)).max_w(px(MODELS_WIDTH)),
            window,
            cx,
        )
}

/// A model without thinking levels: picking it keeps the Task's level,
/// which its `claude` then starts without. An element, not a plain item:
/// once the menu scrolls, a plain item shrinks to its text and the
/// submenu rows around it don't.
fn model_item(model: &ModelOption, checked: bool, state: &Entity<ComposerState>) -> PopupMenuItem {
    let picked = model_choice(model);
    let state = state.clone();
    let name = SharedString::from(shown_name(model).to_owned());
    let item = PopupMenuItem::element(move |_, _| {
        div()
            .debug_selector(|| format!("model-{name}"))
            .child(name.clone())
    });
    let item = if checked {
        item.checked(true)
    } else {
        item.icon(Icon::empty())
    };
    item.on_click(move |_, _, cx| {
        if !checked {
            let picked = picked.clone();
            state.update(cx, |state, cx| state.set_model(picked, cx));
        }
    })
}

/// What `model` says about itself, then `harness`'s default and the
/// levels `model` offers, as Settings words them. `running` is the level
/// the Task runs at when `model` is its model; picking a row picks the
/// model and the level together.
#[cfg(any(test, feature = "ui-snapshots"))]
pub(crate) fn level_menu(
    menu: PopupMenu,
    model: &ModelOption,
    harness: Harness,
    running: Option<Running>,
    state: &Entity<ComposerState>,
    window: &Window,
    cx: &App,
) -> PopupMenu {
    level_rows(model, harness, running, state).build(
        menu.min_w(px(MENU_WIDTH)).max_w(px(MENU_WIDTH)),
        window,
        cx,
    )
}

/// The rows of a model's submenu of thinking levels.
fn level_rows(
    model: &ModelOption,
    harness: Harness,
    running: Option<Running>,
    state: &Entity<ComposerState>,
) -> Menu {
    let offered = offered_levels(model);
    let rows = if model.description.is_empty() {
        Menu::new()
    } else {
        let extra = choice_extra(MENU_WIDTH, 0., &model.description);
        Menu::new()
            .tall_item(note(model.description.clone().into()), extra)
            .separator()
    };
    THINKING_ROWS
        .iter()
        .filter(|row| row.level.is_none_or(|level| offered.contains(&level)))
        .fold(rows, |rows, row| {
            let checked = running == Some(Running(row.level));
            let picked = model_choice(model);
            let level = row.level;
            let state = state.clone();
            let (label, detail) = row.texts_for(harness, model.default_level);
            // A level's word fits on its line; the Harness's default says a
            // sentence under its own.
            let (item, extra) = if level.is_some() {
                let extra = choice_extra(MENU_WIDTH, 0., "");
                (
                    brief_choice(MENU_WIDTH, label, detail, checked, false),
                    extra,
                )
            } else {
                let extra = choice_extra(MENU_WIDTH, 0., &detail);
                (choice(MENU_WIDTH, label, detail, checked, false), extra)
            };
            rows.tall_item(
                item.on_click(move |_, _, cx| {
                    if !checked {
                        let picked = picked.clone();
                        state.update(cx, |state, cx| {
                            state.set_model_and_level(picked, level, cx);
                        });
                    }
                }),
                extra,
            )
        })
}

/// A line of small print at the top of a submenu, which can't be picked.
fn note(text: SharedString) -> PopupMenuItem {
    PopupMenuItem::element(move |_, cx| {
        div()
            .ml(px(NAME_INDENT))
            .w(px(MENU_WIDTH - 40. - NAME_INDENT))
            .text_small()
            .text_color(cx.theme().muted_foreground)
            .child(text.clone())
    })
    .disabled(true)
}

#[cfg(test)]
mod tests;
