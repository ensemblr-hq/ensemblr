//! What waited for the user, once it no longer waits, and the notices: a
//! permission request as one line with how it ended ("Allowed · Bash git
//! push"); Questions as one line each, the answer right after the question;
//! while either still waits, the diamond and "Waiting for you". A notice is
//! a centred line between two hairlines.

use ensemblr_core::activity::NeedsYou;
use ensemblr_core::timeline::{EntryKind, QuestionItem, SessionNotice};
use gpui::{
    AnyElement, App, Entity, FontWeight, IntoElement, ParentElement as _, Styled as _, div, px,
};
use gpui_component::{ActiveTheme as _, h_flex, v_flex};
use serde_json::Value;

use super::frame::{self, SMALL};
use super::tool;
use crate::model::chat::timeline::rows::EntryRow;
use crate::model::status::Tone;
use crate::state::chat::timeline::SessionTimeline;
use crate::strings::chat::timeline as words;
use crate::ui::status_mark;

/// A notice's height.
const NOTICE: f32 = 20.;

/// The line of a permission request.
pub(super) fn approval(
    entry: &EntryRow,
    (request, tool, input): (&str, &str, &Value),
    timeline: &Entity<SessionTimeline>,
    cx: &App,
) -> AnyElement {
    let ended = entry
        .followers
        .iter()
        .find_map(|follower| match &follower.kind {
            EntryKind::ApprovalAnswered { answer, .. } => Some(words::answered(*answer)),
            EntryKind::ApprovalWithdrawn { .. } => Some(words::WITHDRAWN),
            _ => None,
        });
    let waiting = timeline.read(cx).detail().is_none_or(|detail| {
        detail
            .approvals
            .iter()
            .any(|approval| approval.request == request)
    });
    let (_, target) = tool::describe(tool, input);
    let line = frame::line(("approval", entry.entry.seq.0), cx);
    let line = match (ended, waiting) {
        (Some(outcome), _) => line
            .child(frame::icon(gpui::assets::IconName::Shield, cx))
            .child(frame::strong(outcome, cx)),
        (None, true) => line
            .child(icon_slot(frame::needs_mark(NeedsYou::Approval, cx)))
            .child(needs(words::WAITING, cx)),
        (None, false) => line
            .child(frame::icon(gpui::assets::IconName::Shield, cx))
            .child(frame::strong(words::WITHDRAWN, cx)),
    };
    line.child(div().flex_none().child(tool.to_owned()))
        .child(frame::mono(target, cx).flex_1())
        .into_any_element()
}

/// The lines of Questions: one per Question once answered, one when they
/// were declined or still wait.
pub(super) fn questions(
    entry: &EntryRow,
    (request, questions): (&str, &[QuestionItem]),
    timeline: &Entity<SessionTimeline>,
    cx: &App,
) -> AnyElement {
    let seq = entry.entry.seq.0;
    let answered = entry
        .followers
        .iter()
        .find_map(|follower| match &follower.kind {
            EntryKind::QuestionAnswered {
                answers, declined, ..
            } => Some((answers.as_slice(), *declined)),
            _ => None,
        });
    let first = questions
        .first()
        .map(|question| question.question.clone())
        .unwrap_or_default();
    let icon = || frame::icon(gpui::assets::IconName::MessageCircleQuestionMark, cx);
    let asked = |text: String| div().min_w_0().truncate().child(text);
    match answered {
        Some((answers, false)) => v_flex()
            .w_full()
            .children(questions.iter().enumerate().map(|(index, question)| {
                let answer = answers.get(index).cloned().flatten();
                let line = frame::line(("question", seq * 64 + index as u64), cx)
                    .child(icon())
                    .child(asked(question.question.clone()));
                match answer {
                    Some(answer) => line.child(frame::strong(answer, cx).min_w_0().truncate()),
                    None => line.child(div().flex_none().italic().child(words::NO_ANSWER)),
                }
            }))
            .into_any_element(),
        Some((_, true)) => frame::line(("question", seq * 64), cx)
            .child(icon())
            .child(frame::strong(words::DECLINED, cx))
            .child(asked(first))
            .into_any_element(),
        None => {
            let waiting = timeline.read(cx).detail().is_none_or(|detail| {
                detail
                    .questions
                    .iter()
                    .any(|question| question.request == request)
            });
            let line = frame::line(("question", seq * 64), cx);
            let line = if waiting {
                line.child(icon_slot(frame::needs_mark(NeedsYou::Question, cx)))
                    .child(needs(words::WAITING_ANSWER, cx))
            } else {
                line.child(icon())
                    .child(frame::strong(words::WITHDRAWN, cx))
            };
            line.child(asked(first)).into_any_element()
        }
    }
}

/// A notice: a centred line of small secondary text between two hairlines.
pub(super) fn notice(notice: SessionNotice, cx: &App) -> AnyElement {
    centred(words::notice(notice), cx)
}

/// `text`, centred between two hairlines: a notice, a stopped turn.
pub(super) fn centred(text: &'static str, cx: &App) -> AnyElement {
    let rule = || div().flex_1().h(px(1.)).bg(cx.theme().border);
    h_flex()
        .w_full()
        .h(px(NOTICE))
        .gap_3()
        .text_size(px(SMALL))
        .text_color(cx.theme().muted_foreground)
        .child(rule())
        .child(div().flex_none().child(text))
        .child(rule())
        .into_any_element()
}

/// A 12 px mark in a line's 14 px icon slot.
fn icon_slot(mark: AnyElement) -> impl IntoElement {
    div()
        .flex_none()
        .w(px(frame::ICON))
        .flex()
        .justify_center()
        .child(mark)
}

/// Words in the needs colour: what waits for the user.
fn needs(text: &'static str, cx: &App) -> impl IntoElement {
    div()
        .flex_none()
        .font_weight(FontWeight::MEDIUM)
        .text_color(status_mark::color(Tone::Needs, cx))
        .child(text)
}
