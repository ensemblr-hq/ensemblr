//! The sidebar's foot, 40 px and no rule (Concierge's): the health mark, the
//! Environments globe beside it while the app has several,
//! its phrase naming the worst problem in its tooltip, which opens a popover with the
//! daemon and each Harness, then Settings and the keyboard shortcuts (the
//! design language, §3.5). Phase 15 (Builder B) adds the setup rollup to
//! the popover: what wants a look, and Open Diagnostics.

use ensemblr_ui::tooltip::{Tip, Tipped as _};
use ensemblr_ui::type_ramp::TypeRamp as _;
use std::rc::Rc;

use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::probe::Probe as _;
use gpui::{
    Action, Anchor, AnyElement, App, Context, IntoElement, ParentElement as _, Styled as _, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::popover::Popover;
use gpui_component::{ActiveTheme as _, Icon, h_flex, v_flex};

use super::Sidebar;
use super::nav::chord_of;
use crate::command::settings::{OpenSettings, OpenSettingsPane, SettingsCommand};
use crate::command::{CommandId, ShowShortcuts};
use crate::model::health::{self, Line, Phrase, Tone};
use crate::model::setup as rollup;
use crate::state::app::AppState;
use crate::state::prefs::Prefs;
use crate::strings::{setup as setup_words, sidebar as words};
use crate::ui::setup::{PillTone, pill};

/// The footer's height (Concierge's `FOOTER_HEIGHT`).
pub(super) const HEIGHT: f32 = 40.;

/// The popover's width.
const POPOVER_WIDTH: f32 = 300.;

/// The most checks the popover lists; Diagnostics has them all.
const ROLLUP_ROWS: usize = 4;

/// The footer.
pub(super) fn footer(
    sidebar: &Sidebar,
    app: &AppState,
    cx: &Context<'_, Sidebar>,
) -> impl IntoElement {
    let harnesses = app.store().harnesses();
    // The phrase agrees with the popover: a setup check that breaks work
    // warns here too (ADR 0139's quiet rule keeps the rest in the popover).
    let report = Prefs::get(cx).and_then(|prefs| prefs.setup.read(cx).report());
    let phrase = health::with_setup(
        health::worst(app.connection(), harnesses),
        rollup::broken(report),
    );
    let lines: Rc<Vec<(Line, Phrase, Tone)>> = Rc::new(health::lines(app.connection(), harnesses));
    // The mark alone, its phrase in the tooltip: the same words the
    // popover's lines agree with.
    let trigger = Button::new("health")
        .ghost()
        .dense()
        .probe("health")
        .w(px(ensemblr_ui::parts::DENSE_CONTROL))
        .tip(words::health(phrase))
        .child(trigger_mark(health::tone(phrase), cx));
    let popover = ensemblr_ui::chrome::overlay(Popover::new("health-popover"), cx)
        .anchor(Anchor::BottomLeft)
        .offset(px(ensemblr_ui::parts::POPOVER_OFFSET))
        .open(sidebar.health_open)
        .on_open_change(cx.listener(|this, open: &bool, _, cx| this.set_health_open(*open, cx)))
        .trigger(trigger)
        .content(move |_, _, cx| panel(&lines, cx))
        .child(top_probe(cx));
    let settings = Button::new("settings")
        .ghost()
        .dense()
        .icon(Icon::new(gpui::assets::IconName::Settings))
        .probe("sidebar-settings")
        .tip(with_keys(
            setup_words::SETTINGS.get(),
            CommandId::Settings(SettingsCommand::OpenSettings),
        ))
        .on_click(|_, window, cx| window.dispatch_action(OpenSettings.boxed_clone(), cx));
    let shortcuts = Button::new("shortcuts")
        .ghost()
        .dense()
        .icon(Icon::new(gpui::assets::IconName::Keyboard))
        .tip(with_keys(words::SHORTCUTS.get(), CommandId::ShowShortcuts))
        .on_click(|_, window, cx| window.dispatch_action(ShowShortcuts.boxed_clone(), cx));
    h_flex()
        .h(px(HEIGHT))
        .flex_none()
        .gap_1()
        .px_2()
        .justify_between()
        .text_body()
        .text_color(cx.theme().sidebar_foreground)
        .child(
            h_flex()
                .min_w_0()
                .gap_1()
                .child(popover)
                .children(super::inbox::bell(sidebar, app, cx))
                .children(super::globe::globe(sidebar, app, cx)),
        )
        .child(h_flex().flex_none().child(settings).child(shortcuts))
}

/// A probe over the popover's whole frame that tells the sidebar where
/// its top edge painted, so the rows under it can be hidden.
pub(super) fn top_probe(cx: &Context<'_, Sidebar>) -> impl IntoElement + use<> {
    let view = cx.entity().downgrade();
    gpui::canvas(
        move |bounds, _, cx| {
            // Read before writing: gpui-fast draws every view that read the
            // sidebar again after it is updated, changed or not.
            let top = bounds.top();
            if let Some(view) = view.upgrade()
                && view.read(cx).popover_top != Some(top)
            {
                view.update(cx, |this, cx| this.popover_painted(top, cx));
            }
        },
        |_, (), _, _| {},
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

/// The footer trigger's mark: the popover's, but a healthy one in green,
/// so all-well reads at a glance without a word beside it.
fn trigger_mark(tone: Tone, cx: &App) -> AnyElement {
    use ensemblr_ui::status_mark::{Shape, Tone as MarkTone, mark as shared};
    match tone {
        Tone::Fine => shared(Shape::Finished, MarkTone::Finished, cx),
        _ => mark(tone, cx),
    }
}

/// The health mark, from the shared set (ADR 0138): a check when all is
/// well, the spinner while something is under way, a dashed circle for a
/// Harness that isn't installed, a crossed circle for a problem.
fn mark(tone: Tone, cx: &App) -> AnyElement {
    use ensemblr_ui::status_mark::{Shape, Tone as MarkTone, mark};
    match tone {
        Tone::Fine => mark(Shape::Finished, MarkTone::Idle, cx),
        Tone::Busy => mark(Shape::Working, MarkTone::Ink, cx),
        Tone::Absent => mark(Shape::Pending, MarkTone::Idle, cx),
        Tone::Problem => mark(Shape::Failed, MarkTone::Failed, cx),
    }
}

/// The popover: the daemon, then each Harness, each with its state, then
/// the setup rollup.
fn panel(lines: &[(Line, Phrase, Tone)], cx: &App) -> AnyElement {
    v_flex()
        .w(px(POPOVER_WIDTH))
        .gap_1()
        .children(lines.iter().map(|(line, phrase, tone)| {
            h_flex()
                .h(px(26.))
                .gap_2()
                .text_body()
                .child(mark(*tone, cx))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .child(words::line(*line)),
                )
                .child(
                    div()
                        .flex_none()
                        .text_small()
                        .text_color(cx.theme().muted_foreground)
                        .child(words::line_state(*phrase)),
                )
        }))
        .children(setup_rollup(cx))
        .into_any_element()
}

/// What the setup checks say, under a hairline: one phrase, the checks
/// that want a look, and Open Diagnostics.
fn setup_rollup(cx: &App) -> Option<AnyElement> {
    let setup = Prefs::get(cx)?.setup.read(cx);
    let report = setup.report();
    let summary = rollup::summary(report);
    let looks: Vec<_> = report.map(rollup::attention).unwrap_or_default();
    let muted = cx.theme().muted_foreground;
    Some(
        v_flex()
            .mt_1()
            .pt_2()
            .gap_1()
            .border_t_1()
            .border_color(cx.theme().border)
            .child(
                h_flex()
                    .gap_2()
                    .child(
                        div()
                            .text_small()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(muted)
                            .child(setup_words::SETUP),
                    )
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_small()
                            .text_color(muted)
                            .child(setup_words::summary(summary)),
                    ),
            )
            .children(looks.into_iter().take(ROLLUP_ROWS).map(|check| {
                let failed = matches!(check.state, ensemblr_core::setup::CheckState::Failed(_));
                h_flex()
                    .h(px(26.))
                    .gap_2()
                    .text_body()
                    // A warning works: the idle ring, never the failed mark.
                    .child(mark(if failed { Tone::Problem } else { Tone::Absent }, cx))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .child(setup_words::name(check.id)),
                    )
                    .child(pill(
                        if failed {
                            PillTone::Failed
                        } else {
                            PillTone::Neutral
                        },
                        setup_words::state(&check.state),
                        cx,
                    ))
            }))
            .child(
                h_flex().pt_1().child(
                    Button::new("open-diagnostics")
                        .outline()
                        .dense()
                        .label(setup_words::OPEN_DIAGNOSTICS)
                        .on_click(|_, window, cx| {
                            window.dispatch_action(
                                Box::new(OpenSettingsPane {
                                    pane: ensemblr_core::setup::SettingsPane::Diagnostics,
                                }),
                                cx,
                            );
                        }),
                ),
            )
            .into_any_element(),
    )
}

/// `label`'s tooltip, with the chord `id` is bound to muted at its right.
fn with_keys(label: &'static str, id: CommandId) -> Tip {
    let tip = Tip::new(label);
    match chord_of(id) {
        Some(keys) => tip.shortcut(keys),
        None => tip,
    }
}
