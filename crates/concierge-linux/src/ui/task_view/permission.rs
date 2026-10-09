//! A permission request Claude is waiting on, as a card above the composer
//! with Allow and Deny.

use concierge_client::PermissionPrompt;
use gpui::{
    App, Entity, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    SharedString, Styled as _, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::scroll::ScrollableElement as _;
use gpui_component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, h_flex, v_flex,
};

use super::shortened;
use crate::model::grants::HELD_BACK;
use crate::state::task::TaskModel;
use crate::ui::parts::{brand, tool_icon};

pub(super) fn permission_card(
    model: &Entity<TaskModel>,
    prompt: &PermissionPrompt,
    answering: bool,
    held_back: bool,
    cx: &App,
) -> impl IntoElement {
    let tool = prompt
        .display_name
        .clone()
        .unwrap_or_else(|| prompt.tool.clone());
    let allow = (model.clone(), prompt.request.clone());
    let deny = allow.clone();
    v_flex()
        .gap_2p5()
        .p_3()
        .rounded_xl()
        .border_1()
        .border_color(brand().opacity(0.3))
        .bg(brand().opacity(0.07))
        .child(
            h_flex()
                .gap_2()
                .child(Icon::new(tool_icon(&prompt.tool)).text_color(brand()))
                .child(
                    div()
                        .flex_1()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(format!("Claude wants to use {tool}")),
                )
                .child(
                    Button::new(SharedString::from(format!("deny-{}", prompt.request)))
                        .small()
                        .outline()
                        .label("Deny")
                        .disabled(answering || held_back)
                        .on_click(move |_, _, cx| {
                            let (model, request) = deny.clone();
                            model.update(cx, |model, cx| model.answer(request, false, cx));
                        }),
                )
                .child(
                    Button::new(SharedString::from(format!("allow-{}", prompt.request)))
                        .small()
                        .primary()
                        .label("Allow")
                        .loading(answering)
                        .disabled(held_back)
                        .on_click(move |_, _, cx| {
                            let (model, request) = allow.clone();
                            model.update(cx, |model, cx| model.answer(request, true, cx));
                        }),
                ),
        )
        .children(
            prompt
                .description
                .clone()
                .map(|text| div().text_sm().child(text)),
        )
        .children(prompt.reason.clone().map(|reason| {
            div()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child(reason)
        }))
        .children(held_back.then(|| {
            h_flex()
                .gap_2()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child(Icon::new(IconName::Eye).small())
                .child(format!(
                    "{} Answer it once the session ends.",
                    HELD_BACK.trim_end_matches('.')
                ))
        }))
        .child(
            div()
                .id("permission-input")
                .max_h(px(120.))
                .px_2p5()
                .py_2()
                .rounded_md()
                .bg(cx.theme().background)
                .border_1()
                .border_color(cx.theme().border)
                .font_family(cx.theme().mono_font_family.clone())
                .text_xs()
                .overflow_y_scrollbar()
                .child(shortened(&prompt.input)),
        )
}
