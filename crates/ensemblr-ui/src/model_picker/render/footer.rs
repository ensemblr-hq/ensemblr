//! The footer: Fast and the app's controls, and a control's list over the picker.

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, div, px,
};
use gpui_component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex, v_flex};

use super::{FOOTER, FOOTER_LIST};
use ensemblr_lang::Msg;

use crate::model_picker::{FAST, ModelPicker, STANDARD};
use crate::parts::picked_segment;
use crate::space::{self, rows};
use crate::state::Fill;
use crate::tooltip::Tipped;
use crate::type_ramp::TypeRamp as _;

impl ModelPicker {
    /// Fast on the left where the Harness has it; the app's controls on
    /// the right.
    pub(super) fn footer(&self, cx: &mut Context<'_, Self>) -> impl IntoElement {
        h_flex()
            .h(px(FOOTER))
            .px_2()
            .gap_2()
            .justify_between()
            .child(h_flex().children(self.data.fast.map(|fast| Self::speed(fast, cx))))
            .child(
                h_flex()
                    .gap_1()
                    .children((0..self.data.footer.len()).map(|menu| self.footer_button(menu, cx))),
            )
    }

    /// Standard and Fast as two segments.
    pub(super) fn speed(fast: bool, cx: &mut Context<'_, Self>) -> AnyElement {
        let theme = cx.theme();
        let (picked_fill, picked_ink) = picked_segment(cx);
        let segment = |id: &'static str, on: bool, icon: Option<&'static str>, label: Msg| {
            h_flex()
                .id(id)
                .h(px(rows::DENSE))
                .px_2()
                .gap_1()
                .rounded(theme.radius)
                .text_body()
                .when(on, |segment| segment.bg(picked_fill).text_color(picked_ink))
                .when(!on, |segment| {
                    segment
                        .text_color(theme.muted_foreground)
                        .hover(|style| style.text_color(theme.foreground))
                })
                .children(icon.map(|path| Icon::default().path(path).xsmall()))
                .child(label)
        };
        h_flex()
            .p_1()
            .gap_1()
            .rounded_lg()
            .bg(theme.muted)
            .child(
                segment("model-picker-standard", !fast, None, STANDARD)
                    .on_click(cx.listener(|this, _, window, cx| this.set_fast(false, window, cx))),
            )
            .child(
                segment("model-picker-fast", fast, Some("icons/zap.svg"), FAST)
                    .on_click(cx.listener(|this, _, window, cx| this.set_fast(true, window, cx))),
            )
            .into_any_element()
    }

    /// A footer control: its icon, the choice in effect and a caret up.
    /// `menu` picks the control; `cx` supplies the theme and the listeners.
    pub(super) fn footer_button(&self, menu: usize, cx: &mut Context<'_, Self>) -> AnyElement {
        let theme = cx.theme();
        let Some(control) = self.data.footer.get(menu) else {
            return div().into_any_element();
        };
        let open = self.footer_open == Some(menu);
        h_flex()
            .id(("model-picker-footer", menu))
            .h(px(rows::DENSE))
            .px_2()
            .gap_1()
            .rounded(theme.radius)
            .text_body()
            .text_color(if open {
                theme.foreground
            } else {
                theme.muted_foreground
            })
            .when(open, |button| button.bg(Fill::Selected.color(cx)))
            .hover(|style| style.text_color(theme.foreground).bg(Fill::Hover.color(cx)))
            .child(Icon::default().path(control.icon.clone()).small())
            .child(control.label.clone())
            .child(Icon::new(IconName::ChevronUp).xsmall())
            .tip(control.heading.clone())
            .on_click(cx.listener(move |this, _, window, cx| {
                this.keep_keys(window, cx);
                this.toggle_footer(menu, cx);
            }))
            .into_any_element()
    }

    /// The open footer control's list, over the picker's bottom right, as
    /// tall as the picker above the footer, so every option stays inside the
    /// popover a click must land in. Longer text scrolls; the padding sits on
    /// the scrolled content, so the last option ends clear of the edge. `cx`
    /// supplies the theme and the listeners; `None` while no control's list is
    /// open.
    pub(super) fn footer_list(&self, cx: &mut Context<'_, Self>) -> Option<AnyElement> {
        let menu = self.footer_open?;
        let control = self.data.footer.get(menu)?;
        let theme = cx.theme();
        let (muted, foreground) = (theme.muted_foreground, theme.foreground);
        let options = control.options.iter().enumerate().map(|(at, option)| {
            let disabled = option.disabled.clone();
            let note = disabled.clone().or_else(|| option.detail.clone());
            h_flex()
                .id(("model-picker-footer-option", at))
                .items_start()
                .gap_2()
                .px_2()
                .py_1()
                .rounded(theme.radius)
                .when(disabled.is_none(), |row| {
                    row.hover(|style| style.bg(Fill::Hover.color(cx)))
                })
                .child(
                    div()
                        .flex_none()
                        .pt(px(
                            (crate::type_ramp::BODY.line - crate::icon_size::INLINE) / 2.
                        ))
                        .w(px(crate::icon_size::INLINE))
                        .when(option.checked, |check| {
                            check.child(Icon::new(IconName::Check).small().text_color(foreground))
                        }),
                )
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .child(
                            div()
                                .text_body()
                                .text_color(if disabled.is_some() {
                                    muted
                                } else {
                                    foreground
                                })
                                .child(option.label.clone()),
                        )
                        .children(
                            note.map(|note| div().text_small().text_color(muted).child(note)),
                        ),
                )
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.choose_footer(menu, at, window, cx);
                }))
        });
        Some(
            v_flex()
                .id(("model-picker-footer-list", menu))
                .absolute()
                .right(px(space::INLINE))
                .top(px(space::TIGHT))
                .bottom(px(FOOTER + space::TIGHT))
                .w(px(FOOTER_LIST))
                .overflow_y_scroll()
                .rounded(theme.radius_lg)
                .border_1()
                .border_color(theme.border)
                .bg(theme.popover)
                .shadow_md()
                .occlude()
                .child(
                    v_flex()
                        .flex_none()
                        .p_1()
                        .gap_1()
                        .child(
                            div()
                                .px_2()
                                .pt_1()
                                .pb_1()
                                .text_small()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(muted)
                                .child(control.heading.clone()),
                        )
                        .children(options),
                )
                .into_any_element(),
        )
    }
}
