//! The row under the field: attach, the model and thinking picker (ghost
//! buttons with a chevron, DL §4.1), the send key's hint, the context
//! gauge and its popover, the preview toggle, Stop while a turn runs, and
//! Send, whose tooltip says what a plain click does now.

use ensemblr_core::followup::SendHow;
use ensemblr_ui::composer_frame::{CONTROL_GAP, GROUP_GAP};
use ensemblr_ui::parts::{Dense as _, PrimaryAction as _};
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    Anchor, App, Context, Div, FontFeatures, FontWeight, IntoElement, ParentElement as _,
    Styled as _, Window, div, px,
};
use gpui_component::Selectable as _;
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::popover::Popover;
use gpui_component::progress::ProgressCircle;
use gpui_component::{ActiveTheme as _, Icon, IconName, h_flex, v_flex};

use super::{ComposerView, Gauge};
use crate::command::chat::AttachFile;
use crate::model::chat::composer::fullness;
use crate::state::chat::composer::ComposerState;
use crate::strings::chat::composer as words;

/// The Connectors trigger's place, after the attachments: the connectors
/// work (`ui-climb/e95-connectors`) puts its trigger here, at the toolbar's
/// button size.
fn connectors_slot() -> Option<gpui::AnyElement> {
    None
}

/// The gauge's ring.
const RING: f32 = 15.;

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
                                    .tip(words::ATTACH)
                                    .on_click(|_, window, cx| {
                                        window.dispatch_action(Box::new(AttachFile), cx);
                                    }),
                            )
                            .children(crate::ui::agent::files::attach_button(&self.state, cx))
                            .children(connectors_slot()),
                    )
                    .children(crate::ui::agent::modes::toggles(&self.state, cx))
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
                    .child(
                        Button::new("composer-preview-toggle")
                            .ghost()
                            .dense()
                            .icon(IconName::Eye)
                            .label(words::PREVIEW_LABEL)
                            .selected(self.preview.is_some())
                            .tip(if self.preview.is_some() {
                                words::PREVIEW_OFF
                            } else {
                                words::PREVIEW
                            })
                            .on_click(
                                cx.listener(|this, _, window, cx| this.toggle_preview(window, cx)),
                            ),
                    )
                    .when(self.facts.running, |row| {
                        let stopping = self.state.clone();
                        row.child(
                            Button::new("composer-stop")
                                .outline()
                                .icon(IconName::Square)
                                .label(words::STOP)
                                .tip(words::STOP_TOOLTIP)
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
        let can_send = !empty && !locked && !state.is_sending() && !state.any_storing();
        let disposition = self
            .facts
            .disposition
            .unwrap_or(ensemblr_core::followup::Disposition::Start);
        Button::new("composer-send")
            .primary_action(can_send, cx)
            .icon(IconName::ArrowUp)
            .label(words::SEND)
            // The keys live here, not in the toolbar's own line.
            .tip(if locked {
                crate::strings::agent::modes::LOCKED.to_owned()
            } else {
                format!(
                    "{} · {}",
                    words::send_does(disposition),
                    words::send_hint(self.facts.send_with)
                )
            })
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

    /// The gauge: a ring that fills with the context window, and its
    /// popover. It shows only once there is usage (`shows_gauge`).
    fn gauge(&self, gauge: Gauge, cx: &Context<'_, Self>) -> impl IntoElement {
        let share = gauge.usage.map(fullness);
        let percent = share.map(percent);
        let muted = cx.theme().muted_foreground;
        let ring = div()
            .relative()
            .size(px(RING))
            .child(
                ProgressCircle::new("composer-gauge-track")
                    .value(100.)
                    .color(muted.opacity(if share.is_some() { 0.18 } else { 0.45 }))
                    .absolute()
                    .size(px(RING)),
            )
            .when_some(share, |ring, share| {
                #[expect(
                    clippy::cast_possible_truncation,
                    reason = "a share from 0 to 1, as a percent"
                )]
                let value = (share * 100.) as f32;
                ring.child(
                    ProgressCircle::new("composer-gauge-fill")
                        .value(value)
                        .color(cx.theme().foreground)
                        .accessibility_label(words::gauge(percent))
                        .absolute()
                        .size(px(RING)),
                )
            });
        Popover::new("composer-gauge")
            .anchor(Anchor::BottomRight)
            .trigger(
                Button::new("composer-gauge-button")
                    .ghost()
                    .dense()
                    .compact()
                    .tip(words::gauge(percent))
                    .child(ring),
            )
            .open(self.gauge_open)
            .on_open_change(cx.listener(|this, open: &bool, _, cx| {
                this.gauge_open = *open;
                cx.notify();
            }))
            .content(move |_, _, cx| gauge_panel(&gauge, cx))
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
