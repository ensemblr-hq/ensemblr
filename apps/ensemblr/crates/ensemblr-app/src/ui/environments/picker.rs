//! The Environment picker Settings and the new-Project dialogs share: a
//! ghost button named for the chosen Environment's Machine, with the server
//! icon and a caret, dropping a menu of every Environment, the ones not
//! connected greyed. It looks like the composer's Environment picker.

use std::rc::Rc;

use ensemblr_core::ProjectId;

use ensemblr_ui::menu::Menu;
use ensemblr_ui::settings_parts::choices::{MENU_WIDTH, choice, choice_extra};
use ensemblr_ui::tooltip::Tipped as _;
use gpui::{Anchor, AnyElement, App, InteractiveElement as _, IntoElement as _, px};
use gpui_component::Icon;
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::menu::DropdownMenu as _;

use crate::state::app::AppState;
use crate::state::environments::list::Choice;
use crate::strings::create_from as lists;
use crate::strings::environments as words;

/// The picker of the Machine whose clone of `project`'s repository a dialog
/// works in: `pick` gets the clone of the Machine clicked, when it is another.
///
/// Returns `None` unless `project`'s Environment in `app` is connected and two
/// or more connected ones hold a clone, or `project`'s is away and another
/// connected one holds a clone standing in for it, so the picker stays to name
/// the Machine that dropped out.
pub(crate) fn of_clones(
    id: &'static str,
    app: &AppState,
    project: ProjectId,
    pick: impl Fn(ProjectId, &mut App) + 'static,
) -> Option<AnyElement> {
    let copy = app.connected_copy(project)?;
    let (held, holding) = app.holders(copy)?;
    if copy == project && holding.len() < 2 {
        return None;
    }
    let env = app.project_key(project).env;
    let choices: Vec<Choice> = app
        .environment_choices()
        .into_iter()
        .filter(|choice| choice.id == env || held.clone_in(choice.id).is_some())
        .collect();
    let shown = choices.iter().find(|choice| choice.id == env)?.clone();
    Some(picker(
        id,
        lists::MACHINE_TIP.get(),
        choices,
        &shown,
        Anchor::TopRight,
        move |entry: &Choice, cx: &mut App| {
            if let Some(clone) = held.clone_in(entry.id).filter(|_| entry.id != env) {
                pick(clone.id, cx);
            }
        },
    ))
}

/// The picker for `choices` with `shown` on its face, its menu dropping
/// from its `anchor` corner; `tip` says what the choice is for. `id` is
/// its element id and its debug selector; `pick` gets the entry clicked.
pub(crate) fn picker(
    id: &'static str,
    tip: &'static str,
    choices: Vec<Choice>,
    shown: &Choice,
    anchor: Anchor,
    pick: impl Fn(&Choice, &mut App) + 'static,
) -> AnyElement {
    let (pick, current) = (Rc::new(pick), shown.id);
    Button::new(id)
        .debug_selector(move || id.to_owned())
        .ghost()
        .icon(Icon::default().path("icons/server.svg"))
        .label(shown.name.clone())
        .dropdown_caret(true)
        .tip(tip)
        .dropdown_menu_with_anchor(anchor, move |menu, window, cx| {
            choices
                .iter()
                .fold(Menu::new(), |rows, entry| {
                    let detail = if entry.ready {
                        ""
                    } else {
                        words::SWITCH_OFFLINE.get()
                    };
                    let (pick, picked) = (Rc::clone(&pick), entry.clone());
                    let item = choice(
                        MENU_WIDTH,
                        entry.name.clone(),
                        detail,
                        entry.id == current,
                        !entry.ready,
                    )
                    .on_click(move |_, _, cx| pick(&picked, cx));
                    rows.tall_item(item, choice_extra(MENU_WIDTH, 0., detail))
                })
                .build(menu.min_w(px(MENU_WIDTH)), window, cx)
        })
        .into_any_element()
}
