//! The one pick control: a button showing the choice in use that drops down
//! the others, each row drawn by [`choice_with_lead`]. It alone decides
//! whether the button opens, greys its caret, and keeps a row that is
//! checked or held from writing.

use std::rc::Rc;

use gpui::{
    Anchor, App, ElementId, IntoElement, ParentElement as _, SharedString, Styled as _, Window,
    div, px,
};
use gpui_component::button::Button;
use gpui_component::menu::{DropdownMenu as _, PopupMenu, PopupMenuItem};
use gpui_component::{ActiveTheme as _, Disableable as _};

use super::{
    CHECK_GAP, CHECK_WIDTH, Lead, MENU_WIDTH, choice_extra, choice_with_lead, lines_extra,
    text_width,
};
use crate::menu::Menu;
use crate::parts::{Dense as _, MenuCaret as _};
use crate::probe::Probe as _;
use crate::type_ramp::TypeRamp as _;

/// How wide the name on a [`pick_button`] gets before it is cut.
const NAME_CAP: f32 = 180.;

/// One choice of a picker: its name, the line under it, and whether it is
/// the current one.
#[derive(Debug, Clone)]
pub struct Pick {
    /// Its name.
    pub label: SharedString,
    /// The line under it.
    pub detail: SharedString,
    /// It is the current one.
    pub checked: bool,
}

/// A row of a [`pick_button`]'s menu, described when the menu opens.
#[derive(Debug, Clone)]
pub struct PickRow {
    /// Its name, explanation and whether it is current.
    pub pick: Pick,
    /// The mark between its check and its name.
    pub lead: Option<Lead>,
    /// It shows its explanation and can't be picked.
    pub disabled: bool,
    /// A separator stands between it and the row before.
    pub separate: bool,
    /// It can be picked while checked, so that picking it takes the check off:
    /// a row of a menu that ticks several.
    pub toggle: bool,
}

impl PickRow {
    /// A row named `label` with `detail` under it, checked when `checked`,
    /// with no mark or separator, that can be picked.
    #[must_use]
    pub fn new(
        label: impl Into<SharedString>,
        detail: impl Into<SharedString>,
        checked: bool,
    ) -> Self {
        Self {
            pick: Pick {
                label: label.into(),
                detail: detail.into(),
                checked,
            },
            lead: None,
            disabled: false,
            separate: false,
            toggle: false,
        }
    }

    /// [`PickRow::new`] of `label` and `checked` with no explanation.
    #[must_use]
    pub fn plain(label: impl Into<SharedString>, checked: bool) -> Self {
        Self::new(label, SharedString::default(), checked)
    }
}

/// A run of a picker's items under a heading, such as one provider's
/// models.
#[derive(Debug, Clone, Default)]
pub struct PickGroup {
    /// The heading over it, if any.
    pub heading: Option<SharedString>,
    /// Its items.
    pub picks: Vec<Pick>,
    /// Why none of its items can be chosen now, said under them.
    pub held: Option<SharedString>,
}

/// `button` showing `shown`, its name cut past [`NAME_CAP`], that drops down
/// one row for each of `values` from `anchor`: the compact face, for a bar or
/// a header.
///
/// `blocked` holds it off; so does having no value. `describe` makes the row
/// for a value and its place in `values` when the menu opens, and `choose`
/// runs with a value picked that wasn't checked. Set the button's id, probe,
/// icon, mark, loading and variant before handing it over; its name, caret
/// and disabled state are this function's.
pub fn pick_button<T: 'static>(
    button: Button,
    shown: impl Into<SharedString>,
    anchor: Anchor,
    blocked: bool,
    values: impl AsRef<[T]> + 'static,
    describe: impl Fn(usize, &T, &App) -> PickRow + 'static,
    choose: impl Fn(&T, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let shown = shown.into();
    let name = div()
        .max_w(px(NAME_CAP))
        .truncate()
        .text_left()
        .child(shown.clone());
    let button = button
        .accessibility_label(shown)
        .child(div().flex_grow(1.).min_w_0().child(name));
    labelled_pick_button(button, anchor, blocked, values, describe, choose)
}

/// [`pick_button`] on a `button` that already has its label, which takes
/// whatever width the button has: for a form's row, or a button that sets
/// its own limit. The other inputs are [`pick_button`]'s.
pub fn labelled_pick_button<T: 'static>(
    button: Button,
    anchor: Anchor,
    blocked: bool,
    values: impl AsRef<[T]> + 'static,
    describe: impl Fn(usize, &T, &App) -> PickRow + 'static,
    choose: impl Fn(&T, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let count = values.as_ref().len();
    let values = Rc::new(values);
    let choose = Rc::new(choose);
    trigger(button, anchor, blocked, count, move |menu, window, cx| {
        let mut rows = Menu::new();
        for (index, value) in (*values).as_ref().iter().enumerate() {
            let (values, choose) = (Rc::clone(&values), Rc::clone(&choose));
            rows = add_row(rows, describe(index, value, cx), move |window, cx| {
                if let Some(value) = (*values).as_ref().get(index) {
                    choose(value, window, cx);
                }
            });
        }
        build(rows, menu, window, cx)
    })
}

/// A Settings control named `id` showing `shown`, dropping down `picks`,
/// the current one checked.
///
/// It is off while `blocked` or with no pick. `choose` runs with the place in
/// `picks` of an unchecked one picked.
pub fn picker(
    id: impl Into<ElementId>,
    shown: impl Into<SharedString>,
    blocked: bool,
    picks: Vec<Pick>,
    choose: impl Fn(usize, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let group = PickGroup {
        picks,
        ..PickGroup::default()
    };
    grouped_picker(id, shown, blocked, vec![group], choose)
}

/// [`picker`] with its items in `groups`, each after its heading: a model
/// picker by provider.
///
/// `id` names the button, `shown` is what it reads and `blocked` holds it
/// off, as does having no item and no `held` note to read. `choose` counts
/// items across the groups.
pub fn grouped_picker(
    id: impl Into<ElementId>,
    shown: impl Into<SharedString>,
    blocked: bool,
    groups: Vec<PickGroup>,
    choose: impl Fn(usize, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let id = id.into();
    let probe = id.to_string();
    let button = Button::new(id)
        .dense()
        .outline()
        .probe(probe)
        .min_w(px(crate::settings_parts::CONTROL_WIDTH))
        .max_w_full()
        .label(shown);
    grouped_pick_button(button, blocked, groups, choose)
}

/// [`grouped_picker`]'s menu on `button`, whose label and width the caller
/// sets: one beside the field it fills stays as narrow as its word.
///
/// `blocked` holds the button off, as does having no item and no `held` note
/// to read. `choose` counts items across the groups.
pub fn grouped_pick_button(
    button: Button,
    blocked: bool,
    groups: Vec<PickGroup>,
    choose: impl Fn(usize, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let count = groups
        .iter()
        .map(|group| group.picks.len() + usize::from(group.held.is_some()))
        .sum();
    let choose = Rc::new(choose);
    trigger(
        button,
        Anchor::TopRight,
        blocked,
        count,
        move |menu, window, cx| {
            let mut rows = Menu::new();
            let mut index = 0;
            for group in &groups {
                if let Some(heading) = &group.heading {
                    rows = rows.heading(heading.clone());
                }
                for pick in &group.picks {
                    let (choose, picked) = (Rc::clone(&choose), index);
                    index += 1;
                    let Pick {
                        label,
                        detail,
                        checked,
                    } = pick.clone();
                    let row = PickRow {
                        disabled: group.held.is_some(),
                        ..PickRow::new(label, detail, checked)
                    };
                    rows = add_row(rows, row, move |window, cx| choose(picked, window, cx));
                }
                if let Some(why) = group.held.clone() {
                    rows = add_note(rows, why);
                }
            }
            build(rows, menu, window, cx)
        },
    )
}

/// `button` with its caret, off while `blocked` or while its menu has
/// `count` of nothing, dropping `menu` from `anchor`.
fn trigger(
    button: Button,
    anchor: Anchor,
    blocked: bool,
    count: usize,
    menu: impl Fn(PopupMenu, &mut Window, &mut gpui::Context<'_, PopupMenu>) -> PopupMenu + 'static,
) -> impl IntoElement {
    let off = blocked || count == 0;
    button
        .disabled(off)
        .menu_caret(off)
        .dropdown_menu_with_anchor(anchor, menu)
}

/// `rows` with `row` added. `activate` runs when it is picked, unless it is
/// checked or disabled: the menu closes and nothing is written.
fn add_row(rows: Menu, row: PickRow, activate: impl Fn(&mut Window, &mut App) + 'static) -> Menu {
    let PickRow {
        pick,
        lead,
        disabled,
        separate,
        toggle,
    } = row;
    let lead_column = lead.as_ref().map_or(0., |lead| lead.width + CHECK_GAP);
    let extra = choice_extra(MENU_WIDTH, lead_column, &pick.detail);
    let item = choice_with_lead(
        MENU_WIDTH,
        lead,
        pick.label,
        pick.detail,
        pick.checked,
        disabled,
    );
    let item = if (pick.checked && !toggle) || disabled {
        item
    } else {
        item.on_click(move |_, window, cx| activate(window, cx))
    };
    let rows = if separate { rows.separator() } else { rows };
    rows.tall_item(item, extra)
}

/// `rows` with the muted line `why` under them, lined up with the names.
fn add_note(rows: Menu, why: SharedString) -> Menu {
    let text = text_width(MENU_WIDTH);
    let extra = lines_extra(text, &why);
    rows.tall_item(
        PopupMenuItem::element(move |_, cx| {
            div()
                .ml(px(CHECK_WIDTH + CHECK_GAP))
                .w(px(text))
                .text_small()
                .text_color(cx.theme().muted_foreground)
                .child(why.clone())
        })
        .disabled(true),
        extra,
    )
}

/// `rows` laid on `menu`, [`MENU_WIDTH`] wide and scrolling only when they
/// outgrow `window`. `cx` reads the theme.
fn build(rows: Menu, menu: PopupMenu, window: &Window, cx: &App) -> PopupMenu {
    rows.build(menu.min_w(px(MENU_WIDTH)).max_w(px(MENU_WIDTH)), window, cx)
}
