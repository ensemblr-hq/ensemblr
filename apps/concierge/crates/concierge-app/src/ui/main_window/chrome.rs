//! The Main window's notices over the panel, the marks beside a Task in the sidebar, and the sidebar's footer.

use crate::model::shortcuts::Command;
use crate::model::status::{Connection, Notice, Remedy, Severity};
use crate::state::app::AppState;
use crate::state::shortcuts;
use crate::ui::parts::no_text_selection;
use crate::words::{tr, tr_with};
use concierge_client::TaskStatus;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::parts::SmallText as _;
use ensemblr_ui::state::Fill;
use ensemblr_ui::status_mark::{self as marks, Shape, Tone};
use ensemblr_ui::tooltip::Tipped as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Context, FontWeight, Hsla, InteractiveElement, IntoElement,
    ParentElement as _, SharedString, Styled, div, px,
};
use gpui_component::Sizable as _;
use gpui_component::button::{Button, ButtonVariants as _};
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
/// marks (ADR 0138, ADR 0129), an icon per state, so colour is never the
/// only cue, its word in a tooltip. An idle Task shows none. The Project
/// screen's Tasks carry the same.
pub(crate) fn status_mark(status: &TaskStatus, cx: &App) -> Option<AnyElement> {
    let (shape, tone, word) = look(status)?;
    let said = match status {
        TaskStatus::Elsewhere { machine, by } => SharedString::from(
            crate::ui::task_view::elsewhere_label(machine, by.as_deref()),
        ),
        _ => SharedString::from(word),
    };
    Some(
        div()
            .id(word)
            .flex_none()
            .tip(said)
            .child(marks::mark(shape, tone, cx))
            .into_any_element(),
    )
}

/// A Task's mark, its colour and the word its tooltip says (or, at work
/// on another Machine, whose name it says instead); `None` at rest.
pub(crate) fn look(status: &TaskStatus) -> Option<(Shape, Tone, &'static str)> {
    Some(match status {
        TaskStatus::Idle => return None,
        TaskStatus::Elsewhere { .. } => (Shape::Working, Tone::Idle, "elsewhere"),
        TaskStatus::Working => (Shape::Working, Tone::Ink, tr("main-window-mark-working")),
        TaskStatus::AwaitingApproval | TaskStatus::AwaitingAnswer => (
            Shape::NeedsYou,
            Tone::Needs,
            tr("main-window-mark-needs-you"),
        ),
        TaskStatus::Failed { .. } => (Shape::Failed, Tone::Failed, tr("main-window-mark-failed")),
    })
}

/// The warning or error the foot of the sidebar shows while the daemon isn't
/// there. Being connected needs no line, and connecting has its banner.
fn connection_problem(connection: &Connection, cx: &App) -> Option<(Hsla, &'static str)> {
    match connection {
        Connection::Ready | Connection::Connecting => None,
        Connection::Reconnecting => {
            Some((cx.theme().warning, tr("main-window-problem-reconnecting")))
        }
        Connection::Unreachable { .. } => {
            Some((cx.theme().danger, tr("main-window-problem-not-running")))
        }
        Connection::Unanswered { .. } => {
            Some((cx.theme().warning, tr("main-window-problem-not-responding")))
        }
        Connection::Incompatible { .. } | Connection::Failed { .. } => {
            Some((cx.theme().danger, tr("main-window-problem-cant-reach")))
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
                .when(settings_open, |button| {
                    button.bg(Fill::Selected.on_sidebar(cx))
                })
                .tip(tr_with(
                    "main-window-settings-tip",
                    &[(
                        "keys",
                        shortcuts::keys(Command::OpenSettings, cx)
                            .to_string()
                            .into(),
                    )],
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
                    .tip(tr("main-window-dismiss"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.app.update(cx, AppState::dismiss_error);
                    })),
            )
        })
}

/// Shows updater copy and actions in the same callout as the other Main window notices.
pub(super) fn update_banner(
    title: String,
    detail: Option<String>,
    attention: bool,
    action: Option<AnyElement>,
    dismiss: Button,
    cx: &App,
) -> AnyElement {
    let (color, icon) = if attention {
        (cx.theme().warning, IconName::TriangleAlert)
    } else {
        (cx.theme().muted_foreground, IconName::Info)
    };
    callout(h_flex().id("update-notice"), color)
        .flex_wrap()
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
                        .child(title),
                )
                .children(detail.map(|text| {
                    div()
                        .text_body()
                        .text_color(cx.theme().muted_foreground)
                        .child(text)
                })),
        )
        .child(
            h_flex().gap_2().children(action).child(
                dismiss
                    .icon(IconName::Close)
                    .accessibility_label(tr("main-window-dismiss"))
                    .tip(tr("main-window-dismiss")),
            ),
        )
        .into_any_element()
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
        Remedy::Reconnect => tr("main-window-remedy-try-again"),
        Remedy::CheckClaude => tr("main-window-remedy-check-again"),
        Remedy::HideHotkeyNotice => tr("main-window-remedy-got-it"),
        Remedy::RestartWhenIdle => tr("main-window-remedy-restart-when-idle"),
        Remedy::RestartNow => tr("main-window-remedy-restart-now"),
        Remedy::CancelRestart => tr("main-window-remedy-cancel"),
        Remedy::RestartService => tr("main-window-remedy-restart-service"),
    };
    Button::new(SharedString::from(format!("remedy-{index}-{button}")))
        .dense()
        .outline()
        .label(label)
        .on_click(cx.listener(move |this, _, _, cx| {
            this.app.update(cx, |app, cx| match remedy {
                Remedy::Reconnect => app.connect(cx),
                Remedy::CheckClaude => app.check_setup(cx),
                Remedy::HideHotkeyNotice => app.hide_hotkey_notice(cx),
                Remedy::RestartWhenIdle => app.restart_daemon(false, cx),
                Remedy::RestartNow => app.restart_daemon(true, cx),
                Remedy::CancelRestart => app.cancel_restart(cx),
                Remedy::RestartService => app.restart_service(cx),
            });
        }))
}

#[cfg(test)]
mod tests {
    use concierge_client::TaskStatus;
    use ensemblr_ui::status_mark::{Shape, Tone};

    use super::look;

    #[test]
    fn each_task_state_has_its_own_icon_and_an_idle_task_shows_none() {
        let failed = TaskStatus::Failed {
            message: "It broke.".to_owned(),
        };
        assert_eq!(look(&TaskStatus::Idle), None);
        assert_eq!(
            look(&TaskStatus::Working),
            Some((Shape::Working, Tone::Ink, "Working"))
        );
        for waiting in [TaskStatus::AwaitingApproval, TaskStatus::AwaitingAnswer] {
            assert_eq!(
                look(&waiting),
                Some((Shape::NeedsYou, Tone::Needs, "Needs you"))
            );
        }
        assert_eq!(look(&failed), Some((Shape::Failed, Tone::Failed, "Failed")));
    }
}
