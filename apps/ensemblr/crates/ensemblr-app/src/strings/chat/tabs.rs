//! The tab strip's words (phase 8, Builder C): "New chat", "N more",
//! Closed tabs, the tooltip (Harness · model · level · context), rename,
//! why a working sub-agent's tab can't close, how many queued messages
//! closing a tab dropped, and each Session's notification.

use ensemblr_client::SessionSummary;
use ensemblr_core::timeline::TurnFailure;

use ensemblr_lang::Msg;

use super::composer::level;
use crate::model::chat::composer::fullness;
use crate::strings::sidebar::harness;
use crate::strings::{msg, tr, tr_with};

/// A draft tab's label, and a Session's before it has a name.
pub(crate) const NEW_CHAT: Msg = msg("chat-tabs-new-chat");
/// The strip's new tab button.
pub(crate) const NEW_TAB: Msg = msg("chat-tabs-new-tab");
/// A tab's close button.
pub(crate) const CLOSE: Msg = msg("chat-tabs-close");
/// A working sub-agent's tab menu says this beside its Close row, which
/// can't be picked until the sub-agent is idle.
pub(crate) const CLOSE_WORKING: Msg = msg("chat-tabs-close-working");
/// A tab's menu: rename.
pub(crate) const RENAME: Msg = msg("chat-tabs-rename");
/// The strip's accessible name.
pub(crate) const STRIP: Msg = msg("chat-tabs-strip");
/// The rename field's placeholder.
pub(crate) const RENAME_PLACEHOLDER: Msg = msg("chat-tabs-rename-placeholder");
/// The Closed tabs button's tooltip.
pub(crate) const CLOSED_TABS: Msg = msg("chat-tabs-closed-tabs");

/// A preview tab's accessible name: its file, and whether the next file
/// takes its place.
pub(crate) fn preview(name: &str, kept: bool) -> String {
    if kept {
        name.to_owned()
    } else {
        tr_with("chat-tabs-preview", &[("name", name.into())])
    }
}

/// A preview tab's tooltip: its file, and that the next file takes its
/// place until it is kept, which its italic name says too.
pub(crate) fn preview_tip(path: &str) -> String {
    tr_with("chat-tabs-preview-tip", &[("path", path.into())])
}

/// The overflow menu's button.
pub(crate) fn more(count: usize) -> String {
    tr_with("chat-tabs-more", &[("count", count.into())])
}

/// What a screen reader calls the "N more" button: the count, and what the
/// chats it hides carry, which its marks say with glyphs.
pub(crate) fn more_name(
    count: usize,
    hidden: Option<crate::model::activity_marks::Marks>,
) -> String {
    match hidden {
        Some(marks) => tr_with(
            "chat-tabs-more-name",
            &[
                ("more", more(count).into()),
                (
                    "marks",
                    crate::strings::activity_marks::tip(marks)
                        .replace('\n', ", ")
                        .into(),
                ),
            ],
        ),
        None => more(count),
    }
}

/// A Session's tab label.
pub(crate) fn label(summary: Option<&SessionSummary>) -> &str {
    summary
        .and_then(|summary| summary.name.as_deref())
        .filter(|name| !name.trim().is_empty())
        .unwrap_or(NEW_CHAT.get())
}

/// A tab's tooltip: what failed, and when a Continue at reset sends, ahead
/// of Harness · model · level · context; a root an automation started
/// says so first among the facts.
///
/// # Arguments
///
/// * `summary` - The Session the tab shows.
///
/// # Returns
///
/// The tooltip's lines, joined by newlines.
pub(crate) fn tooltip(summary: &SessionSummary) -> String {
    let facts = crate::model::automations::started_by(summary).map_or_else(
        || facts_line(summary),
        |started| format!("{started}\n{}", facts_line(summary)),
    );
    let Some(said) = crate::model::chat::tabs::said(summary) else {
        return facts;
    };
    let said = summary.continue_at.map_or_else(
        || said.to_owned(),
        |armed| {
            armed_line(
                said,
                &ensemblr_ui::clock::time_of_day(armed.at.unsigned_abs()),
            )
        },
    );
    format!("{said}\n{facts}")
}

/// Harness · model · level · context.
fn facts_line(summary: &SessionSummary) -> String {
    let mut parts = vec![harness(summary.harness).to_owned()];
    parts.extend(summary.model.clone());
    parts.extend(summary.thinking.map(|thinking| level(thinking).to_owned()));
    if let Some(usage) = summary.context {
        parts.push(context(fullness(usage)));
    }
    parts.join(" · ")
}

/// A share of the context window, for the tooltip.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a share from 0 to 1, as a whole percent"
)]
fn context(share: f64) -> String {
    tr_with(
        "chat-tabs-context",
        &[("percent", ((share * 100.).round() as u8).into())],
    )
}

/// An unread tab's accessible name.
pub(crate) fn unread(label: &str) -> String {
    tr_with("chat-tabs-unread", &[("label", label.into())])
}

/// What closing a tab dropped from its queue.
pub(crate) fn dropped(count: u32) -> String {
    tr_with("chat-tabs-dropped", &[("count", count.into())])
}

/// A Session's notification's body: what happened, in which Workspace.
pub(crate) fn finished(workspace: &str) -> String {
    tr_with("chat-tabs-finished", &[("workspace", workspace.into())])
}

/// A Session waiting for the user.
pub(crate) fn needs_you(workspace: &str, question: bool) -> String {
    if question {
        tr_with("chat-tabs-question", &[("workspace", workspace.into())])
    } else {
        tr_with("chat-tabs-approval", &[("workspace", workspace.into())])
    }
}

/// A Session whose turn failed: the code's phrase and where.
pub(crate) fn failed(workspace: &str, failure: TurnFailure) -> String {
    tr_with(
        "chat-tabs-failed",
        &[
            ("phrase", super::problems::phrase(failure).into()),
            ("workspace", workspace.into()),
        ],
    )
}

/// A Session whose Harness went silent during a turn: where.
pub(crate) fn not_responding(workspace: &str) -> String {
    tr_with(
        "chat-tabs-not-responding",
        &[("workspace", workspace.into())],
    )
}

/// A tab's tooltip while a Continue at reset is armed: `said` and when
/// (`time`, a clock time the caller formats) it sends.
fn armed_line(said: &str, time: &str) -> String {
    tr_with(
        "chat-tabs-armed-line",
        &[
            ("said", said.into()),
            ("continues", super::problems::tooltip_continues(time).into()),
        ],
    )
}

pub(crate) const CLOSE_QUESTION: Msg = msg("chat-tabs-close-question");
pub(crate) const CLOSE_ANYWAY: Msg = msg("chat-tabs-close-anyway");

/// What closing the tab loses, under the question.
pub(crate) fn close_loss(loss: crate::model::chat::tabs::CloseLoss) -> String {
    use crate::model::chat::tabs::CloseLoss as L;
    match loss {
        L::Turn => tr("chat-tabs-loss-turn").to_owned(),
        L::Queued(count) => tr_with("chat-tabs-loss-queued", &[("count", count.into())]),
        L::Text => tr("chat-tabs-loss-text").to_owned(),
    }
}

/// A Session branch's tab until its summary lands, and what it shows.
pub(crate) const BRANCHING: Msg = msg("chat-tabs-branching");

#[cfg(test)]
mod tests {
    use ensemblr_client::{ContextUsage, SessionState, SessionSummary};
    use ensemblr_core::{HarnessId, SessionId, ThinkingLevel, WorkspaceId};

    use super::{dropped, label, tooltip};

    #[test]
    fn a_tab_says_its_harness_model_level_and_context() {
        let mut summary = SessionSummary::new(
            SessionId::from_uuid(uuid::Uuid::from_u128(1)),
            WorkspaceId::from_uuid(uuid::Uuid::from_u128(2)),
            HarnessId::Codex,
            Some("gpt-5.2".to_owned()),
            SessionState::Idle,
        );
        assert_eq!(label(Some(&summary)), "New chat");
        summary.thinking = Some(ThinkingLevel::High);
        summary.context = Some(ContextUsage {
            used: 42_000,
            window: 100_000,
        });
        assert_eq!(tooltip(&summary), "Codex · gpt-5.2 · High · 42% context");
        summary.name = Some("Fix the dock".to_owned());
        assert_eq!(label(Some(&summary)), "Fix the dock");
        assert_eq!(
            dropped(2),
            "The tab closed, and its 2 queued messages went with it."
        );
    }
}
