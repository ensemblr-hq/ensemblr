//! What the Task's header and footer hold besides its title: the status mark and the Machine at work.

use crate::state::motion;
use crate::ui::parts::{brand, brand_text};
use concierge_client::TaskStatus;
use gpui::{
    AnyElement, App, InteractiveElement as _, IntoElement, ParentElement as _, Styled as _, div, px,
};
use gpui_component::spinner::Spinner;
use gpui_component::tag::Tag;
use gpui_component::{ActiveTheme as _, Sizable as _, h_flex};

use super::{SHOWN_TOOL_TEXT, WORKING_DOT};

/// What the title bar says about the Task after its name. Idle says
/// nothing and Working is a small orange spinner, a still dot when the
/// desktop asks for reduced motion.
pub(crate) fn status_mark(status: &TaskStatus, cx: &App) -> Option<AnyElement> {
    let accent = brand();
    let needs = |text: &'static str| {
        Tag::custom(accent.opacity(0.14), brand_text(cx), accent.opacity(0.4)).child(text)
    };
    let tag = match status {
        TaskStatus::Idle => return None,
        TaskStatus::Working => return Some(working_mark(motion::reduced(cx))),
        TaskStatus::AwaitingApproval => needs("Needs you"),
        TaskStatus::AwaitingAnswer => needs("Needs your answer"),
        TaskStatus::Failed { .. } => Tag::danger().outline().child("Failed"),
        TaskStatus::Elsewhere { machine, by } => {
            return Some(elsewhere_mark(machine, by.as_deref(), cx));
        }
    };
    Some(tag.xsmall().rounded_full().into_any_element())
}

/// Another Machine is at work on the Task: a quiet spinner, not the brand's
/// orange that says Claude works here, and the Machine's name. This Machine
/// holds the user's messages until it is done (ADR 0077).
pub(super) fn elsewhere_mark(machine: &str, by: Option<&str>, cx: &App) -> AnyElement {
    h_flex()
        .id("elsewhere-mark")
        .debug_selector(|| "elsewhere-mark".to_owned())
        .flex_none()
        .gap_1p5()
        .child(Spinner::new().xsmall().color(cx.theme().muted_foreground))
        .child(
            Tag::secondary()
                .outline()
                .xsmall()
                .rounded_full()
                .child(elsewhere_label(machine, by)),
        )
        .into_any_element()
}

/// What the Task says while another Machine is at work on it: whose message
/// it works on, when that is another Account's.
pub(crate) fn elsewhere_label(machine: &str, by: Option<&str>) -> String {
    match by {
        Some(by) => format!("Working on {by}'s message on {machine}"),
        None => format!("At work on {machine}"),
    }
}

/// Claude is at work: the brand's orange spinner, or a dot that holds still.
pub(super) fn working_mark(reduced_motion: bool) -> AnyElement {
    let mark = div().id("working-mark").flex_none();
    if reduced_motion {
        mark.size(px(WORKING_DOT))
            .rounded_full()
            .bg(brand())
            .debug_selector(|| "working-dot".to_owned())
            .into_any_element()
    } else {
        mark.child(Spinner::new().xsmall().color(brand()))
            .debug_selector(|| "working-spinner".to_owned())
            .into_any_element()
    }
}

/// `text`, cut at [`SHOWN_TOOL_TEXT`] characters with a note saying so.
pub(super) fn shortened(text: &str) -> String {
    let mut chars = text.chars();
    let shown: String = chars.by_ref().take(SHOWN_TOOL_TEXT).collect();
    match chars.count() {
        0 => shown,
        left => format!("{shown}\n… {left} more characters"),
    }
}
