//! The composer's words (phase 8, Builder C): placeholders, the send key's
//! hint and Send's tooltip by follow-up behaviour, the tray, the queue's
//! strip and its held state, the popups' empty rows ("No issue tracker
//! connected"), the picker's reasons, the gauge's popover.

use ensemblr_core::ThinkingLevel;
use ensemblr_core::followup::Disposition;

use crate::model::chat::SendKey;

/// The empty field of a Session's tab.
pub(crate) const PLACEHOLDER: &str = "Message the agent. @ to attach a file, / for commands";
/// The empty field of a draft tab: its first message starts the chat.
pub(crate) const PLACEHOLDER_NEW: &str = "Start a chat. @ to attach a file";
/// The composer's accessible name.
pub(crate) const FIELD: &str = "Message";
/// The Send button.
pub(crate) const SEND: &str = "Send";
/// The Stop button.
pub(crate) const STOP: &str = "Stop";
/// Stop's tooltip.
pub(crate) const STOP_TOOLTIP: &str = "Stop the turn";
/// The attach button's tooltip.
pub(crate) const ATTACH: &str = "Attach files";
/// The preview toggle's tooltip, off and on.
pub(crate) const PREVIEW: &str = "Preview as Markdown";
/// The preview toggle's label.
pub(crate) const PREVIEW_LABEL: &str = "Preview";
/// The preview toggle's tooltip while it shows the preview.
pub(crate) const PREVIEW_OFF: &str = "Back to editing";
/// The preview of an empty draft.
pub(crate) const PREVIEW_EMPTY: &str = "Nothing to preview yet.";
/// A tray item's remove button.
pub(crate) const REMOVE: &str = "Remove";
/// The tooltip on the problem strip's close button.
pub(crate) const DISMISS: &str = "Dismiss";
/// A token's mark while the daemon stores it.
pub(crate) const STORING: &str = "Attaching…";
/// The name a pasted picture is attached under, before its extension.
pub(crate) const PASTED_PICTURE: &str = "Pasted image";
/// The tray's name for a long paste.
pub(crate) const PASTED_TEXT: &str = "Pasted text.txt";

/// The `#` popup until phase 14 connects a tracker (phase 8 Q11).
pub(crate) const NO_TRACKER: &str = "No issue tracker connected";
/// The `#` popup with Linear connected: `#` mentions don't search it yet.
pub(crate) const NO_ISSUE_MENTIONS: &str =
    "Issues can't be mentioned with # yet. Start a Workspace from one with Create from…";
/// The `/` popup when what was typed matches none.
pub(crate) const NO_COMMANDS: &str = "No slash commands match";
/// The `/` popup when the agent listed none to match.
pub(crate) const NONE_LISTED: &str = "This agent hasn't listed any slash commands";
/// The `@` popup with nothing to list.
pub(crate) const NO_FILES: &str = "No files match";
/// The `@` popup when the search failed.
pub(crate) const SEARCH_FAILED: &str = "Couldn't search the files";
/// The `@` popup while the index is still being built and nothing
/// matched yet.
pub(crate) const INDEXING_NONE: &str = "Indexing the files: none match yet";
/// The `@` popup while the index is still being built.
pub(crate) const INDEXING: &str = "Still indexing: more files may match";
/// The `@` popup past the index's cap.
pub(crate) const CAPPED: &str = "Only part of this worktree is indexed";

/// Why something couldn't go to the daemon.
pub(crate) const NOT_CONNECTED: &str = "Not connected to the daemon, so nothing was sent.";
/// Send while an attachment is still on its way.
pub(crate) const STILL_STORING: &str = "Wait for the attachments to finish, then send.";
/// A pasted picture that couldn't be kept.
pub(crate) const PICTURE_UNKEPT: &str = "Couldn't keep the pasted picture.";
/// A message refused because the Workspace blocks follow-ups.
pub(crate) const BLOCKED: &str =
    "A turn is running and follow-ups wait for it to end. Send again then, or use Send now.";
/// Retry or Edit prompt on a turn whose prompt the window no longer holds.
pub(crate) const PROMPT_GONE: &str =
    "That turn's prompt isn't loaded. Scroll up to it and try again.";
/// The message Continue sends after a rate limit or a billing stop.
pub(crate) const CONTINUE: &str = "Continue";

/// The queue's strip, over its messages.
pub(crate) fn queued(count: usize) -> String {
    match count {
        1 => "1 queued message".to_owned(),
        count => format!("{count} queued messages"),
    }
}
/// The strip's word on a queue a stop or a failure held.
pub(crate) const PARKED: &str = "Held: the turn stopped. Resume sends them in order.";
/// Resume.
pub(crate) const RESUME: &str = "Resume";
/// A queued message's buttons.
pub(crate) const EDIT_QUEUED: &str = "Edit";
/// Move a queued message up.
pub(crate) const EARLIER: &str = "Move up";
/// Move a queued message down.
pub(crate) const LATER: &str = "Move down";

/// The model picker's button when the tab runs on the Harness's default.
pub(crate) const DEFAULT_MODEL: &str = "Default model";
/// The model picker's accessible name.
pub(crate) const PICK_MODEL: &str = "Choose model";
/// The thinking submenu's default row.
pub(crate) const DEFAULT_LEVEL: &str = "Default";
/// The thinking submenu's title.
pub(crate) const THINKING: &str = "Thinking";
/// The catalogue not there yet.
pub(crate) const NO_MODELS: &str = "Models load once the daemon answers";

/// Why another Harness's model is disabled once a Session has sent.
pub(crate) fn other_harness(model: &str) -> String {
    format!("Start a new chat to use {model}")
}

/// A thinking level's name.
pub(crate) const fn level(level: ThinkingLevel) -> &'static str {
    match level {
        ThinkingLevel::Low => "Low",
        ThinkingLevel::Medium => "Medium",
        ThinkingLevel::High => "High",
        ThinkingLevel::Xhigh => "Extra high",
        ThinkingLevel::Max => "Max",
    }
}

/// The send key's hint, under an empty field: which Enter sends.
pub(crate) const fn send_hint(key: SendKey) -> &'static str {
    match key {
        SendKey::Enter => "↵ send · ⇧↵ new line",
        SendKey::ModEnter => {
            if cfg!(target_os = "macos") {
                "⌘↵ send · ↵ new line"
            } else {
                "Ctrl+↵ send · ↵ new line"
            }
        }
    }
}

/// What Send does now, for its tooltip: what a plain click will do.
pub(crate) const fn send_does(disposition: Disposition) -> &'static str {
    match disposition {
        Disposition::Start => "Send",
        Disposition::Steer => "Send into the running turn. Queue with ⌥↵",
        Disposition::Queue => "Queue for after this turn. Send now with ⌘⇧↵",
        Disposition::Refuse => "Follow-ups wait for the turn to end. Send now with ⌘⇧↵",
    }
}

/// The gauge's popover title.
pub(crate) const CONTEXT: &str = "Context window";
/// The gauge of a window that was never measured.
pub(crate) const NOT_MEASURED: &str = "Not measured yet";

/// Tokens used of the window's, as the gauge's popover says them.
pub(crate) fn tokens(used: u64, window: u64) -> String {
    format!("{} of {}", thousands(used), thousands(window))
}

/// The share used.
pub(crate) fn percent_used(percent: u8) -> String {
    format!("{percent}% used")
}

/// The gauge's tooltip and accessible name.
pub(crate) fn gauge(percent: Option<u8>) -> String {
    percent.map_or_else(
        || format!("{CONTEXT}: {NOT_MEASURED}"),
        |percent| format!("{CONTEXT}: {percent}% used"),
    )
}

/// How much of a plan window is used, or a dash when the Harness doesn't
/// say.
pub(crate) fn plan_percent(percent: Option<u8>) -> String {
    percent.map_or_else(|| "\u{2014}".to_owned(), |percent| format!("{percent}%"))
}

/// The plan windows' heading.
pub(crate) const PLAN: &str = "Plan usage";

/// What the Session's turns cost so far.
#[expect(
    clippy::cast_precision_loss,
    reason = "a cost in millionths of a dollar is far below 2^52"
)]
pub(crate) fn cost(micros: u64) -> String {
    format!("${:.2} so far", micros as f64 / 1e6)
}

/// `n` with thin thousands separators: `128,000`.
fn thousands(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (at, digit) in digits.chars().enumerate() {
        if at > 0 && (digits.len() - at).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{cost, queued, tokens};

    #[test]
    fn numbers_read_as_people_write_them() {
        assert_eq!(tokens(92_431, 200_000), "92,431 of 200,000");
        assert_eq!(tokens(7, 1_000), "7 of 1,000");
        assert_eq!(cost(1_240_000), "$1.24 so far");
        assert_eq!(queued(1), "1 queued message");
        assert_eq!(queued(3), "3 queued messages");
    }
}
