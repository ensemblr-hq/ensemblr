//! The row under the field, Concierge's: attach, how it runs (Plan and
//! AFK), the model and thinking picker (ghost buttons with a chevron, DL
//! §4.1), and at the right the context gauge and its popover, the
//! microphone, and Send, whose tooltip says what a plain click does now and
//! which turns into Stop while a turn runs with nothing to send. Under the
//! frame, the quiet line of where the chat works: its Connectors, then its
//! linked directories and the folder button.

use ensemblr_core::followup::SendHow;
use ensemblr_ui::composer_frame::{CONTROL_GAP, GROUP_GAP};
use ensemblr_ui::parts::{Dense as _, PrimaryAction as _};
use ensemblr_ui::tooltip::{Tip, Tipped as _};
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    Anchor, App, Context, Div, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Styled as _, Window, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::popover::Popover;
use gpui_component::{ActiveTheme as _, Icon, IconName, h_flex, v_flex};

use super::{ComposerView, Gauge};
use crate::command::chat::AttachFile;
use crate::model::chat::composer::{fullness, shell};
use crate::state::chat::composer::ComposerState;
use crate::strings::chat::composer as words;

/// The gauge's popover's least width; it grows with a longer translation.
const GAUGE_WIDTH: f32 = 260.;

impl ComposerView {
    /// The row of buttons, Concierge's sizes and spacing: attach, how it
    /// runs (Plan and AFK, then the model), and, at the right, the gauge,
    /// the microphone and Send or Stop.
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
                        Button::new("composer-attach")
                            .ghost()
                            .icon(Icon::new(gpui::assets::IconName::Paperclip))
                            .tip(Tip::new(words::ATTACH))
                            .on_click(|_, window, cx| {
                                window.dispatch_action(Box::new(AttachFile), cx);
                            }),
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
                            .child(self.picker_buttons(cx))
                            .children(self.environment_picker(cx)),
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
                    .children(self.microphone(cx))
                    .child(self.send_or_stop(cx)),
            )
    }

    /// Whether the draft in the field is a `!` shell command: the box
    /// shows its cue and Send says it runs in the Dock.
    pub(super) fn shell_mode(&self, cx: &App) -> bool {
        let content = self.input.read(cx).content();
        shell::is_shell(&self.state.read(cx).message(&content))
    }

    /// Send and Stop in one icon-only button: Stop while a turn runs and
    /// there's nothing to send, Send otherwise.
    fn send_or_stop(&self, cx: &Context<'_, Self>) -> Button {
        let state = self.state.read(cx);
        // A message on its way keeps Send and its spinner up.
        let draft = state.is_sending()
            || !state.tray().is_empty()
            || !self.input.read(cx).value().trim().is_empty();
        if !ensemblr_ui::composer_frame::shows_stop(self.facts.running, draft) {
            return self.send_button(cx);
        }
        let stopping = self.state.clone();
        Button::new("composer-send")
            .primary()
            .icon(IconName::Square)
            .accessibility_label(words::STOP)
            .tip(Tip::new(words::STOP_TOOLTIP))
            .on_click(move |_, _, cx| stopping.update(cx, ComposerState::stop))
    }

    /// The quiet line under the frame, as Concierge's Task context: the
    /// Session's Connectors, then, after a hairline, its linked
    /// directories and the folder button. Small muted text whose controls
    /// show only under the pointer; every panel it opens sits just above
    /// the button that opened it.
    pub(super) fn footer(&self, cx: &Context<'_, Self>) -> impl IntoElement {
        let connectors = crate::ui::agent::connectors::trigger(
            &self.state,
            &self.connectors_lift,
            self.connectors_open,
            cx.listener(|this, open: &bool, _, cx| {
                this.connectors_open = *open;
                cx.notify();
            }),
            cx,
        );
        h_flex()
            .id("composer-footer")
            .w_full()
            .flex_wrap()
            .gap_x_3()
            .gap_y_1()
            .text_small()
            .text_color(cx.theme().muted_foreground)
            .when_some(connectors, |line, connectors| {
                line.child(connectors)
                    .child(ensemblr_ui::composer_frame::line_rule(cx))
            })
            .child(
                h_flex()
                    .max_w_full()
                    .min_w_0()
                    .flex_wrap()
                    .gap_1()
                    .children(crate::ui::agent::files::linked_chips(&self.state, cx))
                    .child(crate::ui::agent::files::attach_button(&self.state, cx)),
            )
    }

    /// Send: what a plain click does now in its tooltip; held while the
    /// field is empty, a send is on its way or a plan waits.
    fn send_button(&self, cx: &Context<'_, Self>) -> Button {
        let state = self.state.read(cx);
        let empty = self.input.read(cx).value().trim().is_empty() && state.tray().is_empty();
        let locked = state.plan_waits(cx);
        let storing = state.any_storing();
        let restart_pending = state.update_restart_pending(cx);
        let can_send = !empty && !locked && !state.is_sending() && !storing && !restart_pending;
        let disposition = self
            .facts
            .disposition
            .unwrap_or(ensemblr_core::followup::Disposition::Start);
        Button::new("composer-send")
            .primary_action(can_send, cx)
            .icon(IconName::ArrowUp)
            .accessibility_label(words::SEND)
            // The keys live here and not in the toolbar's own line.
            .tip(
                Tip::new(if restart_pending {
                    ensemblr_ui::updates::send_paused_label().to_owned()
                } else if locked {
                    crate::strings::agent::modes::LOCKED.to_string()
                } else if storing {
                    words::STILL_STORING.to_string()
                } else {
                    // A `!` draft starts a terminal before anything is sent.
                    let does = if self.shell_mode(cx) {
                        words::RUN_IN_DOCK.get()
                    } else {
                        words::send_does(disposition)
                    };
                    words::send_tip(
                        does,
                        &words::send_hint(self.facts.send_with, crate::ui::shortcuts::mac(cx)),
                    )
                }),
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

    /// The gauge ([`gauge_popover`]), its popover open as the composer
    /// keeps it. It shows only once there is usage (`shows_gauge`).
    fn gauge(&self, gauge: Gauge, cx: &Context<'_, Self>) -> impl IntoElement {
        gauge_popover(gauge, cx)
            .open(self.gauge_open)
            .on_open_change(cx.listener(|this, open: &bool, _, cx| {
                this.gauge_open = *open;
                cx.notify();
            }))
    }
}

/// The gauge: Concierge's ring (`ensemblr_ui::context_ring`), which fills
/// with the context window and takes the accent, its share beside it, once
/// the window is mostly full; and its popover, which opens on its own
/// unless the caller holds it open. A sub-agent's strip shows it too.
pub(in crate::ui::chat) fn gauge_popover(gauge: Gauge, cx: &App) -> Popover {
    let share = gauge.usage.map(fullness);
    let percent = share.map(percent);
    let label = words::gauge(percent);
    let meter = ensemblr_ui::context_ring::meter(
        share.unwrap_or(0.),
        percent.map(words::percent).unwrap_or_default(),
        label.clone().into(),
        cx,
    );
    ensemblr_ui::chrome::overlay(Popover::new("composer-gauge"), cx)
        .anchor(Anchor::BottomRight)
        .offset(px(ensemblr_ui::parts::POPOVER_OFFSET))
        .trigger(
            Button::new("composer-gauge-button")
                .ghost()
                .dense()
                .compact()
                .tip(Tip::new(label.clone()))
                .accessibility_label(label)
                .child(meter),
        )
        .content(move |_, _, cx| gauge_panel(&gauge, cx))
}

/// The gauge's popover: tokens used of the window and the share.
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
                .flex_none()
                .whitespace_nowrap()
                .text_small()
                .font_family(cx.theme().mono_font_family.clone())
                .text_color(muted)
                .child(gauge.usage.map_or_else(
                    || words::NOT_MEASURED.to_string(),
                    |usage| words::tokens(usage.used, usage.window),
                )),
        );
    v_flex()
        .min_w(px(GAUGE_WIDTH))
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
