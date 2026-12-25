//! The Environment picker Settings and the new-Project dialogs share: a
//! ghost button named for the chosen Environment's Machine, with the server
//! icon and a caret, dropping a menu of every Environment, the ones not
//! connected greyed. It looks like the composer's Environment picker.

use ensemblr_core::EnvironmentId;

use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::settings_parts::choices::{Pick, PickRow, pick_button};
use ensemblr_ui::tooltip::Tipped as _;
use gpui::{Anchor, AnyElement, App, InteractiveElement as _, IntoElement as _, SharedString};
use gpui_component::Icon;
use gpui_component::button::{Button, ButtonVariants as _};

use crate::model::environment_picker::PickerFacts;
use crate::state::environments::list::Choice;
use crate::strings::environments as words;
use crate::strings::picker as words_of;

/// The picker of the Machine a New Workspace dialog makes the Workspace on
/// (ADR 0263), with the composer's picker's states and words: `facts` lists
/// them, `pick` gets the Environment of the entry picked, and `id` is its
/// element id and its debug selector. While one is made, `held` turns it off
/// and greys its caret; `style` gives it the look of the buttons beside it.
pub(crate) fn for_new(
    id: &'static str,
    facts: PickerFacts,
    (held, style): (bool, fn(Button) -> Button),
    pick: impl Fn(EnvironmentId, &mut App) + 'static,
) -> AnyElement {
    let tip = words_of::runs_on(&facts.current);
    pick_button(
        style(face(id, tip.into()))
            .dense()
            .icon(Icon::default().path("icons/server.svg")),
        facts.current,
        Anchor::TopRight,
        held,
        facts.choices,
        |_, entry, _| {
            let detail: SharedString = match &entry.unavailable {
                Some(why) => words_of::unavailable(why).into(),
                None if entry.clones => words_of::CLONES_FIRST.into(),
                None => SharedString::default(),
            };
            PickRow {
                pick: Pick {
                    label: entry.name.clone().into(),
                    detail,
                    checked: entry.current,
                },
                lead: None,
                disabled: entry.unavailable.is_some(),
                separate: false,
            }
        },
        move |entry, _, cx| pick(entry.env, cx),
    )
    .into_any_element()
}

/// The button both pickers are: `tip`, with `id` as its element id, probe and
/// debug selector. The caller adds the server icon and the variant.
fn face(id: &'static str, tip: SharedString) -> Button {
    Button::new(id)
        .debug_selector(move || id.to_owned())
        .tip(tip)
        .probe(id)
}

/// The picker for `choices` with `shown` on its face, its menu dropping
/// from its `anchor` corner; `tip` says what the choice is for. `id` is
/// its element id and its debug selector; `pick` gets another entry picked.
pub(crate) fn picker(
    id: &'static str,
    tip: &'static str,
    choices: Vec<Choice>,
    shown: &Choice,
    anchor: Anchor,
    pick: impl Fn(&Choice, &mut App) + 'static,
) -> AnyElement {
    let current = shown.id;
    pick_button(
        face(id, tip.into())
            .ghost()
            .icon(Icon::default().path("icons/server.svg")),
        shown.name.clone(),
        anchor,
        false,
        choices,
        move |_, entry, _| {
            let detail = if entry.ready {
                ""
            } else {
                words::SWITCH_OFFLINE.get()
            };
            PickRow {
                pick: Pick {
                    label: entry.name.clone().into(),
                    detail: detail.into(),
                    checked: entry.id == current,
                },
                lead: None,
                disabled: !entry.ready,
                separate: false,
            }
        },
        move |entry, _, cx| pick(entry, cx),
    )
    .into_any_element()
}
