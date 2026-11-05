//! The Main window's notices over the panel, the marks beside a Task in the sidebar, and the sidebar's footer.

use crate::model::shortcuts::Command;
use crate::model::status::{Connection, Notice, Remedy, Severity};
use crate::state::app::AppState;
use crate::state::shortcuts;
use crate::ui::parts::no_text_selection;
use concierge_client::TaskStatus;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::parts::SmallText as _;
use ensemblr_ui::status_mark::{self as marks, Shape, Tone};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Context, FontWeight, Hsla, InteractiveElement, IntoElement,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled, div, px,
};
use gpui_component::Sizable as _;
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::tooltip::Tooltip;
use gpui_component::{ActiveTheme as _, Icon, IconName, h_flex, v_flex};

use super::{FOOTER_HEIGHT, MainWindow, PANEL_INSET, PANEL_RADIUS};

/// A notice in the chrome over the panel, tinted with `color`.
pub(super) fn callout<E: Styled + InteractiveElement>(element: E, color: Hsla) -> E {
    no_text_selection(element)
        .gap_3()
        .mx(px(PANEL_INSET))
        .mb(px(PANEL_INSET))
        .px_3()
        .py_2()
        .rounded(px(PANEL_RADIUS))
        .bg(color.opacity(0.1))
        .border_1()
        .border_color(color.opacity(0.28))
}

/// What the sidebar shows next to a Task that isn't at rest: the shared
/// marks (ADR 0119, ADR 0129), a shape per state, so colour is never the
/// only cue. The Project screen's Tasks carry the same.
pub(crate) fn status_mark(status: &TaskStatus, cx: &App) -> Option<AnyElement> {
    let drawn = |shape, tone| marks::mark(shape, tone, cx).into_any_element();
    match status {
        TaskStatus::Idle => None,
        TaskStatus::Elsewhere { machine, by } => {
            let said = SharedString::from(crate::ui::task_view::elsewhere_label(
                machine,
                by.as_deref(),
            ));
            Some(
                div()
                    .id("elsewhere")
                    .flex_none()
                    .tooltip(move |window, cx| Tooltip::new(said.clone()).build(window, cx))
                    .child(drawn(Shape::Working, Tone::Idle))
                    .into_any_element(),
            )
        }
        TaskStatus::Working => Some(drawn(Shape::Working, Tone::Ink)),
        // The two states that need the user say so in words too, as the
        // title bar does; routine work keeps the mark alone.
        TaskStatus::AwaitingApproval | TaskStatus::AwaitingAnswer => {
            Some(worded(Shape::Diamond, Tone::Needs, "Needs you", cx))
        }
        TaskStatus::Failed { .. } => Some(worded(Shape::Triangle, Tone::Failed, "Failed", cx)),
    }
}

/// `shape` in `tone`, then `word` small in the tone's colour.
fn worded(shape: Shape, tone: Tone, word: &'static str, cx: &App) -> AnyElement {
    h_flex()
        .flex_none()
        .gap_1()
        .text_small()
        .text_color(marks::tone_color(tone, cx))
        .child(marks::mark(shape, tone, cx))
        .child(word)
        .into_any_element()
}

/// The warning or error the foot of the sidebar shows while the daemon isn't
/// there. Being connected needs no line, and connecting has its banner.
fn connection_problem(connection: &Connection, cx: &App) -> Option<(Hsla, &'static str)> {
    match connection {
        Connection::Ready | Connection::Connecting => None,
        Connection::Reconnecting => Some((cx.theme().warning, "Reconnecting…")),
        Connection::Unreachable { .. } => Some((cx.theme().danger, "Concierge isn't running")),
        Connection::Unanswered { .. } => Some((cx.theme().warning, "Concierge isn't responding")),
        Connection::Incompatible { .. } | Connection::Failed { .. } => {
            Some((cx.theme().danger, "Can't reach Concierge"))
        }
    }
}

/// The foot of the sidebar: the button that opens Settings, lit while
/// Settings is open, and a connection problem beside it when there is one.
pub(super) fn sidebar_footer(
    connection: &Connection,
    settings_open: bool,
    cx: &Context<'_, MainWindow>,
) -> impl IntoElement {
    let problem = connection_problem(connection, cx);
    h_flex()
        .h(px(FOOTER_HEIGHT))
        .flex_none()
        .gap_2()
        .px_2()
        .text_small()
        .text_color(cx.theme().muted_foreground)
        .child(
            Button::new("open-settings")
                .dense()
                .ghost()
                .icon(IconName::Settings)
                .when(settings_open, |button| button.bg(cx.theme().sidebar_accent))
                .tooltip(format!(
                    "Settings ({})",
                    shortcuts::keys(Command::OpenSettings, cx)
                ))
                .on_click(cx.listener(|this, _, window, cx| this.open_settings(window, cx))),
        )
        .when_some(problem, |footer, (color, text)| {
            footer
                .child(div().size(px(6.)).flex_none().rounded_full().bg(color))
                .child(div().flex_1().min_w_0().truncate().child(text))
        })
}

pub(super) fn notice_banner(
    index: usize,
    notice: Notice,
    dismissable: bool,
    cx: &Context<'_, MainWindow>,
) -> impl IntoElement {
    let (color, icon) = match notice.severity {
        Severity::Info => (cx.theme().muted_foreground, IconName::Info),
        Severity::Warning => (cx.theme().warning, IconName::TriangleAlert),
        Severity::Error => (cx.theme().danger, IconName::CircleAlert),
    };
    callout(h_flex().id(("notice", index)), color)
        .child(Icon::new(icon).small().text_color(color))
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap_1()
                .child(
                    div()
                        .text_body()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(notice.title),
                )
                .children(notice.detail.map(|detail| {
                    div()
                        .text_body()
                        .text_color(cx.theme().muted_foreground)
                        .child(detail)
                })),
        )
        .children(
            [notice.remedy, notice.also]
                .into_iter()
                .flatten()
                .enumerate()
                .map(|(button, remedy)| remedy_button(index, button, remedy, cx)),
        )
        .when(dismissable, |banner| {
            banner.child(
                Button::new(SharedString::from(format!("dismiss-{index}")))
                    .dense()
                    .ghost()
                    .icon(IconName::Close)
                    .tooltip("Dismiss")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.app.update(cx, AppState::dismiss_error);
                    })),
            )
        })
}

/// The button for one of a notice's remedies. `button` tells a notice's two
/// apart.
fn remedy_button(
    index: usize,
    button: usize,
    remedy: Remedy,
    cx: &Context<'_, MainWindow>,
) -> impl IntoElement {
    let label = match remedy {
        Remedy::Reconnect => "Try again",
        Remedy::CheckClaude => "Check again",
        Remedy::HideHotkeyNotice => "Got it",
        Remedy::RestartWhenIdle => "Restart when idle",
        Remedy::RestartNow => "Restart now",
        Remedy::CancelRestart => "Cancel",
        Remedy::RestartService => "Restart service",
    };
    Button::new(SharedString::from(format!("remedy-{index}-{button}")))
        .dense()
        .outline()
        .label(label)
        .on_click(cx.listener(move |this, _, _, cx| {
            this.app.update(cx, |app, cx| match remedy {
                Remedy::Reconnect => app.connect(cx),
                Remedy::CheckClaude => app.check_claude(cx),
                Remedy::HideHotkeyNotice => app.hide_hotkey_notice(cx),
                Remedy::RestartWhenIdle => app.restart_daemon(false, cx),
                Remedy::RestartNow => app.restart_daemon(true, cx),
                Remedy::CancelRestart => app.cancel_restart(cx),
                Remedy::RestartService => app.restart_service(cx),
            });
        }))
}
