//! The context window meter in the composer's row of buttons: the small
//! ring both apps share (`ensemblr_ui::context_ring`), which fills as the
//! conversation grows and turns the brand's orange once the window is
//! mostly full, so the user sees it coming before Claude Code compacts.
//! Clicking it opens a panel with the tokens used, a bar and the
//! percentage (ADR 0042). A Task with no reading yet shows no meter.

use concierge_client::ContextWindowUsage;
use concierge_core::Harness;
use ensemblr_ui::context_ring;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::parts::SmallText as _;
use ensemblr_ui::tooltip::Tipped as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{Anchor, App, Div, FontWeight, Hsla, ParentElement as _, Styled as _, div, px};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::popover::Popover;
use gpui_component::progress::Progress;
use gpui_component::{ActiveTheme as _, h_flex, v_flex};

use crate::model::context_window::{
    fraction, is_mostly_full, nearly_full, percent, share, summary, tokens,
};
use crate::words::{tr, tr_with};

/// How wide the panel is.
const PANEL_WIDTH: f32 = 248.;

/// The meter for `usage`: the shared ring (`ensemblr_ui::context_ring`),
/// which opens the panel.
pub(crate) fn meter(usage: ContextWindowUsage, harness: Harness, cx: &App) -> Popover {
    let label = summary(usage);
    ensemblr_ui::chrome::overlay(Popover::new("context-window-meter"), cx)
        .anchor(Anchor::BottomRight)
        .trigger(
            Button::new("context-window-meter-ring")
                .dense()
                .ghost()
                .compact()
                .tip(label.clone())
                .child(context_ring::meter(
                    share(usage),
                    format!("{}%", percent(usage)),
                    label.into(),
                    cx,
                )),
        )
        .content(move |_, _, cx| panel(usage, harness, cx))
}

/// The details: "Context window", the tokens used of the window's, a bar
/// and the share used.
pub(crate) fn panel(usage: ContextWindowUsage, harness: Harness, cx: &App) -> Div {
    let muted = cx.theme().muted_foreground;
    v_flex()
        .w(px(PANEL_WIDTH))
        .gap_2()
        .child(
            h_flex()
                .justify_between()
                .items_baseline()
                .gap_3()
                .child(
                    div()
                        .text_body()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(cx.theme().foreground)
                        .child(tr("composer-context-title")),
                )
                .child(
                    div()
                        .text_small()
                        .font_family(cx.theme().mono_font_family.clone())
                        .text_color(muted)
                        .child(tokens(usage)),
                ),
        )
        .child(
            Progress::new("context-window-meter-bar")
                .value(fraction(usage) * 100.)
                .color(meter_color(usage, cx)),
        )
        .child(div().text_small().text_color(muted).child(tr_with(
            "composer-context-used",
            &[("percent", percent(usage).into())],
        )))
        .when(is_mostly_full(usage), |panel| {
            panel.child(
                div()
                    .text_small()
                    .text_color(muted)
                    .child(nearly_full(harness)),
            )
        })
}

/// The meter's colour: the ring's.
fn meter_color(usage: ContextWindowUsage, cx: &App) -> Hsla {
    context_ring::color(share(usage), cx)
}
