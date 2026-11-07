//! The split button's layout: both halves share one height and top.

use gpui::{
    AppContext as _, Context, InteractiveElement as _, IntoElement, ParentElement as _, Render,
    Styled as _, TestAppContext, Window, div, px,
};
use gpui_component::button::Button;
use gpui_component::{IconName, Root, Sizable as _};

use super::split_button;
use crate::parts::DENSE_CONTROL;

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
        div().p(px(10.)).child(split_button(main, more))
    }
}

#[gpui::test]
fn both_halves_share_one_height_and_top(cx: &mut TestAppContext) {
    cx.update(gpui_component::init);
    let (_, cx) = cx.add_window_view(|window, cx| {
        let view = cx.new(|_| Run);
        Root::new(view, window, cx)
    });
    cx.run_until_parked();

    let main = cx.debug_bounds("main").unwrap();
    let more = cx.debug_bounds("more").unwrap();
    assert_eq!(main.size.height, px(DENSE_CONTROL));
    assert_eq!(more.size.height, main.size.height);
    assert_eq!(more.origin.y, main.origin.y);
    assert_eq!(more.origin.x, main.origin.x + main.size.width);
}
