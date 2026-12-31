//! The Setup screen, in place of the sidebar and the open Task while no
//! Harness is installed and signed in: the brand, what Concierge needs, a
//! card each for Claude Code, Codex and Muse Code side by side with the fix it
//! offers, and a line that points to Pi's documentation. It moves on by itself once
//! a Harness is ready (ADR 0050, ADR 0199, ADR 0200).

use concierge_core::Harness;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::settings_parts::note;
use ensemblr_ui::status_mark::{self as marks, Shape, Tone};
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Context, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::scroll::Scrollbar;
use gpui_component::{ActiveTheme as _, IconName, h_flex, v_flex};

use super::MainWindow;
use crate::model::fix::{Fix, PI_DOCS};
use crate::model::picker;
use crate::model::setup::{Card, Mark, Setup};
use crate::state::app::AppState;
use crate::ui::fix::{Look, fix_view};
use crate::ui::parts::{brand_mark, muted};
use crate::words::{tr, tr_with};

/// How wide the screen's column is: three cards and the gaps between them.
const COLUMN_WIDTH: f32 = 1040.;

/// The narrowest a card gets before one wraps to the next row.
const CARD_MIN_WIDTH: f32 = 300.;

/// The size of the brand mark over the title.
const MARK_SIZE: f32 = 44.;

/// The size of a status mark.
const STATUS_MARK_SIZE: f32 = 16.;

/// The size of a Harness's mark in its card's title.
const HARNESS_MARK_SIZE: f32 = 20.;

impl MainWindow {
    /// Scrolls the Setup screen to its end, for the scenes of a window too
    /// short for it.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn scroll_setup_to_end(&self) {
        self.setup_scroll.scroll_to_bottom();
    }

    /// `setup` as the whole screen, which scrolls in a window too short for
    /// it.
    pub(super) fn setup_screen(&self, setup: &Setup, cx: &Context<'_, Self>) -> impl IntoElement {
        let needs_guide = setup
            .cards
            .iter()
            .any(|card| matches!(&card.fix, Some(Fix::Install { ways, .. }) if ways.is_empty()));
        let checking = self.app.read(cx).is_checking_setup();
        let screen = v_flex()
            .w_full()
            .min_h_full()
            .justify_center()
            .items_center()
            .p_8()
            .child(
                v_flex()
                    .w_full()
                    .max_w(px(COLUMN_WIDTH))
                    .gap_6()
                    .child(
                        v_flex()
                            .items_center()
                            .gap_4()
                            .child(brand_mark(px(MARK_SIZE)))
                            .child(
                                v_flex()
                                    .items_center()
                                    .gap_1()
                                    .child(div().text_title().child(tr("main-window-setup-title")))
                                    .child(
                                        div()
                                            .text_center()
                                            .child(muted(tr("main-window-setup-intro"), cx)),
                                    ),
                            ),
                    )
                    .child(
                        h_flex()
                            .flex_wrap()
                            .items_stretch()
                            .gap_4()
                            .children(setup.cards.iter().map(|card| self.card(card, cx))),
                    )
                    .when_some(setup.restarting, |column, harness| {
                        column.child(
                            h_flex()
                                .justify_center()
                                .gap_2()
                                .child(marks::spinner(
                                    STATUS_MARK_SIZE,
                                    cx.theme().muted_foreground,
                                ))
                                .child(div().text_center().child(muted(
                                    tr_with(
                                        "main-window-setup-restarting",
                                        &[("harness", harness.to_string().into())],
                                    ),
                                    cx,
                                ))),
                        )
                    })
                    .child(Self::pi_line(needs_guide, checking, cx)),
            );
        div()
            .relative()
            .size_full()
            .child(
                div()
                    .id("setup-screen")
                    .size_full()
                    .overflow_y_scroll()
                    .track_scroll(&self.setup_scroll)
                    .child(screen),
            )
            .child(Scrollbar::vertical(&self.setup_scroll))
    }

    /// One Harness: its mark and name, where it stands, and its fix; for Muse
    /// Code also what Meta may do with what a subscription sends.
    fn card(&self, card: &Card, cx: &Context<'_, Self>) -> AnyElement {
        let app = self.app.read(cx);
        let harness = card.harness;
        let look = Look {
            primary: harness == Harness::ClaudeCode,
            small: false,
        };
        v_flex()
            .flex_1()
            .min_w(px(CARD_MIN_WIDTH))
            .gap_4()
            .p_4()
            .rounded_xl()
            .border_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().popover)
            .child(
                h_flex()
                    .gap_2()
                    .child(picker::mark(harness).icon().size(px(HARNESS_MARK_SIZE)))
                    .child(div().text_section().child(harness.to_string())),
            )
            .child(status(card, cx))
            .when_some(card.fix.as_ref(), |column, fix| {
                column.child(fix_view(
                    fix,
                    app.details_open(harness),
                    app.is_fixing(harness),
                    look,
                    &self.app,
                    cx,
                ))
            })
            .when(harness == Harness::Muse, |column| {
                column.child(note(tr("main-window-setup-muse-training"), cx))
            })
            .into_any_element()
    }

    /// Pi's line, and where the user checks again after following a guide.
    fn pi_line(needs_guide: bool, checking: bool, cx: &Context<'_, Self>) -> AnyElement {
        h_flex()
            .flex_wrap()
            .justify_center()
            .items_center()
            .gap_x_3()
            .gap_y_1()
            .child(
                div()
                    .text_body()
                    .child(muted(tr("main-window-setup-pi-works"), cx)),
            )
            .child(
                Button::new("setup-pi-docs")
                    .ghost()
                    .dense()
                    .icon(IconName::ExternalLink)
                    .label(tr("main-window-setup-pi-docs"))
                    .tip(PI_DOCS)
                    .on_click(|_, _, cx| cx.open_url(PI_DOCS)),
            )
            .when(needs_guide, |row| {
                row.child(
                    Button::new("setup-check-again")
                        .ghost()
                        .dense()
                        .label(tr("main-window-setup-check-again"))
                        .loading(checking)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.app.update(cx, AppState::check_setup);
                        })),
                )
            })
            .into_any_element()
    }
}

/// A card's status: its mark, where it stands, and what else is known.
fn status(card: &Card, cx: &App) -> AnyElement {
    let color = match card.mark {
        Mark::Attention => cx.theme().warning,
        Mark::Done | Mark::Problem | Mark::Waiting => cx.theme().muted_foreground,
    };
    v_flex()
        .gap_1()
        .child(
            h_flex().gap_2().child(mark(card.mark, cx)).child(
                div()
                    .text_body()
                    .font_weight(FontWeight::MEDIUM)
                    .child(card.status.clone()),
            ),
        )
        .when_some(card.detail.clone(), |column, detail| {
            column.child(div().text_body().text_color(color).child(detail))
        })
        .into_any_element()
}

/// A status's mark, from the shared set (ADR 0138): a check, a crossed
/// circle, or a dashed circle while it waits.
fn mark(mark: Mark, cx: &App) -> AnyElement {
    let (shape, tone) = match mark {
        Mark::Done => (Shape::Finished, Tone::Finished),
        Mark::Attention => (Shape::Finished, Tone::Needs),
        Mark::Problem => (Shape::Failed, Tone::Failed),
        Mark::Waiting => (Shape::Pending, Tone::Idle),
    };
    marks::glyph(shape, STATUS_MARK_SIZE, marks::tone_color(tone, cx))
}
