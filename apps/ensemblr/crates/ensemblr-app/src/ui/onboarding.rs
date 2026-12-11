//! The first-run wizard (phase 15 §1.5, Builder C): a 560 px column over
//! the whole window, its steps Welcome, Harness, GitHub, Linear and Ready,
//! each one doable later, the whole of it skippable and run again from
//! Settings and Help. Its steps go in `onboarding/`, declared here: one
//! module a step, the footer's buttons, and the parts they share.

mod footer;
mod github;
mod harness;
mod linear;
mod parts;
mod ready;
#[cfg(test)]
mod tests;
mod welcome;

use ensemblr_ui::chrome;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, AnyView, App, AppContext as _, Context, Entity, FontWeight,
    InteractiveElement as _, IntoElement, ParentElement as _, Render, ScrollHandle,
    StatefulInteractiveElement as _, Styled as _, Subscription, Window, div, px,
};
use gpui_component::{ActiveTheme as _, h_flex, v_flex};

use crate::model::onboarding::{Outcome, Step, gate};
use crate::state::app::AppState;
use crate::state::layout::Layout;
use crate::state::onboarding::Onboarding;
use crate::state::prefs::Prefs;
use crate::strings::onboarding as words;
use crate::ui::lockup::Lockup;

/// The column's width.
const COLUMN: f32 = 560.;

/// A progress dot's side.
const DOT: f32 = 6.;

/// The wizard, while it shows. The Main window makes it when the wizard
/// opens and drops it when it closes.
pub(crate) struct OnboardingView {
    app: Entity<AppState>,
    onboarding: Option<Entity<Onboarding>>,
    /// The brand's wordmark Welcome opens on (ADR 0137).
    lockup: Entity<Lockup>,
    scroll: ScrollHandle,
    _subscriptions: Vec<Subscription>,
}

impl std::fmt::Debug for OnboardingView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OnboardingView").finish_non_exhaustive()
    }
}

impl OnboardingView {
    /// The wizard for `app`.
    pub(crate) fn new(
        app: Entity<AppState>,
        layout: Entity<Layout>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let _ = (layout, window);
        let onboarding = Prefs::get(cx).map(|prefs| prefs.onboarding.clone());
        let subscriptions = onboarding
            .iter()
            .map(|onboarding| cx.observe(onboarding, |_, _, cx| cx.notify()))
            .collect();
        Self {
            app,
            onboarding,
            lockup: cx.new(|_| Lockup::word()),
            scroll: ScrollHandle::new(),
            _subscriptions: subscriptions,
        }
    }

    /// The header: the brand's wordmark on Welcome, the progress on the
    /// others, then the step's title and its sentence.
    fn header(&self, onboarding: &Onboarding, cx: &App) -> AnyElement {
        let wizard = onboarding.wizard();
        let step = wizard.step;
        let top = match step {
            Step::Welcome => Some(
                div()
                    .pb_2()
                    .child(AnyView::from(self.lockup.clone()))
                    .into_any_element(),
            ),
            step if shows_progress(step) => Some(progress(onboarding, cx)),
            // Ready's tally sits in its card: dots here would read as
            // step 1 again.
            _ => None,
        };
        v_flex()
            .gap_3()
            .children(top)
            .child(
                v_flex()
                    .gap_1()
                    .child(
                        div()
                            .text_xl()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(title(step, onboarding)),
                    )
                    .child(
                        div()
                            .text_body()
                            .text_color(cx.theme().muted_foreground)
                            .child(words::line(step, wizard.forges)),
                    ),
            )
            .into_any_element()
    }

    /// The step's body.
    fn body(&self, onboarding: &Onboarding, cx: &App) -> AnyElement {
        let Some(entity) = self.onboarding.clone() else {
            return div().into_any_element();
        };
        match onboarding.wizard().step {
            Step::Welcome => welcome::body(&entity, onboarding, cx),
            Step::Harness => harness::body(onboarding, cx),
            Step::Github => github::body(&entity, onboarding, cx),
            Step::Linear => linear::body(onboarding, cx),
            Step::Ready => ready::body(onboarding, cx),
        }
    }
}

/// A step's title: Ready says "Almost ready" while no agent can start.
fn title(step: Step, onboarding: &Onboarding) -> String {
    if step == Step::Ready && !gate(Step::Harness, onboarding.report()) {
        words::ALMOST_READY.get().to_owned()
    } else {
        words::title(step, onboarding.wizard().forges)
    }
}

/// Whether `step`'s header shows the dots and "Step 2 of 3": the gated
/// steps only, not Welcome's wordmark nor Ready's summary.
const fn shows_progress(step: Step) -> bool {
    !matches!(step, Step::Welcome | Step::Ready)
}

/// "Step 2 of 3" and a dot a gated step: filled when resolved or passed,
/// hollow ahead, a ring for one left for later.
fn progress(onboarding: &Onboarding, cx: &App) -> AnyElement {
    let wizard = onboarding.wizard();
    let of = Step::GATED.len();
    let dots = Step::GATED.map(|step| {
        let outcome = wizard.outcome(step, onboarding.report());
        let filled = outcome == Outcome::Resolved || step <= wizard.step;
        div()
            .size(px(DOT))
            .rounded_full()
            .border_1()
            .border_color(cx.theme().muted_foreground)
            .when(filled, |dot| {
                dot.bg(cx.theme().foreground)
                    .border_color(cx.theme().foreground)
            })
    });
    let label = wizard
        .step
        .number()
        .map(|number| words::progress(number, of))
        .unwrap_or_default();
    h_flex()
        .gap_2()
        .text_small()
        .text_color(cx.theme().muted_foreground)
        .child(h_flex().gap_2().children(dots))
        .child(label)
        .into_any_element()
}

impl Render for OnboardingView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let Some(entity) = self.onboarding.clone() else {
            return chrome::panel(true, div().into_any_element(), cx).into_any_element();
        };
        let onboarding = entity.read(cx);
        let header = self.header(onboarding, cx);
        let body = self.body(onboarding, cx);
        let footer = footer::footer(&self.app, &entity, onboarding, cx);
        let column = v_flex()
            .debug_selector(|| "wizard".to_owned())
            .w(px(COLUMN))
            .max_w_full()
            .py(px(40.))
            .gap(px(24.))
            .child(header)
            .child(body)
            .child(footer);
        chrome::panel(
            true,
            div()
                .relative()
                .size_full()
                .child(
                    div()
                        .id("onboarding")
                        .size_full()
                        .overflow_y_scroll()
                        .track_scroll(&self.scroll)
                        .child(
                            v_flex()
                                .min_h_full()
                                .w_full()
                                .px(px(24.))
                                .items_center()
                                .justify_center()
                                .child(column),
                        ),
                )
                .child(ensemblr_ui::scrollbars::pane_edge(&self.scroll))
                .into_any_element(),
            cx,
        )
        .into_any_element()
    }
}
