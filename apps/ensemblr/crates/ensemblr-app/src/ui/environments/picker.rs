//! The Environment picker Settings and the new-Project dialogs share: a
//! ghost button named for the chosen Environment's Machine, with the server
//! icon and a caret, dropping a menu of every Environment, the ones not
//! connected greyed. It looks like the composer's Environment picker.

use std::rc::Rc;

use ensemblr_core::EnvironmentId;

use ensemblr_ui::menu::Menu;
use ensemblr_ui::parts::{Dense as _, MenuCaret as _};
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::settings_parts::choices::{MENU_WIDTH, choice, choice_extra};
use ensemblr_ui::tooltip::Tipped as _;
use gpui::{
    Anchor, AnyElement, App, InteractiveElement as _, IntoElement as _, ParentElement as _,
    SharedString, Styled as _, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::menu::DropdownMenu as _;
use gpui_component::{Disableable as _, Icon, h_flex};

use crate::model::environment_picker::PickerFacts;
use crate::state::environments::list::Choice;
use crate::strings::environments as words;
use crate::strings::picker as words_of;

/// The picker of the Machine a New Workspace dialog makes the Workspace on
/// (ADR 0263), with the composer's picker's states and words: `facts` lists
/// them, `pick` gets the Environment of the entry clicked, and `id` is its
/// element id and its debug selector. While one is made, `held` turns it off
/// and greys its caret; `style` gives it the look of the buttons beside it.
pub(crate) fn for_new(
    id: &'static str,
    facts: PickerFacts,
    (held, style): (bool, fn(Button) -> Button),
    pick: impl Fn(EnvironmentId, &mut App) + 'static,
) -> AnyElement {
    let (pick, choices) = (Rc::new(pick), facts.choices);
    let tip = words_of::runs_on(&facts.current);
    let name = div().max_w(px(NAME_WIDTH)).truncate().child(facts.current);
    style(face(id, tip.into()))
        .child(
            h_flex()
                .gap_2()
                .child(Icon::default().path("icons/server.svg"))
                .child(name),
        )
        .dense()
        .disabled(held)
        .menu_caret(held)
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

/// The widest a dialog's bar shows a Machine's name before cutting it.
const NAME_WIDTH: f32 = 180.;

/// The button both pickers are: `tip`, with `id` as its element id, probe and
/// debug selector. The caller adds the server icon, the chosen Machine's
/// name, the variant and the caret.
fn face(id: &'static str, tip: SharedString) -> Button {
    Button::new(id)
        .debug_selector(move || id.to_owned())
        .tip(tip)
        .probe(id)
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
    face(id, tip.into())
        .ghost()
        .icon(Icon::default().path("icons/server.svg"))
        .label(shown.name.clone())
        .dropdown_caret(true)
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
