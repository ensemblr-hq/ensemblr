//! The box a warning above the Composer sits in: an icon and a line in the
//! theme's warning colour, and, when the warning offers any, its buttons
//! under the line. The unmapped Folders and the files from another Account
//! both use it.

use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::{
    AnyElement, App, ElementId, InteractiveElement as _, IntoElement, ParentElement as _,
    SharedString, Styled as _, div, px,
};
use gpui_component::{ActiveTheme as _, Icon, Sizable as _, h_flex, v_flex};

/// A warning strip called `id`, saying `said` after `icon`, with `actions`
/// under it.
pub(super) fn warning_strip(
    id: &'static str,
    icon: impl Into<Icon>,
    said: impl Into<SharedString>,
    actions: Option<AnyElement>,
    cx: &App,
) -> AnyElement {
    v_flex()
        .id(ElementId::from(id))
        .debug_selector(move || id.to_owned())
        .w_full()
        .mb_1p5()
        .px_2p5()
        .py_2()
        .gap_1p5()
        .rounded_lg()
        .border_1()
        .border_color(cx.theme().warning.opacity(0.4))
        .bg(cx.theme().warning.opacity(0.1))
        .text_body()
        .child(
            h_flex()
                .items_start()
                .gap_2()
                .child(
                    div()
                        .flex_none()
                        .pt(px(2.))
                        .child(icon.into().small().text_color(cx.theme().warning)),
                )
                .child(div().min_w_0().flex_1().child(said.into())),
        )
        .children(actions.map(|actions| div().pl(px(24.)).child(actions)))
        .into_any_element()
}
