//! The choices' tests.

use gpui::{
    AppContext as _, Context, InteractiveElement as _, IntoElement, Keystroke, ParentElement as _,
    Render, Styled as _, TestAppContext, Window, div, px,
};
use gpui_component::button::Button;
use gpui_component::{Disableable as _, Root};

use super::{
    CHECK_GAP, CHECK_WIDTH, Lead, Pick, PickGroup, RadioKey, choice_with_lead, grouped_picker,
    next_choice, picker, radio_key, ring,
};
use crate::parts::{Dense as _, MenuCaret as _};

/// Two pickers, one with a short choice and one with a long one, each
/// in a box the size it takes.
struct Pickers;

impl Render for Pickers {
    /// Draws the boxes of pickers the test measures or clicks.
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

/// A wide menu trigger that is on over one that is off, each with its label
/// as a child of its own to measure.
struct Triggers;

impl Render for Triggers {
    /// Draws the two triggers.
    fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
        let trigger = |name: &'static str, label: &'static str, off: bool| {
            Button::new(name)
                .dense()
                .outline()
                .min_w(px(super::super::CONTROL_WIDTH))
                .child(div().debug_selector(move || label.to_owned()).child("On"))
                .disabled(off)
                .menu_caret(off)
        };
        gpui_component::v_flex()
            .items_start()
            .child(trigger("on", "on-label", false))
            .child(trigger("off", "off-label", true))
    }
}

#[gpui::test]
fn a_trigger_keeps_its_label_and_caret_where_they_were_when_it_goes_off(cx: &mut TestAppContext) {
    cx.update(gpui_component::init);
    let (_, cx) = cx.add_window_view(|window, cx| {
        let view = cx.new(|_| Triggers);
        Root::new(view, window, cx)
    });
    cx.run_until_parked();
    let on = cx.debug_bounds("on-label").unwrap();
    let off = cx.debug_bounds("off-label").unwrap();
    let caret = cx.debug_bounds("menu-caret-off").unwrap();
    assert_eq!(off.origin.x, on.origin.x, "the label holds still");
    assert!(
        caret.right() > px(super::super::CONTROL_WIDTH - 20.),
        "the caret stays at the right edge, not at {:?}",
        caret.right()
    );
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
    /// Draws the boxes of pickers the test measures or clicks.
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
    let focused = |cx: &mut gpui::VisualTestContext| cx.update(|window, cx| window.focused(cx));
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

/// The radio key the keystroke `text` names, `None` for any other.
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
    /// Draws the boxes of pickers the test measures or clicks.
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
