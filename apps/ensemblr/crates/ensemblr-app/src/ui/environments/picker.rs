//! The Environment picker Settings and the new-Project dialogs share: a
//! ghost button named for the chosen Environment's Machine, with the server
//! icon and a caret, dropping a menu of every Environment, the ones not
//! connected greyed. It looks like the composer's Environment picker.

use std::rc::Rc;

use ensemblr_core::EnvironmentId;

use ensemblr_ui::menu::Menu;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::settings_parts::choices::{MENU_WIDTH, choice, choice_extra};
use ensemblr_ui::tooltip::Tipped as _;
use gpui::{Anchor, AnyElement, App, InteractiveElement as _, IntoElement as _, SharedString, px};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::menu::DropdownMenu as _;
use gpui_component::{Disableable as _, Icon};

use crate::model::environment_picker::PickerFacts;
use crate::state::environments::list::Choice;
use crate::strings::create_from as lists;
use crate::strings::environments as words;
use crate::strings::picker as words_of;

/// The picker of the Machine a New Workspace dialog makes the Workspace on
/// (ADR 0263), with the composer's picker's states and words: `facts` lists
/// them, `held` turns it off while one is made, and `pick` gets the
/// Environment of the entry clicked. `id` is its element id and its debug
/// selector.
pub(crate) fn for_new(
    id: &'static str,
    facts: PickerFacts,
    held: bool,
    pick: impl Fn(EnvironmentId, &mut App) + 'static,
) -> AnyElement {
    let (pick, choices) = (Rc::new(pick), facts.choices);
    face(id, facts.current, lists::MACHINE_TIP.get())
        .dense()
        .disabled(held)
        .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, window, cx| {
            choices
                .iter()
                .fold(Menu::new(), |rows, entry| {
                    let detail: SharedString = match &entry.unavailable {
                        Some(why) => words_of::unavailable(why).into(),
                        None if entry.clones => words_of::CLONES_FIRST.into(),
                        None => SharedString::default(),
                    };
                    let (pick, env) = (Rc::clone(&pick), entry.env);
                    let item = choice(
                        MENU_WIDTH,
                        entry.name.clone(),
                        detail.clone(),
                        entry.current,
                        entry.unavailable.is_some(),
                    )
                    .on_click(move |_, _, cx| pick(env, cx));
                    rows.tall_item(item, choice_extra(MENU_WIDTH, 0., &detail))
                })
                .build(menu.min_w(px(MENU_WIDTH)), window, cx)
        })
        .into_any_element()
}

/// The ghost button both pickers show: the server icon, the chosen Machine's
/// `name`, a caret and `tip`, with `id` as its element id and debug
/// selector.
fn face(id: &'static str, name: impl Into<SharedString>, tip: &'static str) -> Button {
    Button::new(id)
        .debug_selector(move || id.to_owned())
        .ghost()
        .icon(Icon::default().path("icons/server.svg"))
        .label(name.into())
        .dropdown_caret(true)
        .tip(tip)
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
    face(id, shown.name.clone(), tip)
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
