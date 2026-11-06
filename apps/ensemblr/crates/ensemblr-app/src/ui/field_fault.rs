//! The one look of a field at fault in a form: the field outlined in the
//! danger ink with an alert icon at its end, and why right under it. A
//! message under the whole form leaves the reader to guess which field it
//! means.

use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::{AnyElement, App, IntoElement, ParentElement as _, SharedString, Styled as _, div, px};
use gpui_component::input::Input;
use gpui_component::{ActiveTheme as _, Icon, IconName};

/// `input`, outlined in the danger ink with the alert icon at its end
/// when it is at `fault`; its [`message`] goes right under it.
pub(crate) fn field(input: Input, fault: bool, cx: &App) -> AnyElement {
    if !fault {
        return input.into_any_element();
    }
    let danger = cx.theme().danger;
    input
        .border_color(danger)
        .suffix(
            Icon::new(IconName::CircleAlert)
                .size(px(14.))
                .text_color(danger),
        )
        .into_any_element()
}

/// Why a field was refused, in the danger ink, to sit right under it.
pub(crate) fn message(why: impl Into<SharedString>, cx: &App) -> AnyElement {
    div()
        .text_small()
        .text_color(cx.theme().danger)
        .child(why.into())
        .into_any_element()
}
