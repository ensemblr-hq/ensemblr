//! The inner control's geometry: its box inside its parent, evenly, and
//! its hit target at the floor round it.

use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    Context, InteractiveElement as _, IntoElement, Modifiers, ParentElement as _, Render,
    Styled as _, TestAppContext, Window, div, point, px,
};
use gpui_component::{IconName, h_flex};

use super::{BAR_CONTROL, HIT, Inner, PILL_PAD, bar_height, inset, lead, size};
use crate::tab_strip::{TAB_CONTENT, TAB_PAD};

/// Every parent an inner control sits in across both apps: a chip, the
/// dock's pill, a dense field or row, a regular one, a strip tab.
const PARENTS: [f32; 5] = [20., BAR_CONTROL, 28., 32., TAB_CONTENT];

/// A parent of each height, its inner control at its trailing end with the
/// inset its height takes.
struct Parents;

impl Render for Parents {
    fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
        gpui_component::v_flex()
            .p(px(40.))
            .gap(px(40.))
            .children(PARENTS.iter().enumerate().map(|(at, &parent)| {
                h_flex()
                    .debug_selector(move || format!("parent-{at}"))
                    .w(px(200.))
                    .h(px(parent))
                    .justify_end()
                    .pr(px(inset(parent)))
                    .child(
                        Inner::icon(("inner", at), IconName::Close, size(parent))
                            .tip("Close")
                            .selector(format!("box-{at}")),
                    )
            }))
    }
}

#[gpui::test]
fn an_inner_controls_box_sits_inside_its_parent_with_one_inset_on_every_side(
    cx: &mut TestAppContext,
) {
    cx.update(crate::theme::init);
    let (_, cx) = cx.add_window_view(|_, _| Parents);
    cx.run_until_parked();
    for (at, parent_height) in PARENTS.iter().enumerate() {
        let name = |kind: &str| -> &'static str { format!("{kind}-{at}").leak() };
        let parent = cx.debug_bounds(name("parent")).unwrap();
        let inner = cx.debug_bounds(name("box")).unwrap();
        let top = inner.top() - parent.top();
        let bottom = parent.bottom() - inner.bottom();
        let right = parent.right() - inner.right();
        let want = px(inset(*parent_height));
        assert_eq!(top, want, "{parent_height}: top {top:?}");
        assert_eq!(bottom, want, "{parent_height}: bottom {bottom:?}");
        assert_eq!(right, want, "{parent_height}: trailing {right:?}");
        assert!(inner.size.height < parent.size.height);
    }
}

/// An inner control between two markers, to see what room it takes.
struct Footprint;

impl Render for Footprint {
    fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
        h_flex()
            .p(px(40.))
            .child(div().size(px(10.)).debug_selector(|| "before".to_owned()))
            .child(
                Inner::icon("x", IconName::Close, size(BAR_CONTROL))
                    .tip("Close")
                    .selector("box"),
            )
            .child(div().size(px(10.)).debug_selector(|| "after".to_owned()))
    }
}

#[gpui::test]
fn an_inner_control_takes_only_its_box_in_the_layout(cx: &mut TestAppContext) {
    cx.update(crate::theme::init);
    let (_, cx) = cx.add_window_view(|_, _| Footprint);
    cx.run_until_parked();
    let before = cx.debug_bounds("before").unwrap();
    let inner = cx.debug_bounds("box").unwrap();
    let after = cx.debug_bounds("after").unwrap();
    assert_eq!(inner.left(), before.right());
    assert_eq!(after.left(), inner.right());
    assert_eq!(inner.size.height, px(size(BAR_CONTROL)));
}

/// An inner control that counts its clicks.
struct Clicked(Rc<Cell<u32>>);

impl Render for Clicked {
    fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
        let clicks = self.0.clone();
        div().p(px(40.)).child(
            Inner::icon("x", IconName::Close, size(BAR_CONTROL))
                .tip("Close")
                .selector("box")
                .on_click(move |_, _, _| clicks.set(clicks.get() + 1)),
        )
    }
}

#[gpui::test]
fn a_click_beside_an_inner_controls_box_still_reaches_it(cx: &mut TestAppContext) {
    cx.update(crate::theme::init);
    let clicks = Rc::new(Cell::new(0));
    let (_, cx) = cx.add_window_view({
        let clicks = clicks.clone();
        move |_, _| Clicked(clicks)
    });
    cx.run_until_parked();
    let inner = cx.debug_bounds("box").unwrap();
    let hit = cx.debug_bounds("box-hit").unwrap();
    assert_eq!(hit.size.height, px(HIT), "{hit:?} round {inner:?}");
    assert_eq!(hit.size.width, px(HIT), "{hit:?} round {inner:?}");
    // Just outside the box, inside the hit target's floor.
    let room = (HIT - size(BAR_CONTROL)) / 2.;
    let beside = point(inner.right() + px(room - 1.), inner.center().y);
    cx.simulate_click(beside, Modifiers::none());
    assert_eq!(clicks.get(), 1);
    let outside = point(inner.right() + px(room + 2.), inner.center().y);
    cx.simulate_mouse_move(outside, None, Modifiers::none());
    cx.run_until_parked();
    cx.simulate_click(outside, Modifiers::none());
    assert_eq!(clicks.get(), 1);
}

#[test]
fn a_tab_like_controls_ink_reads_the_same_from_both_ends() {
    // A strip tab's icon and its ×, and the dock's pill's: 14 px icons.
    let icon = crate::icon_size::INLINE;
    assert!((lead(TAB_CONTENT, icon) - TAB_PAD).abs() <= 0.5);
    assert!((lead(BAR_CONTROL, icon) - PILL_PAD).abs() <= 0.5);
    assert!(crate::space::SCALE.contains(&PILL_PAD));
}

#[test]
fn a_bar_of_tabs_keeps_even_room_round_its_controls() {
    let room = (bar_height(BAR_CONTROL) - BAR_CONTROL) / 2.;
    assert!(crate::space::SCALE.contains(&room));
    assert!(bar_height(BAR_CONTROL) >= HIT);
}

/// A chip with an inner control in a container that shrink-wraps it, laid
/// out at its content's width as a text field lays out its inline chips.
struct ShrinkWrapped;

impl Render for ShrinkWrapped {
    fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
        div().relative().size_full().child(
            div().absolute().top(px(40.)).left(px(40.)).child(
                h_flex()
                    .debug_selector(|| "chip".to_owned())
                    .h(px(22.))
                    .pl(px(8.))
                    .pr(px(inset(22.)))
                    .child("notes.md")
                    .child(Inner::icon("x", IconName::Close, size(22.)).tip("Remove")),
            ),
        )
    }
}

#[gpui::test]
fn a_chip_measured_at_its_content_width_keeps_its_width(cx: &mut TestAppContext) {
    cx.update(crate::theme::init);
    let (_, cx) = cx.add_window_view(|_, _| ShrinkWrapped);
    cx.run_until_parked();
    let chip = cx.debug_bounds("chip").unwrap();
    // Its label, its padding and the ×'s box: well past a few pixels.
    assert!(chip.size.width > px(40.), "{chip:?}");
}
