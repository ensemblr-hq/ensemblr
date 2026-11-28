//! The tab strip's words (phase 8, Builder C): "New chat", "N more",
//! Closed tabs, the tooltip (Harness · model · level · context), rename,
//! why a working sub-agent's tab can't close, how many queued messages
//! closing a tab dropped, and each Session's notification.

use ensemblr_client::SessionSummary;
use ensemblr_core::timeline::TurnFailure;

use super::composer::level;
use crate::model::chat::composer::fullness;
use crate::strings::sidebar::harness;

/// A draft tab's label, and a Session's before it has a name.
pub(crate) const NEW_CHAT: &str = "New chat";
/// The strip's new tab button.
pub(crate) const NEW_TAB: &str = "New Chat tab";
/// A tab's close button.
pub(crate) const CLOSE: &str = "Close tab";
/// A working sub-agent's tab menu says this beside its Close row, which
/// can't be picked until the sub-agent is idle.
pub(crate) const CLOSE_WORKING: &str = "Working";
/// A tab's menu: rename.
pub(crate) const RENAME: &str = "Rename…";
/// The strip's accessible name.
pub(crate) const STRIP: &str = "Chat tabs";
/// The rename field's placeholder.
pub(crate) const RENAME_PLACEHOLDER: &str = "Tab name";
/// The Closed tabs button's tooltip.
pub(crate) const CLOSED_TABS: &str = "Closed tabs";

/// A preview tab's accessible name: its file, and whether the next file
/// takes its place.
pub(crate) fn preview(name: &str, kept: bool) -> String {
    if kept {
        name.to_owned()
    } else {
        format!("{name}, preview")
    }
}

/// A preview tab's tooltip: its file, and that the next file takes its
/// place until it is kept, which its italic name says too.
pub(crate) fn preview_tip(path: &str) -> String {
    format!("{path}\nPreview: the next file opened takes its place. Double-click to keep it.")
}

/// The overflow menu's button.
pub(crate) fn more(count: usize) -> String {
    format!("{count} more")
}

/// What a screen reader calls the "N more" button: the count, and what the
/// chats it hides carry, which its marks say with glyphs.
pub(crate) fn more_name(
    count: usize,
    hidden: Option<crate::model::activity_marks::Marks>,
) -> String {
    match hidden {
        Some(marks) => format!(
            "{}. In the chats not shown: {}",
            more(count),
            crate::strings::activity_marks::tip(marks).replace('\n', ", ")
        ),
        None => more(count),
    }
}

/// A Session's tab label.
pub(crate) fn label(summary: Option<&SessionSummary>) -> &str {
    summary
        .and_then(|summary| summary.name.as_deref())
        .filter(|name| !name.trim().is_empty())
        .unwrap_or(NEW_CHAT)
}

/// A tab's tooltip: what failed, and when a Continue at reset sends, ahead
/// of Harness · model · level · context.
pub(crate) fn tooltip(summary: &SessionSummary) -> String {
    let facts = facts_line(summary);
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
    format!("{}% context", (share * 100.).round() as u8)
}

/// An unread tab's accessible name.
pub(crate) fn unread(label: &str) -> String {
    format!("{label}, unread")
}

/// What closing a tab dropped from its queue.
pub(crate) fn dropped(count: u32) -> String {
    match count {
        1 => "The tab closed, and its queued message went with it.".to_owned(),
        count => format!("The tab closed, and its {count} queued messages went with it."),
    }
}

/// A Session's notification's body: what happened, in which Workspace.
pub(crate) fn finished(workspace: &str) -> String {
    format!("Finished in {workspace}")
}

/// A Session waiting for the user.
pub(crate) fn needs_you(workspace: &str, question: bool) -> String {
    if question {
        format!("Has a question for you in {workspace}")
    } else {
        format!("Needs your approval in {workspace}")
    }
}

/// A Session whose turn failed: the code's phrase and where.
pub(crate) fn failed(workspace: &str, failure: TurnFailure) -> String {
    format!("{} in {workspace}", super::problems::phrase(failure))
}

/// A Session whose Harness went silent during a turn: where.
pub(crate) fn not_responding(workspace: &str) -> String {
    format!("Not responding in {workspace}")
}

/// A tab's tooltip while a Continue at reset is armed: `said` and when
/// (`time`, a clock time the caller formats) it sends.
fn armed_line(said: &str, time: &str) -> String {
    format!("{said} · {}", super::problems::tooltip_continues(time))
}

pub(crate) const CLOSE_QUESTION: &str = "Close this tab?";
pub(crate) const CLOSE_ANYWAY: &str = "Close tab";

/// What closing the tab loses, under the question.
pub(crate) fn close_loss(loss: crate::model::chat::tabs::CloseLoss) -> String {
    use crate::model::chat::tabs::CloseLoss as L;
    match loss {
        L::Turn => "The agent is still working. Closing stops its Session.".to_owned(),
        L::Queued(1) => "Its queued message goes with it.".to_owned(),
        L::Queued(count) => format!("Its {count} queued messages go with it."),
        L::Text => "The message you were writing goes with it.".to_owned(),
    }
}

/// A Session branch's tab until its summary lands, and what it shows.
pub(crate) const BRANCHING: &str = "Branching…";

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
