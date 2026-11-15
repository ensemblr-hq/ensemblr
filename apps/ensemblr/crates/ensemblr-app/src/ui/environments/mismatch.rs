//! The message for an Environment whose version doesn't match (phase 19
//! §3.5): which side is older, and what to update. One sentence and the one
//! thing to do, as the other no-daemon screens say it.

use ensemblr_client::Older;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::{
    AnyElement, App, InteractiveElement as _, IntoElement as _, ParentElement as _, Styled as _,
    Window, div, px,
};
use gpui_component::button::Button;
use gpui_component::{ActiveTheme as _, Icon, IconName, v_flex};

use crate::strings::environments as words;

/// The widest the message runs.
const WIDTH: f32 = 440.;

/// The message for `machine`, filling its space: a mark, the title, what to
/// update, and `Check again`, which `retry` handles.
pub(crate) fn panel(
    machine: &str,
    older: Option<Older>,
    retry: impl Fn(&mut Window, &mut App) + 'static,
    cx: &App,
) -> AnyElement {
    let attention = ensemblr_ui::theme::hues(cx).attention;
    v_flex()
        .debug_selector(|| "environment-mismatch".to_owned())
        .size_full()
        .items_center()
        .justify_center()
        .gap_3()
        .p_6()
        .child(Icon::new(IconName::TriangleAlert).text_color(attention))
        .child(div().text_title().child(words::MISMATCH_TITLE))
        .child(
            div()
                .max_w(px(WIDTH))
                .text_reading()
                .text_center()
                .text_color(cx.theme().muted_foreground)
                .child(words::mismatch(machine, older)),
        )
        .child(
            Button::new("environment-mismatch-retry")
                .dense()
                .outline()
                .label(words::MISMATCH_RETRY)
                .on_click(move |_, window, cx| retry(window, cx)),
        )
        .into_any_element()
}
