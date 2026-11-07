//! The row under the field: attach, the model and thinking picker (ghost
//! buttons with a chevron, DL §4.1), the send key's hint, the context
//! gauge and its popover, Stop while a turn runs, and
//! Send, whose tooltip says what a plain click does now.

use ensemblr_core::followup::SendHow;
use ensemblr_ui::composer_frame::{CONTROL_GAP, GROUP_GAP};
use ensemblr_ui::parts::{Dense as _, PrimaryAction as _};
use ensemblr_ui::tooltip::{Tip, Tipped as _};
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    Anchor, App, Context, Div, FontFeatures, FontWeight, IntoElement, ParentElement as _,
    Styled as _, Window, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::popover::Popover;
use gpui_component::{ActiveTheme as _, Icon, IconName, h_flex, v_flex};

use super::{ComposerView, Gauge};
use crate::command::chat::AttachFile;
use crate::model::chat::composer::fullness;
use crate::state::chat::composer::ComposerState;
use crate::strings::chat::composer as words;

/// The gauge's bar: short and flat, so it reads as a level and never as
/// the working spinner a ring with an arc looks like beside Send. Its
/// percentage beside it says what it measures.
const BAR_WIDTH: f32 = 16.;

/// The gauge's bar's height.
const BAR_HEIGHT: f32 = 4.;

/// The gauge's popover's width.
const GAUGE_WIDTH: f32 = 260.;

impl ComposerView {
    /// The row of buttons, Concierge's sizes and spacing: what goes in
    /// (attachments, linked folders, Connectors), how it runs (Plan and
    /// AFK, then the model), and, at the right, the gauge, Stop and Send.
    pub(super) fn toolbar(&self, window: &Window, cx: &Context<'_, Self>) -> impl IntoElement {
        let _ = window;
        h_flex()
            .w_full()
            .flex_wrap()
            .gap_x(px(CONTROL_GAP))
            .gap_y(px(CONTROL_GAP))
            .child(
                h_flex()
                    .min_w_0()
                    .flex_wrap()
                    .gap_x(px(GROUP_GAP))
                    .gap_y(px(CONTROL_GAP))
                    .child(
                        h_flex()
                            .flex_none()
                            .gap(px(CONTROL_GAP))
                            .child(
                                Button::new("composer-attach")
                                    .ghost()
                                    .icon(Icon::new(gpui::assets::IconName::Paperclip))
                                    .tip(Tip::new(words::ATTACH).rising())
                                    .on_click(|_, window, cx| {
                                        window.dispatch_action(Box::new(AttachFile), cx);
                                    }),
                            )
                            .children(crate::ui::agent::files::attach_button(
                                &self.state,
                                &self.attach_lift,
                                Self::overlay_probe(true, cx).into_any_element(),
                                cx,
                            ))
                            .children(self.microphone(cx))
                            .children(crate::ui::agent::connectors::trigger(
                                &self.state,
                                &self.connectors_lift,
                                Self::overlay_probe(true, cx).into_any_element(),
                                self.connectors_open,
                                cx.listener(|this, open: &bool, _, cx| {
                                    this.connectors_open = *open;
                                    cx.notify();
                                }),
                                cx,
                            )),
                    )
                    // How it runs, after a hairline from what goes in.
                    .children(crate::ui::agent::modes::toggles(&self.state, cx).map(
                        |toggles| {
                            h_flex()
                                .flex_none()
                                .gap(px(GROUP_GAP))
                                .child(ensemblr_ui::composer_frame::group_rule(cx))
                                .child(toggles)
                        },
                    ))
                    .child(
                        h_flex()
                            .flex_none()
                            .gap(px(CONTROL_GAP))
                            .child(self.picker_buttons(cx)),
                    ),
            )
            .child(
                h_flex()
                    .flex_none()
                    .ml_auto()
                    .gap(px(CONTROL_GAP))
                    .when_some(self.facts.gauge.clone(), |row, gauge| {
                        row.child(self.gauge(gauge, cx))
                    })
                    .when(self.facts.running, |row| {
                        let stopping = self.state.clone();
                        row.child(
                            Button::new("composer-stop")
                                .outline()
                                .icon(IconName::Square)
                                .label(words::STOP)
                                .tip(Tip::new(words::STOP_TOOLTIP).rising())
                                .on_click(move |_, _, cx| stopping.update(cx, ComposerState::stop)),
                        )
                    })
                    .child(self.send_button(cx)),
            )
    }

    /// Send: what a plain click does now in its tooltip; held while the
    /// field is empty, a send is on its way or a plan waits.
    fn send_button(&self, cx: &Context<'_, Self>) -> impl IntoElement {
        let state = self.state.read(cx);
        let empty = self.input.read(cx).value().trim().is_empty() && state.tray().is_empty();
        let locked = state.plan_waits(cx);
        let storing = state.any_storing();
        let can_send = !empty && !locked && !state.is_sending() && !storing;
        let disposition = self
            .facts
            .disposition
            .unwrap_or(ensemblr_core::followup::Disposition::Start);
        Button::new("composer-send")
            .primary_action(can_send, cx)
            .icon(IconName::ArrowUp)
            .label(words::SEND)
            // The keys live here, not in the toolbar's own line.
            .tip(
                Tip::new(if locked {
                    crate::strings::agent::modes::LOCKED.to_owned()
                } else if storing {
                    words::STILL_STORING.to_owned()
                } else {
                    format!(
                        "{} · {}",
                        words::send_does(disposition),
                        words::send_hint(self.facts.send_with, crate::ui::shortcuts::mac(cx))
                    )
                })
                .rising(),
            )
            .loading(state.is_sending())
            .on_click(cx.listener(|this, event: &gpui::ClickEvent, window, cx| {
                // Shift-click is Send now (the plan's §1.5).
                let how = if event.modifiers().shift {
                    SendHow::Steer
                } else {
                    SendHow::Auto
                };
                this.send(how, window, cx);
            }))
    }

    /// The gauge: a short bar that fills with the context window, its
    /// share beside it ("71%"), all in the muted ink so it never outweighs
    /// Stop or Send, and its popover. It shows only once there is usage
    /// (`shows_gauge`).
    fn gauge(&self, gauge: Gauge, cx: &Context<'_, Self>) -> impl IntoElement {
        let share = gauge.usage.map(fullness);
        let percent = share.map(percent);
        let muted = cx.theme().muted_foreground;
        let bar = div()
            .relative()
            .flex_none()
            .w(px(BAR_WIDTH))
            .h(px(BAR_HEIGHT))
            .rounded_full()
            .bg(muted.opacity(0.25))
            .when_some(share, |bar, share| {
                #[expect(clippy::cast_possible_truncation, reason = "a share from 0 to 1")]
                let share = share.clamp(0., 1.) as f32;
                bar.child(
                    div()
                        .absolute()
                        .left_0()
                        .top_0()
                        .h_full()
                        // Never thinner than its own round end.
                        .w(px((BAR_WIDTH * share).max(BAR_HEIGHT)))
                        .rounded_full()
                        .bg(muted),
                )
            });
        let meter = h_flex()
            .gap(px(ensemblr_ui::space::TIGHT))
            .child(bar)
            .children(percent.map(|percent| {
                div()
                    .text_small()
                    .text_color(muted)
                    .font_features(FontFeatures(std::sync::Arc::new(vec![("tnum".into(), 1)])))
                    .child(words::plan_percent(Some(percent)))
            }));
        let popover = ensemblr_ui::chrome::overlay(Popover::new("composer-gauge"), cx)
            .anchor(Anchor::BottomRight)
            .offset(self.gauge_lift.offset())
            .child(Self::overlay_probe(true, cx))
            .trigger(
                Button::new("composer-gauge-button")
                    .ghost()
                    .dense()
                    .compact()
                    .tip(Tip::new(words::gauge(percent)).rising())
                    .accessibility_label(words::gauge(percent))
                    .child(meter),
            )
            .open(self.gauge_open)
            .on_open_change(cx.listener(|this, open: &bool, _, cx| {
                this.gauge_open = *open;
                cx.notify();
            }))
            .content(move |_, _, cx| gauge_panel(&gauge, cx));
        div()
            .relative()
            .child(popover)
            .child(self.gauge_lift.trigger())
    }
}

/// The gauge's popover: tokens used of the window, the share, each plan
/// window, the cost so far.
fn gauge_panel(gauge: &Gauge, cx: &App) -> Div {
    let muted = cx.theme().muted_foreground;
    let share = gauge.usage.map(fullness);
    let header = h_flex()
        .justify_between()
        .gap_3()
        .child(
            div()
                .text_body()
                .font_weight(FontWeight::MEDIUM)
                .text_color(cx.theme().foreground)
                .child(words::CONTEXT),
        )
        .child(
            div()
                .text_small()
                .font_family(cx.theme().mono_font_family.clone())
                .text_color(muted)
                .child(gauge.usage.map_or_else(
                    || words::NOT_MEASURED.to_owned(),
                    |usage| words::tokens(usage.used, usage.window),
                )),
        );
    let plan = gauge.plan.as_ref().map(|plan| {
        v_flex()
            .gap_1()
            .pt_1()
            .child(
                div()
                    .text_small()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(muted)
                    .child(words::PLAN),
            )
            .children(plan.windows.iter().map(|window| {
                h_flex()
                    .justify_between()
                    .text_small()
                    .text_color(cx.theme().foreground)
                    .child(window.window.clone())
                    .child(
                        div()
                            .font_features(FontFeatures(std::sync::Arc::new(vec![(
                                "tnum".into(),
                                1,
                            )])))
                            .child(words::plan_percent(window.percent)),
                    )
            }))
    });
    v_flex()
        .w(px(GAUGE_WIDTH))
        .gap_2()
        .child(header)
        .when_some(share, |panel, share| {
            #[expect(
                clippy::cast_possible_truncation,
                reason = "a share from 0 to 1, as a percent"
            )]
            let value = (share * 100.) as f32;
            panel
                .child(
                    gpui_component::progress::Progress::new("composer-gauge-bar")
                        .value(value)
                        .color(cx.theme().foreground),
                )
                .child(
                    div()
                        .text_small()
                        .text_color(muted)
                        .child(words::percent_used(percent(share))),
                )
        })
        .children(plan)
        .when_some(gauge.cost, |panel, cost| {
            panel.child(
                div()
                    .text_small()
                    .text_color(muted)
                    .child(words::cost(cost)),
            )
        })
}

/// A share from 0 to 1 as a whole percent.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a share from 0 to 1, as a whole percent"
)]
fn percent(share: f64) -> u8 {
    (share * 100.).round().clamp(0., 100.) as u8
}
