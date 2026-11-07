//! The wizard's footer: the way back (or out) on the left, and on the right
//! Do this later, Check again and the one primary, Continue or what Ready
//! does. A Continue that is off says why at the head of the buttons; on
//! Welcome it shows only once a start is picked.

use ensemblr_ui::parts::PrimaryAction as _;
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::{
    Action as _, AnyElement, App, Entity, IntoElement as _, ParentElement as _, Styled as _, div,
    px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::h_flex;

use super::ready;
use crate::command::settings::RecheckSetup;
use crate::model::onboarding::Step;
use crate::state::app::AppState;
use crate::state::onboarding::Onboarding;
use crate::strings::onboarding as words;

/// The footer's height.
const HEIGHT: f32 = 56.;

/// The footer for the step `onboarding` shows.
pub(super) fn footer(
    app: &Entity<AppState>,
    entity: &Entity<Onboarding>,
    onboarding: &Onboarding,
    cx: &App,
) -> AnyElement {
    let wizard = onboarding.wizard();
    let step = wizard.step;
    let left = match step {
        Step::Welcome => ghost("skip-setup", words::SKIP, entity, |onboarding, cx| {
            onboarding.finish(false, cx);
        }),
        _ => ghost("wizard-back", words::BACK, entity, Onboarding::back),
    };
    let mut right: Vec<AnyElement> = Vec::new();
    match step {
        Step::Welcome => {
            right.push(ghost(
                "decide-later",
                words::DECIDE_LATER,
                entity,
                |onboarding, cx| {
                    onboarding.pick(None, cx);
                    onboarding.proceed(cx);
                },
            ));
            // Continue goes on with the picked start, so it shows only once
            // there is one: three ways past one choice read as a puzzle.
            if wizard.start.is_some() {
                right.push(proceed(entity, true, "", cx));
            }
        }
        Step::Harness | Step::Github | Step::Linear => {
            let live = wizard.can_continue(onboarding.report());
            if !live {
                right.push(reason(words::blocked(step), cx));
            }
            right.push(ghost("do-later", words::LATER, entity, Onboarding::defer));
            right.push(
                Button::new("check-again")
                    .outline()
                    .label(words::CHECK_AGAIN)
                    .on_click(|_, window, cx| {
                        window.dispatch_action(RecheckSetup.boxed_clone(), cx);
                    })
                    .into_any_element(),
            );
            right.push(proceed(entity, live, words::blocked(step), cx));
        }
        Step::Ready => {
            if wizard.start.is_some() {
                right.push(ghost(
                    "open-ensemblr",
                    words::OPEN_ENSEMBLR,
                    entity,
                    |onboarding, cx| {
                        onboarding.finish(false, cx);
                    },
                ));
            }
            let (entity, app) = (entity.clone(), app.clone());
            right.push(
                Button::new("perform-start")
                    .primary()
                    .label(words::perform(wizard.start))
                    .on_click(move |_, window, cx| {
                        let start = entity.update(cx, |onboarding, cx| onboarding.finish(true, cx));
                        if let Some(start) = start {
                            ready::perform(&app, start, window, cx);
                        }
                    })
                    .into_any_element(),
            );
        }
    }
    h_flex()
        .h(px(HEIGHT))
        .flex_none()
        .items_center()
        .justify_between()
        .gap_2()
        .child(left)
        .child(
            h_flex()
                .flex_1()
                .min_w_0()
                .justify_end()
                .gap_2()
                .children(right),
        )
        .into_any_element()
}

/// A ghost button that runs `then` on the wizard.
fn ghost(
    id: &'static str,
    label: &'static str,
    entity: &Entity<Onboarding>,
    then: impl Fn(&mut Onboarding, &mut gpui::Context<'_, Onboarding>) + 'static,
) -> AnyElement {
    let entity = entity.clone();
    Button::new(id)
        .ghost()
        .label(label)
        .on_click(move |_, _, cx| entity.update(cx, |onboarding, cx| then(onboarding, cx)))
        .into_any_element()
}

/// Continue: on when `live`, else off with `why` in its tooltip; the
/// footer also says `why` beside the buttons.
fn proceed(entity: &Entity<Onboarding>, live: bool, why: &'static str, cx: &App) -> AnyElement {
    let entity = entity.clone();
    let button = Button::new("wizard-continue")
        .primary_action(live, cx)
        .label(words::CONTINUE)
        .on_click(move |_, _, cx| entity.update(cx, Onboarding::proceed));
    if live {
        button.into_any_element()
    } else {
        div().child(button.tip(why)).into_any_element()
    }
}

/// Why Continue is off, in quiet text at the head of the footer's buttons.
fn reason(why: &'static str, cx: &App) -> AnyElement {
    // It wraps before it pushes a button out at the minimum window.
    div()
        .min_w_0()
        .text_right()
        .text_small()
        .text_color(ensemblr_ui::ink::meta(cx))
        .child(why)
        .into_any_element()
}
