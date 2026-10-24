//! The sidebar's foot, 40 px and no rule (Concierge's): the health mark
//! and one phrase naming the worst problem, which opens a popover with the
//! daemon and each Harness, then the keyboard shortcuts (the design
//! language, §3.5).

use std::rc::Rc;

use gpui::{
    Action, Anchor, AnyElement, App, Context, IntoElement, ParentElement as _, Styled as _, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::popover::Popover;
use gpui_component::{ActiveTheme as _, Icon, Sizable as _, h_flex, v_flex};

use super::Sidebar;
use super::nav::chord_of;
use crate::command::{CommandId, ShowShortcuts};
use crate::model::health::{self, Line, Phrase, Tone};
use crate::model::status;
use crate::state::app::AppState;
use crate::strings::sidebar as words;
use crate::ui::status_mark::{color, status_mark};

/// The footer's height (Concierge's `FOOTER_HEIGHT`).
const HEIGHT: f32 = 40.;

/// The popover's width.
const POPOVER_WIDTH: f32 = 260.;

/// The footer.
pub(super) fn footer(
    sidebar: &Sidebar,
    app: &AppState,
    cx: &Context<'_, Sidebar>,
) -> impl IntoElement {
    let harnesses = app.store().harnesses();
    let phrase = health::worst(app.connection(), harnesses);
    let lines: Rc<Vec<(Line, Phrase)>> = Rc::new(health::lines(app.connection(), harnesses));
    let trigger = Button::new("health").ghost().small().child(
        h_flex()
            .gap_2()
            .child(mark(health::tone(phrase), cx))
            .child(div().truncate().child(words::health(phrase))),
    );
    let popover = Popover::new("health-popover")
        .anchor(Anchor::BottomLeft)
        .open(sidebar.health_open)
        .on_open_change(cx.listener(|this, open: &bool, _, cx| this.set_health_open(*open, cx)))
        .trigger(trigger)
        .content(move |_, _, cx| panel(&lines, cx));
    let shortcuts = Button::new("shortcuts")
        .ghost()
        .small()
        .icon(Icon::new(gpui::assets::IconName::Keyboard))
        .tooltip(chord_of(CommandId::ShowShortcuts).map_or_else(
            || words::SHORTCUTS.to_owned(),
            |keys| format!("{} ({keys})", words::SHORTCUTS),
        ))
        .on_click(|_, window, cx| window.dispatch_action(ShowShortcuts.boxed_clone(), cx));
    h_flex()
        .h(px(HEIGHT))
        .flex_none()
        .gap_1()
        .px_1p5()
        .justify_between()
        .text_sm()
        .text_color(cx.theme().sidebar_foreground)
        .child(div().min_w_0().child(popover))
        .child(shortcuts)
}

/// The health mark: a dot when all is well, the working mark while
/// something is under way, the idle ring for a Harness that isn't
/// installed, the failed triangle for a problem.
fn mark(tone: Tone, cx: &App) -> AnyElement {
    match tone {
        Tone::Fine => div()
            .flex_none()
            .size(px(12.))
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .size(px(6.))
                    .rounded_full()
                    .bg(color(status::Tone::Finished, cx)),
            )
            .into_any_element(),
        Tone::Busy => status_mark(ensemblr_core::activity::Mark::Working, cx).into_any_element(),
        Tone::Absent => status_mark(ensemblr_core::activity::Mark::Idle, cx).into_any_element(),
        Tone::Problem => status_mark(
            ensemblr_core::activity::Mark::Failed {
                failure: ensemblr_core::timeline::TurnFailure::Other,
            },
            cx,
        )
        .into_any_element(),
    }
}

/// The popover: the daemon, then each Harness, each with its state.
fn panel(lines: &[(Line, Phrase)], cx: &App) -> AnyElement {
    v_flex()
        .w(px(POPOVER_WIDTH))
        .gap_1()
        .children(lines.iter().map(|(line, phrase)| {
            h_flex()
                .h(px(26.))
                .gap_2()
                .text_sm()
                .child(mark(health::tone(*phrase), cx))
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
                        .text_size(px(12.))
                        .text_color(cx.theme().muted_foreground)
                        .child(words::line_state(*phrase)),
                )
        }))
        .into_any_element()
}
