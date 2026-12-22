//! The two ways a Settings pane offers one of several choices: radios in a
//! group's box, and a picker that drops a menu down from a row, its items
//! drawn by [`choice`] (Concierge's `ui/access.rs`, moved with them).
//!
//! gpui-component's `RadioGroup` makes every radio a Tab stop and has no
//! arrow keys, so the radios here are a list of their own: the list is the
//! one Tab stop and its focused radio draws the focus ring. Up, Down, Left
//! and Right move the focus, skipping disabled radios and wrapping; Space
//! or Enter chooses the focused radio, so passing over a radio that asks
//! to be confirmed doesn't ask. A click chooses at once.

use std::cell::Cell;
use std::rc::Rc;

use crate::menu::Menu;
use crate::parts::{Dense as _, SmallText as _};
use crate::probe::Probe as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    Anchor, AnyElement, App, ElementId, FocusHandle, FontWeight, InteractiveElement as _,
    IntoElement, KeyDownEvent, Keystroke, ParentElement as _, SharedString, Styled as _, Window,
    div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::menu::{DropdownMenu as _, PopupMenu, PopupMenuItem};
use gpui_component::radio::Radio;
use gpui_component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, ThemeStyled as _, h_flex,
    v_flex,
};

use super::{group, note};

mod segmented;
pub use segmented::{INSET as SEGMENT_INSET, fills as segment_fills, segmented};

/// One choice: its name, the line under it, and whether it can be chosen.
#[derive(Debug, Clone)]
pub struct Choice {
    /// Its name.
    pub label: SharedString,
    /// The line under it.
    pub detail: SharedString,
    /// It can be chosen.
    pub enabled: bool,
}

/// A choice led by a mark: an icon that says what its name doesn't.
#[expect(missing_debug_implementations, reason = "its mark is an element")]
pub struct Marked {
    /// The choice, its label the name drawn after the mark.
    pub choice: Choice,
    /// What is drawn before the name.
    pub mark: AnyElement,
    /// What the radio is called to a screen reader, the mark's word included.
    pub spoken: SharedString,
}

/// One radio's content: a choice, and its mark with its spoken name.
struct Entry {
    choice: Choice,
    mark: Option<(AnyElement, SharedString)>,
}

/// What a choice does when picked: it gets the choice's index.
/// What a picker runs with the index of the item picked.
pub type Choose = Rc<dyn Fn(usize, &mut Window, &mut App)>;

/// The keyboard focus of a list of radios: its one Tab stop, and the radio
/// the focus ring is on while the list has the keyboard.
#[derive(Debug)]
pub struct RadioFocus {
    handle: FocusHandle,
    ring: Rc<Cell<Option<usize>>>,
}

impl RadioFocus {
    /// A list's focus, with the ring on nothing yet.
    pub fn new(cx: &App) -> Self {
        Self {
            handle: cx.focus_handle(),
            ring: Rc::default(),
        }
    }

    /// The Tab stop, for a test to focus.
    #[must_use]
    pub const fn handle(&self) -> &FocusHandle {
        &self.handle
    }
}

/// A list of radios: its id, its focus, the choice checked, and whether
/// every choice is disabled.
#[derive(Debug, Clone, Copy)]
pub struct Radios<'a> {
    /// Its element id.
    pub id: &'static str,
    /// Its focus.
    pub focus: &'a RadioFocus,
    /// The choice checked.
    pub chosen: Option<usize>,
    /// Every choice is disabled.
    pub locked: bool,
}

/// An unpicked radio's ring at the control edge's 3:1 (WCAG 1.4.11), drawn
/// over gpui-component's, which takes the text fields' faint border. It
/// sits where that indicator does: 1 rem, an eighth of it down.
fn edge(cx: &App) -> impl IntoElement {
    let size = gpui::rems(1.);
    div()
        .absolute()
        .top(size * 0.125)
        .left_0()
        .size(size)
        .rounded_full()
        .border_1()
        .border_color(crate::theme::control_edge(cx))
}

/// `choices` as radios in a group's box, a hairline between each two.
/// `choose` runs with the index the user picks: a click, or Space or Enter
/// on the focused radio.
///
/// `list` names the radios and holds their focus and state, `choices` are
/// drawn in order, and `window` and `cx` draw them. Returns the group.
pub fn radios(
    list: Radios<'_>,
    choices: Vec<Choice>,
    choose: impl Fn(usize, &mut Window, &mut App) + 'static,
    window: &Window,
    cx: &App,
) -> AnyElement {
    let entries = choices
        .into_iter()
        .map(|choice| Entry { choice, mark: None })
        .collect();
    listed(list, entries, Rc::new(choose), window, cx)
}

/// [`radios`] with a mark before each name.
///
/// `list`, `choose`, `window` and `cx` are [`radios`]'s, and `choices` are
/// drawn in order. Returns the group.
pub fn marked_radios(
    list: Radios<'_>,
    choices: Vec<Marked>,
    choose: impl Fn(usize, &mut Window, &mut App) + 'static,
    window: &Window,
    cx: &App,
) -> AnyElement {
    let entries = choices
        .into_iter()
        .map(|marked| Entry {
            choice: marked.choice,
            mark: Some((marked.mark, marked.spoken)),
        })
        .collect();
    listed(list, entries, Rc::new(choose), window, cx)
}

/// `radio` named by `entry`: its label alone, or its mark and label in one
/// line, muted when not `readable`. `cx` reads the theme.
fn named(radio: Radio, entry: Entry, readable: bool, cx: &App) -> Radio {
    let Entry { choice, mark } = entry;
    let radio = match mark {
        None => radio.label(choice.label),
        Some((mark, spoken)) => radio.accessibility_label(spoken).child(
            h_flex()
                .gap(px(crate::space::INLINE))
                .when(!readable, |line| {
                    line.text_color(cx.theme().muted_foreground)
                })
                .child(mark)
                .child(choice.label),
        ),
    };
    radio.when(!choice.detail.is_empty(), |radio| {
        radio.child(note(choice.detail, cx))
    })
}

/// Where one radio stands in its list.
struct Spot {
    /// The list's id.
    id: &'static str,
    /// The radio's place in the list.
    index: usize,
    /// It is the choice made.
    checked: bool,
    /// It takes a click.
    enabled: bool,
    /// Drawn at full strength: enabled, or the chosen value of a locked list,
    /// which keeps reading while the other choices dim.
    readable: bool,
    /// The place the focus ring is on, when the list has the keyboard.
    ringed: Option<usize>,
}

/// One row of a list: `entry` as the radio at `spot`, running `choose` on a
/// click. `window` and `cx` draw it.
///
/// The ring of `focus` follows a click, so Enter after it means this choice
/// and not one the arrows left the ring on.
fn radio_row(
    spot: &Spot,
    entry: Entry,
    focus: &RadioFocus,
    choose: Choose,
    window: &Window,
    cx: &App,
) -> AnyElement {
    let index = spot.index;
    let clicked = Rc::clone(&focus.ring);
    let radio = named(
        Radio::new(ElementId::from((spot.id, index))),
        entry,
        spot.readable,
        cx,
    );
    let radio = radio
        .checked(spot.checked)
        .disabled(!spot.readable)
        .tab_stop(false)
        .when(spot.ringed == Some(index), |radio| {
            radio.focus_ring_style(window, cx)
        })
        .when(spot.enabled, |radio| {
            radio.on_click(move |_, window, cx| {
                clicked.set(Some(index));
                choose(index, window, cx);
            })
        });
    div()
        .px(px(crate::space::CARD))
        .py_3()
        .child(
            div()
                .relative()
                .child(radio)
                .when(!spot.checked, |cell| cell.child(edge(cx))),
        )
        .into_any_element()
}

/// The group `radios` and `marked_radios` draw: `entries` as the radios of
/// `list`, each running `choose` with its index. `window` and `cx` draw them.
fn listed(
    list: Radios<'_>,
    entries: Vec<Entry>,
    choose: Choose,
    window: &Window,
    cx: &App,
) -> AnyElement {
    let Radios {
        id,
        focus,
        chosen,
        locked,
    } = list;
    let enabled: Vec<bool> = entries
        .iter()
        .map(|entry| entry.choice.enabled && !locked)
        .collect();
    let ringed = ringed(focus, &enabled, chosen, window);
    let rows = entries
        .into_iter()
        .enumerate()
        .map(|(index, entry)| {
            let checked = chosen == Some(index);
            let enabled = enabled.get(index).copied().unwrap_or(false);
            let spot = Spot {
                id,
                index,
                checked,
                enabled,
                readable: enabled || (locked && checked),
                ringed,
            };
            radio_row(&spot, entry, focus, choose.clone(), window, cx)
        })
        .collect();
    keyed(id, focus, enabled, chosen, choose)
        .child(group(rows, cx))
        .into_any_element()
}

/// The one Tab stop of a list of choices, radios or segments: the arrows
/// move the focus ring over the `enabled` choices and Space or Enter runs
/// `choose` on the ringed one.
pub(super) fn keyed(
    id: &'static str,
    focus: &RadioFocus,
    enabled: Vec<bool>,
    chosen: Option<usize>,
    choose: Choose,
) -> gpui::Stateful<gpui::Div> {
    let locked = !enabled.iter().any(|enabled| *enabled);
    let moved = Rc::clone(&focus.ring);
    div()
        .id(id)
        .track_focus(&focus.handle.clone().tab_stop(!locked))
        .on_key_down(move |event: &KeyDownEvent, window, cx| {
            let Some(key) = radio_key(&event.keystroke) else {
                return;
            };
            cx.stop_propagation();
            let from = ring(&enabled, moved.get(), chosen);
            match key {
                RadioKey::Move(forward) => {
                    if let Some(next) = next_choice(&enabled, from, forward) {
                        moved.set(Some(next));
                        window.refresh();
                    }
                }
                RadioKey::Pick => {
                    if let Some(index) = from {
                        choose(index, window, cx);
                    }
                }
            }
        })
}

/// The choice the focus ring is on, once the list has the keyboard: none
/// while it doesn't, and the list starts from the choice the next time.
pub(super) fn ringed(
    focus: &RadioFocus,
    enabled: &[bool],
    chosen: Option<usize>,
    window: &Window,
) -> Option<usize> {
    if !focus.handle.is_focused(window) {
        focus.ring.set(None);
        return None;
    }
    ring(enabled, focus.ring.get(), chosen)
}

/// What a key does to a list of radios.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RadioKey {
    /// Moves the focus forward (Down, Right) or back (Up, Left).
    Move(bool),
    /// Chooses the focused radio (Space, Enter).
    Pick,
}

fn radio_key(keystroke: &Keystroke) -> Option<RadioKey> {
    if keystroke.modifiers.number_of_modifiers() > 0 {
        return None;
    }
    match keystroke.key.as_str() {
        "down" | "right" => Some(RadioKey::Move(true)),
        "up" | "left" => Some(RadioKey::Move(false)),
        "space" | "enter" => Some(RadioKey::Pick),
        _ => None,
    }
}

/// The radio the focus ring is on: where the arrows put it, else the one
/// checked, else the first enabled one. A radio that has since been
/// disabled can't hold it.
fn ring(enabled: &[bool], moved: Option<usize>, chosen: Option<usize>) -> Option<usize> {
    let usable = |index: &usize| enabled.get(*index).copied().unwrap_or(false);
    moved
        .filter(usable)
        .or(chosen.filter(usable))
        .or_else(|| enabled.iter().position(|enabled| *enabled))
}

/// The enabled choice after `from`, or before it when not `forward`,
/// wrapping round the ends. From no choice, the first or last enabled one.
/// `None` when no other choice is enabled.
#[must_use]
pub fn next_choice(enabled: &[bool], from: Option<usize>, forward: bool) -> Option<usize> {
    let count = enabled.len();
    if count == 0 {
        return None;
    }
    let start = match (from, forward) {
        (Some(from), _) => from,
        (None, true) => count - 1,
        (None, false) => 0,
    };
    (1..=count)
        .map(|step| {
            if forward {
                (start + step) % count
            } else {
                (start + count - step % count) % count
            }
        })
        .find(|index| enabled.get(*index).copied().unwrap_or(false))
        .filter(|index| Some(*index) != from)
}

/// One item of a [`picker`]'s menu.
#[derive(Debug, Clone)]
pub struct Pick {
    /// Its name.
    pub label: SharedString,
    /// The line under it.
    pub detail: SharedString,
    /// It is the current one.
    pub checked: bool,
}

/// A button showing `shown` that drops down `picks`, each with its line
/// and the current one checked, as the composer's Model picker does.
/// `choose` runs with the index of the item picked, the checked one too:
/// it may stand in for a saved choice that is gone. It draws disabled when
/// `disabled` is set or `picks` is empty: nothing to pick, nothing to open.
pub fn picker(
    id: impl Into<ElementId>,
    shown: impl Into<SharedString>,
    disabled: bool,
    picks: Vec<Pick>,
    choose: impl Fn(usize, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    picker_marked(id, shown, disabled, false, picks, choose)
}

/// [`picker`], in the theme's warning colour when `warning`: for the one
/// choice that deserves a second look, such as Never ask. Disabled when
/// `disabled` is set or `picks` is empty.
pub fn picker_marked(
    id: impl Into<ElementId>,
    shown: impl Into<SharedString>,
    disabled: bool,
    warning: bool,
    picks: Vec<Pick>,
    choose: impl Fn(usize, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let choose: Choose = Rc::new(choose);
    let empty = picks.is_empty();
    let group = PickGroup {
        picks,
        ..PickGroup::default()
    };
    let id = id.into();
    let probe = id.to_string();
    let button = Button::new(id).dense().outline().probe(probe);
    let button = if warning { button.warning() } else { button };
    button
        .min_w(px(super::CONTROL_WIDTH))
        .max_w_full()
        .label(shown)
        .dropdown_caret(true)
        .disabled(disabled || empty)
        // Pickers sit at a row's right end: the menu opens leftwards from
        // there, so it stays over its card and off the window's edge.
        .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, window, cx| {
            pick_menu(menu, MENU_WIDTH, std::slice::from_ref(&group), &choose, window, cx)
        })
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

/// [`picker`] with its items in `groups`, each after a separator and its
/// heading: a model picker by provider. `choose` counts items across the
/// groups. Disabled when `disabled` is set or no group has an item or a
/// `held` note to read.
pub fn grouped_picker(
    id: impl Into<ElementId>,
    shown: impl Into<SharedString>,
    disabled: bool,
    groups: Vec<PickGroup>,
    choose: impl Fn(usize, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let choose: Choose = Rc::new(choose);
    let nothing = groups
        .iter()
        .all(|group| group.picks.is_empty() && group.held.is_none());
    let id = id.into();
    let probe = id.to_string();
    Button::new(id)
        .dense()
        .outline()
        .probe(probe)
        .min_w(px(super::CONTROL_WIDTH))
        .max_w_full()
        .label(shown)
        .dropdown_caret(true)
        .disabled(disabled || nothing)
        .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, window, cx| {
            pick_menu(menu, MENU_WIDTH, &groups, &choose, window, cx)
        })
}

/// `groups` as `menu`'s items, `width` wide and scrolling only when they
/// outgrow the window: each group under its heading, every item a
/// [`choice`], a held group's items disabled with why under them. `choose`
/// runs with an item's index across the groups.
pub fn pick_menu(
    menu: PopupMenu,
    width: f32,
    groups: &[PickGroup],
    choose: &Choose,
    window: &Window,
    cx: &App,
) -> PopupMenu {
    let mut rows = Menu::new();
    let mut index = 0;
    for group in groups {
        if let Some(heading) = &group.heading {
            rows = rows.heading(heading.clone());
        }
        for pick in &group.picks {
            let (choose, picked) = (choose.clone(), index);
            index += 1;
            rows = rows.tall_item(
                choice(
                    width,
                    pick.label.clone(),
                    pick.detail.clone(),
                    pick.checked,
                    group.held.is_some(),
                )
                .on_click(move |_, window, cx| choose(picked, window, cx)),
                choice_extra(width, 0., &pick.detail),
            );
        }
        if let Some(why) = group.held.clone() {
            let text = text_width(width);
            let extra = lines_extra(text, &why);
            rows = rows.tall_item(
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
            );
        }
    }
    rows.build(menu.min_w(px(width)).max_w(px(width)), window, cx)
}

/// About how wide a character of [`crate::type_ramp::SMALL`] text is, on
/// the wide side, so a reason's lines are counted high.
const SMALL_CHAR: f32 = 7.;

/// How many lines of small text `detail` takes in `text` pixels.
#[expect(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a line count of a short string"
)]
fn lines(text: f32, detail: &str) -> u32 {
    let per_line = (text / SMALL_CHAR).max(1.);
    (detail.chars().count() as f32 / per_line).ceil() as u32
}

/// The pixels a disabled line of `detail` takes past a menu row.
fn lines_extra(text: f32, detail: &str) -> u32 {
    (lines(text, detail) * 18).saturating_sub(26)
}

/// The pixels a [`choice`] in a menu `width` wide, with `lead` pixels
/// before its title, takes past a menu row: its padding and title, and
/// `detail`'s lines under it. Counted high, so a menu scrolls before it
/// outgrows the window. Returns the pixels past one row.
///
/// An empty `detail` is a one-line choice with no padding of its own, which
/// is exactly a row, so it takes nothing past one. Otherwise the height is
/// `py_1` (8) and the title's line (20), then `gap_1` (4) and each line of
/// the detail (18 each).
#[must_use]
pub fn choice_extra(width: f32, lead: f32, detail: &str) -> u32 {
    if detail.is_empty() {
        return 0;
    }
    let height = 8 + 20 + 4 + 18 * lines(text_width(width) - lead, detail);
    height.saturating_sub(26)
}

/// How wide the menus are, so a reason wraps instead of stretching them.
pub const MENU_WIDTH: f32 = 340.;

/// How wide the check column is: an extra-small icon.
const CHECK_WIDTH: f32 = 12.;

/// The space between the check and an item's text.
const CHECK_GAP: f32 = 8.;

/// How wide an item's own icon is: a small icon.
const ICON_WIDTH: f32 = 14.;

/// How wide an item's text gets in a menu `width` wide: the menu less its
/// check column and padding.
fn text_width(width: f32) -> f32 {
    width - 40. - CHECK_WIDTH - CHECK_GAP
}

/// A menu item for a menu `width` wide: its name, and a line under it saying
/// what it does or why it can't be chosen. The item draws its own check,
/// beside the name: the menu's check centres on the whole item, between the
/// two lines.
pub fn choice(
    width: f32,
    title: impl Into<SharedString>,
    detail: impl Into<SharedString>,
    checked: bool,
    disabled: bool,
) -> PopupMenuItem {
    choice_with_icon(width, None, title, detail, checked, disabled)
}

/// A menu item whose detail is a word or two, set on the title's line at
/// the right in the muted colour, so a list of close choices (thinking
/// levels) stays one line each.
///
/// `width` is the menu's width, which sets how wide the title and detail
/// column is. `title` is the name and `detail` the word or two beside it.
/// `checked` draws a check before the title and `disabled` makes the item
/// unpickable. Returns the element item. It takes no vertical padding, so
/// the item's own minimum holds it at a row's height.
pub fn brief_choice(
    width: f32,
    title: impl Into<SharedString>,
    detail: impl Into<SharedString>,
    checked: bool,
    disabled: bool,
) -> PopupMenuItem {
    let (title, detail) = (title.into(), detail.into());
    let text = text_width(width);
    PopupMenuItem::element(move |_, cx| {
        let check = if checked {
            Icon::new(IconName::Check)
        } else {
            Icon::empty()
        };
        let name = title.clone();
        h_flex()
            .debug_selector(move || format!("choice-{name}"))
            .gap(px(CHECK_GAP))
            .child(check.xsmall())
            .child(
                h_flex()
                    .w(px(text))
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .text_body()
                            .font_weight(FontWeight::MEDIUM)
                            .child(title.clone()),
                    )
                    .child(
                        div()
                            .text_small()
                            .text_color(cx.theme().muted_foreground)
                            .child(detail.clone()),
                    ),
            )
    })
    .disabled(disabled)
}

/// A [`choice`] whose title follows `icon`, such as a Harness's mark. The
/// detail lines up under the title.
pub fn choice_with_icon(
    width: f32,
    icon: Option<Icon>,
    title: impl Into<SharedString>,
    detail: impl Into<SharedString>,
    checked: bool,
    disabled: bool,
) -> PopupMenuItem {
    let lead = icon.map(|icon| Lead {
        width: ICON_WIDTH,
        draw: Rc::new(move |_, _| icon.clone().small().into_any_element()),
    });
    choice_with_lead(width, lead, title, detail, checked, disabled)
}

/// Draws a [`Lead`].
pub type DrawLead = Rc<dyn Fn(&mut Window, &mut App) -> AnyElement>;

/// What a [`choice_with_lead`] draws before its title, such as a Project's
/// avatar: drawn each time the menu draws, `width` wide.
#[derive(Clone)]
pub struct Lead {
    /// How wide it is.
    pub width: f32,
    /// Draws it.
    pub draw: DrawLead,
}

impl std::fmt::Debug for Lead {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Lead")
            .field("width", &self.width)
            .finish_non_exhaustive()
    }
}

/// A [`choice`] whose title follows `lead`, in a column of its own after
/// the check's. The detail lines up under the title.
///
/// `width` is the menu's width. `lead` is what to draw before the title,
/// if anything. `title` and `detail` are the two lines, `checked` draws the
/// check and `disabled` makes the item unpickable. Returns the element
/// item.
///
/// An item with nothing to add is one line, not a line and a gap, and takes
/// a row's height from the item's own minimum with no padding of its own.
/// Only an item with a `detail` takes `py_1`, which [`choice_extra`] counts.
pub fn choice_with_lead(
    width: f32,
    lead: Option<Lead>,
    title: impl Into<SharedString>,
    detail: impl Into<SharedString>,
    checked: bool,
    disabled: bool,
) -> PopupMenuItem {
    let (title, detail) = (title.into(), detail.into());
    let lead_column = lead.as_ref().map_or(0., |lead| lead.width + CHECK_GAP);
    let indent = CHECK_WIDTH + CHECK_GAP + lead_column;
    let text = text_width(width) - lead_column;
    PopupMenuItem::element(move |window, cx| {
        let check = if checked {
            Icon::new(IconName::Check)
        } else {
            Icon::empty()
        };
        let (name, label) = (title.clone(), title.clone());
        let lead = lead.as_ref().map(|lead| (lead.draw)(window, cx));
        v_flex()
            .debug_selector(move || format!("choice-{name}"))
            .gap_1()
            .child(
                h_flex()
                    .gap(px(CHECK_GAP))
                    .child(check.xsmall())
                    .children(lead)
                    .child(
                        div()
                            .debug_selector(move || format!("choice-title-{label}"))
                            .w(px(text))
                            .text_body()
                            .font_weight(FontWeight::MEDIUM)
                            .child(title.clone()),
                    ),
            )
            .when(!detail.is_empty(), |item| {
                item.py_1().child(
                    div()
                        .ml(px(indent))
                        .w(px(text))
                        .text_small()
                        .text_color(cx.theme().muted_foreground)
                        .child(detail.clone()),
                )
            })
    })
    .disabled(disabled)
}

#[cfg(test)]
mod tests {
    use gpui::{
        AppContext as _, Context, InteractiveElement as _, IntoElement, Keystroke,
        ParentElement as _, Render, Styled as _, TestAppContext, Window, div, px,
    };
    use gpui_component::Root;

    use super::{
        CHECK_GAP, CHECK_WIDTH, Lead, Pick, PickGroup, RadioKey, choice_with_lead,
        grouped_picker, next_choice, picker, radio_key, ring,
    };

    /// Two pickers, one with a short choice and one with a long one, each
    /// in a box the size it takes.
    struct Pickers;

    impl Render for Pickers {
        fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
            gpui_component::v_flex()
                .items_end()
                .child(
                    div()
                        .flex_none()
                        .debug_selector(|| "short".to_owned())
                        .child(picker("short", "On", false, Vec::new(), |_, _, _| {})),
                )
                .child(
                    div()
                        .flex_none()
                        .debug_selector(|| "long".to_owned())
                        .child(picker(
                            "long",
                            "Default (on)",
                            false,
                            Vec::new(),
                            |_, _, _| {},
                        )),
                )
        }
    }

    #[gpui::test]
    fn pickers_take_the_control_width_whatever_their_choice_so_they_start_in_one_column(
        cx: &mut TestAppContext,
    ) {
        cx.update(gpui_component::init);
        let (_, cx) = cx.add_window_view(|window, cx| {
            let view = cx.new(|_| Pickers);
            Root::new(view, window, cx)
        });
        cx.run_until_parked();
        let short = cx.debug_bounds("short").unwrap();
        let long = cx.debug_bounds("long").unwrap();
        assert_eq!(short.size.width, px(super::super::CONTROL_WIDTH));
        assert_eq!(short.origin.x, long.origin.x);
    }

    /// One pick, unchecked, named `label`.
    fn pick(label: &'static str) -> Pick {
        Pick {
            label: label.into(),
            detail: "".into(),
            checked: false,
        }
    }

    /// An empty picker, a one-pick picker, an all-empty grouped picker and a
    /// grouped picker whose only group holds a note, each in a box of its own.
    struct Drops;

    impl Render for Drops {
        fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
            let held = PickGroup {
                held: Some("why".into()),
                ..PickGroup::default()
            };
            let boxed = |name: &'static str, button: gpui::AnyElement| {
                div()
                    .flex_none()
                    .debug_selector(|| name.to_owned())
                    .child(button)
            };
            gpui_component::v_flex()
                .child(boxed(
                    "empty",
                    picker("empty", "None", false, Vec::new(), |_, _, _| {}).into_any_element(),
                ))
                .child(boxed(
                    "one",
                    picker("one", "One", false, vec![pick("a")], |_, _, _| {}).into_any_element(),
                ))
                .child(boxed(
                    "none-grouped",
                    grouped_picker(
                        "none-grouped",
                        "None",
                        false,
                        vec![PickGroup::default()],
                        |_, _, _| {},
                    )
                    .into_any_element(),
                ))
                .child(boxed(
                    "held-grouped",
                    grouped_picker("held-grouped", "Held", false, vec![held], |_, _, _| {})
                        .into_any_element(),
                ))
        }
    }

    /// Clicks the box named `name`, reports whether a popup took the focus,
    /// and closes whatever opened.
    fn opens(cx: &mut gpui::VisualTestContext, name: &'static str) -> bool {
        let focused = |cx: &mut gpui::VisualTestContext| {
            cx.update(|window, cx| window.focused(cx))
        };
        let before = focused(cx);
        let bounds = cx.debug_bounds(name).unwrap();
        cx.simulate_click(bounds.center(), gpui::Modifiers::none());
        cx.run_until_parked();
        let opened = focused(cx) != before;
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        opened
    }

    #[gpui::test]
    fn a_picker_with_nothing_to_pick_does_not_open(cx: &mut TestAppContext) {
        cx.update(gpui_component::init);
        let (_, cx) = cx.add_window_view(|window, cx| {
            let view = cx.new(|_| Drops);
            Root::new(view, window, cx)
        });
        cx.run_until_parked();
        assert!(opens(cx, "one"));
        assert!(!opens(cx, "empty"));
        assert!(!opens(cx, "none-grouped"));
        assert!(opens(cx, "held-grouped"));
    }

    fn key(text: &'static str) -> Option<RadioKey> {
        radio_key(&Keystroke::parse(text).unwrap())
    }

    #[test]
    fn the_arrows_step_through_the_enabled_choices_and_wrap() {
        let all = [true, true, true];

        assert_eq!(next_choice(&all, Some(0), true), Some(1));
        assert_eq!(next_choice(&all, Some(2), true), Some(0));
        assert_eq!(next_choice(&all, Some(0), false), Some(2));
        assert_eq!(next_choice(&all, None, true), Some(0));
        assert_eq!(next_choice(&all, None, false), Some(2));
    }

    #[test]
    fn a_disabled_choice_is_skipped_and_a_lone_one_stays() {
        assert_eq!(
            next_choice(&[true, false, true, true], Some(0), true),
            Some(2)
        );
        assert_eq!(
            next_choice(&[true, false, true, false], Some(2), true),
            Some(0)
        );
        assert_eq!(next_choice(&[false, true, false], Some(1), true), None);
        assert_eq!(next_choice(&[], None, true), None);
    }

    #[test]
    fn the_ring_starts_on_the_choice_and_follows_the_arrows() {
        let all = [true, true, true, true];

        assert_eq!(ring(&all, None, Some(2)), Some(2));
        assert_eq!(ring(&all, Some(3), Some(2)), Some(3));
        assert_eq!(ring(&all, None, None), Some(0));
    }

    #[test]
    fn the_ring_leaves_a_choice_that_became_disabled() {
        let enabled = [false, true, false, true];

        assert_eq!(ring(&enabled, Some(2), Some(3)), Some(3));
        assert_eq!(ring(&enabled, Some(2), Some(0)), Some(1));
        assert_eq!(ring(&[false, false], None, None), None);
    }

    #[test]
    fn arrows_move_the_focus_and_space_or_enter_choose() {
        assert_eq!(key("down"), Some(RadioKey::Move(true)));
        assert_eq!(key("right"), Some(RadioKey::Move(true)));
        assert_eq!(key("up"), Some(RadioKey::Move(false)));
        assert_eq!(key("left"), Some(RadioKey::Move(false)));
        assert_eq!(key("space"), Some(RadioKey::Pick));
        assert_eq!(key("enter"), Some(RadioKey::Pick));
        assert_eq!(key("ctrl-enter"), None);
        assert_eq!(key("a"), None);
    }

    /// A choice with a 16 px lead, checked, drawn alone.
    struct Led;

    impl Render for Led {
        fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
            let lead = Lead {
                width: 16.,
                draw: std::rc::Rc::new(|_, _| {
                    div()
                        .debug_selector(|| "lead".to_owned())
                        .size(px(16.))
                        .into_any_element()
                }),
            };
            let item = choice_with_lead(340., Some(lead), "concierge", "", true, false);
            let gpui_component::menu::PopupMenuItem::ElementItem { render, .. } = item else {
                unreachable!("a choice is an element item")
            };
            div().flex().child(render(window, cx))
        }
    }

    #[gpui::test]
    fn a_choice_with_a_lead_draws_it_after_the_check_and_before_its_name(cx: &mut TestAppContext) {
        cx.update(gpui_component::init);
        let (_, cx) = cx.add_window_view(|window, cx| {
            let view = cx.new(|_| Led);
            Root::new(view, window, cx)
        });
        cx.run_until_parked();
        let row = cx.debug_bounds("choice-concierge").expect("the row draws");
        let lead = cx.debug_bounds("lead").expect("the lead draws");
        let title = cx
            .debug_bounds("choice-title-concierge")
            .expect("the title draws");
        // The check keeps its column: the lead starts after it.
        assert_eq!(lead.left(), row.left() + px(CHECK_WIDTH + CHECK_GAP));
        assert_eq!(title.left(), lead.right() + px(CHECK_GAP));
    }
}
