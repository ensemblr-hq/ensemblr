//! The two ways a Settings pane offers one of several choices: radios in a
//! group's box, and a picker that drops a menu down from a row.
//!
//! gpui-component's `RadioGroup` makes every radio a Tab stop and has no
//! arrow keys, so the radios here are a list of their own: the list is the
//! one Tab stop, its chosen radio draws the focus ring, and Up, Down, Left
//! and Right move the choice, as in a native radio group.

use std::rc::Rc;

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, ElementId, FocusHandle, InteractiveElement as _, IntoElement, KeyDownEvent,
    Keystroke, ParentElement as _, SharedString, Styled as _, Window, div, px,
};
use gpui_component::button::Button;
use gpui_component::menu::DropdownMenu as _;
use gpui_component::radio::Radio;
use gpui_component::{Disableable as _, Sizable as _, ThemeStyled as _};

use super::parts::{group, note};
use crate::ui::access::{MENU_WIDTH, choice};

/// One choice: its name, the line under it, and whether it can be chosen.
#[derive(Debug, Clone)]
pub(super) struct Choice {
    pub(super) label: SharedString,
    pub(super) detail: SharedString,
    pub(super) enabled: bool,
}

/// What a choice does when picked: it gets the choice's index.
type Choose = Rc<dyn Fn(usize, &mut Window, &mut App)>;

/// A list of radios: its id, its one Tab stop, the choice checked, and
/// whether every choice is disabled.
#[derive(Clone, Copy)]
pub(super) struct Radios<'a> {
    pub(super) id: &'static str,
    pub(super) focus: &'a FocusHandle,
    pub(super) chosen: Option<usize>,
    pub(super) locked: bool,
}

/// `choices` as radios in a group's box, a hairline between each two.
/// `choose` runs with the index the user picks, by pointer or key.
pub(super) fn radios(
    list: Radios<'_>,
    choices: Vec<Choice>,
    choose: impl Fn(usize, &mut Window, &mut App) + 'static,
    window: &Window,
    cx: &App,
) -> AnyElement {
    let Radios {
        id,
        focus,
        chosen,
        locked,
    } = list;
    let choose: Choose = Rc::new(choose);
    let enabled: Vec<bool> = choices
        .iter()
        .map(|choice| choice.enabled && !locked)
        .collect();
    // The ring goes where the arrows start from.
    let ringed = chosen.or_else(|| enabled.iter().position(|enabled| *enabled));
    let focused = focus.is_focused(window);
    let rows = choices
        .into_iter()
        .enumerate()
        .map(|(index, choice)| {
            let choose = choose.clone();
            let radio = Radio::new(ElementId::from((id, index)))
                .label(choice.label)
                .child(note(choice.detail, cx))
                .checked(chosen == Some(index))
                .disabled(!enabled.get(index).copied().unwrap_or(false))
                .tab_stop(false)
                .when(focused && ringed == Some(index), |radio| {
                    radio.focus_ring_style(window, cx)
                })
                .on_click(move |_, window, cx| choose(index, window, cx));
            div().px_3().py_2p5().child(radio).into_any_element()
        })
        .collect();
    let keys = enabled.clone();
    div()
        .id(id)
        .track_focus(&focus.clone().tab_stop(!locked))
        .on_key_down(move |event: &KeyDownEvent, window, cx| {
            let Some(forward) = arrow(&event.keystroke) else {
                return;
            };
            cx.stop_propagation();
            if let Some(next) = next_choice(&keys, chosen, forward) {
                choose(next, window, cx);
            }
        })
        .child(group(rows, cx))
        .into_any_element()
}

/// Whether `keystroke` is an arrow that moves a radio choice forward
/// (Down, Right) or back (Up, Left).
fn arrow(keystroke: &Keystroke) -> Option<bool> {
    if keystroke.modifiers.number_of_modifiers() > 0 {
        return None;
    }
    match keystroke.key.as_str() {
        "down" | "right" => Some(true),
        "up" | "left" => Some(false),
        _ => None,
    }
}

/// The enabled choice after `from`, or before it when not `forward`,
/// wrapping round the ends. From no choice, the first or last enabled one.
/// `None` when no other choice is enabled.
pub(super) fn next_choice(enabled: &[bool], from: Option<usize>, forward: bool) -> Option<usize> {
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
pub(super) struct Pick {
    pub(super) label: SharedString,
    pub(super) detail: SharedString,
    pub(super) checked: bool,
}

/// A button showing `shown` that drops down `picks`, each with its line
/// and the current one checked, as the composer's Model picker does.
/// `choose` runs with the index of the item picked, the checked one too:
/// it may stand in for a saved choice that is gone.
pub(super) fn picker(
    id: &'static str,
    shown: impl Into<SharedString>,
    disabled: bool,
    picks: Vec<Pick>,
    choose: impl Fn(usize, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let choose: Choose = Rc::new(choose);
    Button::new(id)
        .small()
        .outline()
        .label(shown)
        .dropdown_caret(true)
        .disabled(disabled)
        .dropdown_menu(move |menu, _, _| {
            picks.iter().enumerate().fold(
                menu.min_w(px(MENU_WIDTH)).max_w(px(MENU_WIDTH)),
                |menu, (index, pick)| {
                    let choose = choose.clone();
                    menu.item(
                        choice(pick.label.clone(), pick.detail.clone(), pick.checked, false)
                            .on_click(move |_, window, cx| choose(index, window, cx)),
                    )
                },
            )
        })
}

#[cfg(test)]
mod tests {
    use super::next_choice;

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
}
