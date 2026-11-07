//! The split button both apps draw: an action, and beside it the chevron
//! that opens its menu, joined as one control. Run a script, Open in.
//!
//! Both halves take the dense size here, whatever size the caller gave
//! either, so they share one height and one baseline: a label with a key
//! chord beside an icon-only chevron would otherwise come out at 24 px
//! beside 28 px, since gpui-component sizes a labelled small button and an
//! icon-only dense one differently.

use gpui::{Div, ParentElement as _, Styled as _};
use gpui_component::button::Button;
use gpui_component::h_flex;

use crate::parts::Dense as _;

/// `main` and `more` as one split button: `main` loses its right corners,
/// `more` its left ones and its left edge, so the seam is one line. Put a
/// half's own handlers, probes and tooltips on its button before passing
/// it; nothing here wraps either.
#[must_use]
pub fn split_button(main: Button, more: Button) -> Div {
    h_flex()
        .flex_none()
        .child(main.dense().rounded_r_none())
        .child(more.dense().rounded_l_none().border_l_0())
}

#[cfg(test)]
mod tests {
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
}
