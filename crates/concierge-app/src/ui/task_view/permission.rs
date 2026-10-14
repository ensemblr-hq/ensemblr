//! A permission request Claude is waiting on, as a card above the composer
//! with Allow and Deny.

use concierge_client::PermissionPrompt;
use gpui::{
    App, Entity, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    SharedString, Styled as _, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::scroll::ScrollableElement as _;
use gpui_component::{ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, h_flex};

use super::shortened;
use crate::model::grants::HELD_BACK;
use crate::state::task::TaskModel;
use crate::ui::parts::{attention_card, tool_icon};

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
    let request = prompt.request.clone();
    attention_card(cx)
        .debug_selector(move || format!("permission-{request}"))
        // Deny and Allow wrap under the heading, together and still on the
        // right, when the card is too narrow for both on one line.
        .child(
            h_flex()
                .flex_wrap()
                .justify_end()
                .gap_2()
                .child(
                    h_flex()
                        .debug_selector(|| "permission-heading".to_owned())
                        .flex_grow_1()
                        .min_w_0()
                        .gap_2()
                        .child(
                            Icon::new(tool_icon(&prompt.tool))
                                .text_color(cx.theme().muted_foreground),
                        )
                        .child(
                            div()
                                .min_w_0()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(format!("Claude wants to use {tool}")),
                        ),
                )
                .child(
                    h_flex()
                        .debug_selector(|| "permission-answers".to_owned())
                        .flex_none()
                        .gap_2()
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
                .items_start()
                .gap_2()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child(Icon::new(IconName::Eye).small().flex_none())
                .child(div().flex_1().min_w_0().child(format!(
                    "{} Answer it once the session ends.",
                    HELD_BACK.trim_end_matches('.')
                )))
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
