//! The split button's layout: both halves share one height and top.

use gpui::{
    AppContext as _, Context, InteractiveElement as _, IntoElement, ParentElement as _, Render,
    Styled as _, TestAppContext, Window, div, px,
};
use gpui_component::button::Button;
use gpui_component::{IconName, Root, Sizable as _};

use super::split_button;

/// A height past the dense one, as the title band's Open in asks.
const TALL: f32 = 30.;

/// The run button's shape: a small, labelled main half with its chord,
/// beside an icon-only chevron.
struct Run;

impl Render for Run {
    fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
        let main = Button::new("main")
            .outline()
            .small()
            .label("Check")
            .child(div().child("Ctrl+Shift+R"))
            .debug_selector(|| "main".to_owned());
        let more = Button::new("more")
            .outline()
            .icon(IconName::ChevronDown)
            .debug_selector(|| "more".to_owned());
        div().p(px(10.)).child(split_button(main, more, TALL))
    }
}

#[gpui::test]
fn both_halves_share_the_asked_height_and_top(cx: &mut TestAppContext) {
    cx.update(gpui_component::init);
    let (_, cx) = cx.add_window_view(|window, cx| {
        let view = cx.new(|_| Run);
        Root::new(view, window, cx)
    });
    cx.run_until_parked();

    let main = cx.debug_bounds("main").unwrap();
    let more = cx.debug_bounds("more").unwrap();
    assert_eq!(main.size.height, px(TALL));
    assert_eq!(more.size.height, main.size.height);
    assert_eq!(more.origin.y, main.origin.y);
    assert_eq!(more.origin.x, main.origin.x + main.size.width);
}

/// The dock's run button: compact, its chord in the tooltip, each half's
/// click on its zone.
struct Compact(std::rc::Rc<std::cell::Cell<u32>>);

impl Render for Compact {
    fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
        use gpui::StatefulInteractiveElement as _;
        let main = Button::new("main")
            .outline()
            .label("Check")
            .debug_selector(|| "main".to_owned());
        let more = Button::new("more")
            .outline()
            .icon(IconName::ChevronDown)
            .debug_selector(|| "more".to_owned());
        let clicks = self.0.clone();
        div().p(px(10.)).child(super::compact(
            super::compact_half("main-zone", main, super::Half::Main),
            super::compact_half("more-zone", more, super::Half::More)
                .on_click(move |_, _, _| clicks.set(clicks.get() + 1)),
        ))
    }
}

#[gpui::test]
fn a_compact_split_buttons_halves_are_the_bars_control_height(cx: &mut TestAppContext) {
    cx.update(gpui_component::init);
    let (_, cx) = cx.add_window_view(|window, cx| {
        let view = cx.new(|_| Compact(std::rc::Rc::default()));
        Root::new(view, window, cx)
    });
    cx.run_until_parked();
    let main = cx.debug_bounds("main").unwrap();
    let more = cx.debug_bounds("more").unwrap();
    assert_eq!(main.size.height, px(crate::nested::BAR_CONTROL));
    assert_eq!(more.size.height, main.size.height);
    assert_eq!(more.origin.y, main.origin.y);
    assert_eq!(more.origin.x, main.origin.x + main.size.width);
}

/// A press just above or below a compact half's visible box, inside the
/// 28 px floor, still clicks it.
#[gpui::test]
fn a_compact_halfs_hit_target_reaches_the_floor(cx: &mut TestAppContext) {
    cx.update(gpui_component::init);
    let clicks = std::rc::Rc::new(std::cell::Cell::new(0));
    let (_, cx) = cx.add_window_view({
        let clicks = clicks.clone();
        move |window, cx| {
            let view = cx.new(|_| Compact(clicks));
            Root::new(view, window, cx)
        }
    });
    cx.run_until_parked();
    let more = cx.debug_bounds("more").unwrap();
    let room = (crate::nested::HIT - crate::nested::BAR_CONTROL) / 2.;
    for y in [more.top() - px(room - 0.5), more.bottom() + px(room - 0.5)] {
        let at = gpui::point(more.center().x, y);
        cx.simulate_mouse_move(at, None, gpui::Modifiers::none());
        cx.run_until_parked();
        cx.simulate_click(at, gpui::Modifiers::none());
    }
    assert_eq!(clicks.get(), 2);
}
