//! What the Task's header and footer hold besides its title: the status mark and the Machine at work.

use concierge_client::TaskStatus;
use ensemblr_ui::parts::SmallText as _;
use ensemblr_ui::status_mark::{self as marks, Shape, Tone};
use gpui::{
    AnyElement, App, InteractiveElement as _, IntoElement, ParentElement as _, Styled as _, div,
};
use gpui_component::tag::Tag;
use gpui_component::{ActiveTheme as _, Sizable as _, h_flex};

use super::SHOWN_TOOL_TEXT;
use crate::words::{tr, tr_with};

/// What the title bar says about the Task after its name. Idle says
/// nothing and Working is a small orange spinner, a still dot when the
/// desktop asks for reduced motion.
pub(crate) fn status_mark(status: &TaskStatus, cx: &App) -> Option<AnyElement> {
    // The shared mark, then what it means in words, in its colour.
    let said = |shape, tone, text: &'static str, color| {
        h_flex()
            .flex_none()
            .gap_2()
            .child(marks::mark(shape, tone, cx))
            .child(div().text_small().text_color(color).child(text))
            .into_any_element()
    };
    let attention = ensemblr_ui::theme::hues(cx).attention_text;
    Some(match status {
        TaskStatus::Idle => return None,
        TaskStatus::Working => working_mark(cx),
        TaskStatus::AwaitingApproval => said(
            Shape::NeedsYou,
            Tone::Needs,
            tr("main-window-mark-needs-you"),
            attention,
        ),
        TaskStatus::AwaitingAnswer => said(
            Shape::NeedsYou,
            Tone::Needs,
            tr("main-window-mark-needs-your-answer"),
            attention,
        ),
        TaskStatus::Failed { .. } => said(
            Shape::Failed,
            Tone::Failed,
            tr("main-window-mark-failed"),
            cx.theme().danger,
        ),
        TaskStatus::Elsewhere { machine, by } => elsewhere_mark(machine, by.as_deref(), cx),
    })
}

/// Another Machine is at work on the Task: a quiet spinner, not the brand's
/// orange that says Claude works here, and the Machine's name. This Machine
/// holds the user's messages until it is done (ADR 0077).
pub(super) fn elsewhere_mark(machine: &str, by: Option<&str>, cx: &App) -> AnyElement {
    h_flex()
        .id("elsewhere-mark")
        .debug_selector(|| "elsewhere-mark".to_owned())
        .flex_none()
        .gap_2()
        .child(marks::mark(Shape::Working, Tone::Idle, cx))
        .child(
            Tag::secondary()
                .outline()
                .xsmall()
                .text_small()
                .rounded_full()
                .child(elsewhere_label(machine, by)),
        )
        .into_any_element()
}

/// What the Task says while another Machine is at work on it: whose message
/// it works on, when that is another Account's.
pub(crate) fn elsewhere_label(machine: &str, by: Option<&str>) -> String {
    match by {
        Some(by) => tr_with(
            "main-window-elsewhere-working-on",
            &[("by", by.into()), ("machine", machine.into())],
        ),
        None => tr_with(
            "main-window-elsewhere-at-work",
            &[("machine", machine.into())],
        ),
    }
}

/// The agent is at work: the working mark, whose arc GPUI holds still when
/// the desktop asks for reduced motion.
pub(super) fn working_mark(cx: &App) -> AnyElement {
    div()
        .id("working-mark")
        .flex_none()
        .child(marks::mark(Shape::Working, Tone::Ink, cx))
        .debug_selector(|| "working-spinner".to_owned())
        .into_any_element()
}

/// `text`, cut at [`SHOWN_TOOL_TEXT`] characters with a note saying so.
pub(super) fn shortened(text: &str) -> String {
    let mut chars = text.chars();
    let shown: String = chars.by_ref().take(SHOWN_TOOL_TEXT).collect();
    match chars.count() {
        0 => shown,
        left => format!(
            "{shown}\n{}",
            tr_with("main-window-more-characters", &[("count", left.into())])
        ),
    }
}
