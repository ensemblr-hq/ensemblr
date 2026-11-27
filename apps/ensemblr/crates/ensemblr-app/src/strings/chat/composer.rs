//! The composer's words (phase 8, Builder C): placeholders, the send key's
//! hint and Send's tooltip by follow-up behaviour, the tray, the queue's
//! strip and its held state, the popups' empty rows ("No issue tracker
//! connected"), the picker's reasons, the gauge's popover.

use ensemblr_core::ThinkingLevel;
use ensemblr_core::followup::Disposition;

use crate::model::chat::SendKey;
use crate::model::chat::composer::PullState;
use crate::model::chat::sub_agent::Kind;

/// The empty field, in a draft tab and a Session's alike.
pub(crate) const PLACEHOLDER: &str =
    "Message the agent. @ to attach a file or a chat, / for commands, ! for a shell";
/// The line in the box while the draft is a `!` shell command.
pub(crate) const SHELL_CUE: &str = "Runs in a new terminal in the Dock. The agent watches it.";
/// Send's tooltip while the draft is a `!` shell command.
pub(crate) const RUN_IN_DOCK: &str = "Run in the Dock";
/// Send with a `!` and no command after it.
pub(crate) const SHELL_EMPTY: &str = "Type a command after the !, then send.";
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
/// A tray item's remove button.
pub(crate) const REMOVE: &str = "Remove";
/// An attachment chip's tooltip: what a click on it opens.
pub(crate) fn open_attachment(name: &str) -> String {
    format!("Open {name}")
}
/// A folder chip's tooltip: a click shows it in the file manager.
pub(crate) fn reveal_attachment(name: &str) -> String {
    format!("Show {name} in the file manager")
}
/// A Linear issue's chip's tooltip: a click opens it in the Linear view.
pub(crate) fn open_in_linear(name: &str) -> String {
    format!("Open {name} in Linear")
}
/// A GitHub issue's or pull request's chip's tooltip.
pub(crate) fn open_in_browser(name: &str) -> String {
    format!("Open {name} in the browser")
}
/// A Session's chip's tooltip: a click brings its tab to the front.
pub(crate) fn show_chat(name: &str) -> String {
    format!("Go to {name}")
}
/// A terminal's chip's tooltip: a click shows it in the Dock.
pub(crate) fn show_terminal(name: &str) -> String {
    format!("Show {name} in the Dock")
}
/// An attachment chip's tooltip while the daemon stores it.
pub(crate) const STILL_ATTACHING: &str = "Opens once it's attached";

/// The tray's count of the cards past its two rows.
pub(crate) fn more_attachments(count: usize) -> String {
    format!("+{count} more")
}

/// The opened tray's way back to two rows.
pub(crate) const FEWER_ATTACHMENTS: &str = "Show fewer";
/// The tooltip on the problem strip's close button.
pub(crate) const DISMISS: &str = "Dismiss";
/// A token's mark while the daemon stores it.
pub(crate) const STORING: &str = "Attaching…";
/// The tray's name for a long paste.
pub(crate) const PASTED_TEXT: &str = "Pasted text.txt";

/// The `#` popup with neither Linear nor GitHub to ask.
pub(crate) const NO_TRACKER: &str = "No issue tracker connected";
/// The `#` popup when no issue or pull request matches.
pub(crate) const NO_ISSUES: &str = "No issues or pull requests match";
/// The `#` popup while the daemon looks for issues and pull requests.
pub(crate) const LISTING_ISSUES: &str = "Looking for issues and pull requests…";
/// A `#` row's tag for a GitHub issue, and whether it is closed.
pub(crate) const fn github_tag(closed: bool) -> &'static str {
    if closed {
        "Closed GitHub issue"
    } else {
        "GitHub"
    }
}
/// A `#` row's tag for a Linear issue: its `organization` (`Linear` when
/// it has no name) and its state as its team names it (`In Progress`).
pub(crate) fn linear_tag(organization: Option<&str>, state: &str) -> String {
    let organization = organization.unwrap_or("Linear");
    if state.is_empty() {
        organization.to_owned()
    } else {
        format!("{organization} · {state}")
    }
}
/// A `#` row's tag for a pull request, which says its state in words as
/// its mark does in shape.
pub(crate) const fn pull_request(state: PullState) -> &'static str {
    match state {
        PullState::Open => "Pull request",
        PullState::Draft => "Draft pull request",
        PullState::Merged => "Merged pull request",
        PullState::Closed => "Closed pull request",
    }
}
/// An `@` row's tag for another Session: what it is in its delegation
/// tree, as its tab's icon shows, and whether its tab is closed.
pub(crate) const fn chat_tag(kind: Kind, closed: bool) -> &'static str {
    match (kind, closed) {
        (Kind::Chat, false) => "Chat",
        (Kind::Chat, true) => "Closed chat",
        (Kind::Manager, false) => "Manager",
        (Kind::Manager, true) => "Closed Manager",
        (Kind::Leaf, false) => "Leaf",
        (Kind::Leaf, true) => "Closed Leaf",
    }
}
/// The `/` popup when what was typed matches none.
pub(crate) const NO_COMMANDS: &str = "No slash commands match";
/// The `/` popup when the agent listed none to match.
pub(crate) const NONE_LISTED: &str = "This agent hasn't listed any slash commands";
/// The `/` popup while the daemon looks up the agent's commands.
pub(crate) const LISTING_COMMANDS: &str = "Looking for slash commands…";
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
/// A file on this computer that couldn't be read to send to another one.
pub(crate) const UNREADABLE: &str = "Couldn't read that file to send it.";
/// A folder dropped on a chat whose Workspace is on another computer.
pub(crate) const FOLDER_REMOTE: &str = "A folder on this computer can't go to a Workspace on another one. Attach files, or pick a folder on that computer.";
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
/// Send a queued message at once, out of its turn.
pub(crate) const SEND_QUEUED_NOW: &str = "Send now";
/// A queued message's grip.
pub(crate) const DRAG_QUEUED: &str = "Drag to reorder";

/// The model picker's button when the tab runs on the Harness's default.
pub(crate) const DEFAULT_MODEL: &str = "Default model";
/// The model picker's accessible name.
pub(crate) const PICK_MODEL: &str = "Choose model";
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

/// The send key's hint: which Enter sends, with ⌘ or Ctrl as `mac` says.
pub(crate) fn send_hint(key: SendKey, mac: bool) -> String {
    match key {
        SendKey::Enter => "↵ send · ⇧↵ new line".to_owned(),
        SendKey::ModEnter => format!(
            "{} send · ↵ new line",
            ensemblr_ui::keys::secondary("↵", mac)
        ),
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

/// The share used, as the gauge's button shows it.
pub(crate) fn percent(percent: u8) -> String {
    format!("{percent}%")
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

/// Formats `n` with comma separators between groups of three digits.
pub(crate) fn thousands(n: u64) -> String {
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

/// Before an empty chat's suggested summaries of the Workspace's earlier
/// chats.
pub(crate) const EARLIER_CHATS: &str = "Earlier chats";
/// A suggested summary's tooltip: its whole title, which the chip may cut,
/// what a click does, and how old it is.
pub(crate) fn attach_summary(title: &str, ago: &str) -> String {
    format!("Attach the summary of “{title}”, saved {ago}")
}

#[cfg(test)]
mod tests {
    use super::{queued, tokens};

    #[test]
    fn numbers_read_as_people_write_them() {
        assert_eq!(tokens(92_431, 200_000), "92,431 of 200,000");
        assert_eq!(tokens(7, 1_000), "7 of 1,000");
        assert_eq!(queued(1), "1 queued message");
        assert_eq!(queued(3), "3 queued messages");
    }
}
