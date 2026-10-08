//! The Outputs panel beside the Task view: every file the Task created or
//! changed, newest last, each opening in the app the desktop picks.

use std::path::PathBuf;

use gpui::{
    App, InteractiveElement as _, IntoElement, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, div, px,
};
use gpui_component::scroll::ScrollableElement as _;
use gpui_component::tag::Tag;
use gpui_component::tooltip::Tooltip;
use gpui_component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex, v_flex};

use crate::ui::parts::{brand, file_name, heading};

/// The Outputs panel's width.
const OUTPUTS_WIDTH: f32 = 248.;

/// The panel listing `outputs`.
pub(crate) fn outputs_panel(outputs: &[PathBuf], cx: &App) -> impl IntoElement {
    v_flex()
        .id("outputs")
        .w(px(OUTPUTS_WIDTH))
        .h_full()
        .flex_none()
        .border_l_1()
        .border_color(cx.theme().border)
        .bg(cx.theme().sidebar)
        .child(
            h_flex()
                .h(px(52.))
                .flex_none()
                .px_4()
                .gap_2()
                .border_b_1()
                .border_color(cx.theme().border)
                .child(heading("Outputs", cx))
                .child(
                    Tag::secondary()
                        .xsmall()
                        .rounded_full()
                        .child(outputs.len().to_string()),
                ),
        )
        .child(
            v_flex()
                .id("output-list")
                .flex_1()
                .min_h_0()
                .p_2()
                .gap_0p5()
                .overflow_y_scrollbar()
                .children(outputs.iter().enumerate().map(|(index, path)| {
                    let opened = path.clone();
                    let full_path = SharedString::from(path.display().to_string());
                    let folder = path
                        .parent()
                        .map(|parent| parent.display().to_string())
                        .unwrap_or_default();
                    h_flex()
                        .id(("output", index))
                        .gap_2()
                        .px_2()
                        .py_1p5()
                        .rounded_md()
                        .cursor_pointer()
                        .hover(|style| style.bg(cx.theme().sidebar_accent))
                        .tooltip(move |window, cx| {
                            Tooltip::new(full_path.clone()).build(window, cx)
                        })
                        .on_click(move |_, _, cx| cx.open_with_system(&opened))
                        .child(Icon::new(IconName::FileText).small().text_color(brand()))
                        .child(
                            v_flex()
                                .min_w_0()
                                .child(div().text_sm().truncate().child(file_name(path)))
                                .child(
                                    div()
                                        .text_xs()
                                        .truncate()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(folder),
                                ),
                        )
                })),
        )
}
