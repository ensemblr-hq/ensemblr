//! The Environment picker Settings and the new-Project dialogs share: a
//! ghost button named for the chosen Environment's Machine, with the server
//! icon and a caret, dropping a menu of every Environment, the ones not
//! connected greyed. It looks like the composer's Environment picker.

use std::rc::Rc;

use ensemblr_ui::menu::Menu;
use ensemblr_ui::settings_parts::choices::{MENU_WIDTH, choice, choice_extra};
use ensemblr_ui::tooltip::Tipped as _;
use gpui::{Anchor, AnyElement, App, InteractiveElement as _, IntoElement as _, px};
use gpui_component::Icon;
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::menu::DropdownMenu as _;

use crate::state::environments::list::Choice;
use crate::strings::environments as words;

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
