//! The Outputs panel beside the Task view: every file the Task created or
//! changed, newest last. A click opens one as its menu's Open does, and a
//! right click opens that menu (`ui::file_menu`).

use std::path::PathBuf;

use gpui::{
    App, Entity, InteractiveElement as _, IntoElement, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, div, px,
};
use gpui_component::scroll::ScrollableElement as _;
use gpui_component::tag::Tag;
use gpui_component::tooltip::Tooltip;
use gpui_component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};

use crate::state::app::AppState;
use crate::ui::file_menu::{FileTarget, MenuHost, file_element};
use crate::ui::parts::{file_icon, file_name, heading, no_text_selection};
use crate::ui::task_view::HEADER_HEIGHT;

/// The Outputs panel's width.
const OUTPUTS_WIDTH: f32 = 232.;

/// The panel listing `outputs`. It has no background of its own: it sits on
/// the content panel, whose rounded corners it would cover.
pub(crate) fn outputs_panel(
    outputs: &[PathBuf],
    app: &Entity<AppState>,
    cx: &App,
) -> impl IntoElement {
    no_text_selection(v_flex().id("outputs"))
        .w(px(OUTPUTS_WIDTH))
        .h_full()
        .flex_none()
        .border_l_1()
        .border_color(cx.theme().border)
        .child(
            h_flex()
                .h(px(HEADER_HEIGHT))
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
                .p_1p5()
                .gap_px()
                .overflow_y_scrollbar()
                .children(outputs.iter().enumerate().map(|(index, path)| {
                    let target = FileTarget::of(path);
                    let full_path = SharedString::from(path.display().to_string());
                    let folder = path
                        .parent()
                        .map(|parent| parent.display().to_string())
                        .unwrap_or_default();
                    let row = h_flex()
                        .id(("output", index))
                        .gap_2()
                        .px_2()
                        .py_1()
                        .rounded_md()
                        .cursor_pointer()
                        .hover(|style| style.bg(cx.theme().muted))
                        .tooltip(move |window, cx| {
                            Tooltip::new(full_path.clone()).build(window, cx)
                        })
                        .child(
                            file_icon(path)
                                .small()
                                .text_color(cx.theme().muted_foreground),
                        )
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
                        );
                    file_element(row, target, MenuHost::Own, app)
                })),
        )
}
