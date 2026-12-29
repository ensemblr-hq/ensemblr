//! The composer's words (phase 8, Builder C): placeholders, the send key's
//! hint and Send's tooltip by follow-up behaviour, the tray, the queue's
//! strip and its held state, the popups' empty rows ("No issue tracker
//! connected"), the picker's reasons, the gauge's popover.

use ensemblr_core::ThinkingLevel;
use ensemblr_core::followup::Disposition;
use ensemblr_core::forge::Forge;
use ensemblr_lang::{Language, Msg};

use crate::model::chat::SendKey;
use crate::model::chat::composer::PullState;
use crate::model::chat::sub_agent::Kind;
use crate::strings::forge::forge_arg;
use crate::strings::{msg, tr, tr_with};

/// A queued message was already sent or taken by another window.
pub(crate) const QUEUED_GONE: Msg = msg("chat-composer-queued-gone");

/// The empty field, in a draft tab and a Session's alike, naming the pull
/// or merge requests of `forge`.
pub(crate) fn placeholder(forge: Option<Forge>) -> String {
    tr_with("chat-composer-placeholder", &[forge_arg(forge)])
}
/// The line in the box while the draft is a `!` shell command.
pub(crate) const SHELL_CUE: Msg = msg("chat-composer-shell-cue");
/// Send's tooltip while the draft is a `!` shell command.
pub(crate) const RUN_IN_DOCK: Msg = msg("chat-composer-run-in-dock");
/// Send with a `!` and no command after it.
pub(crate) const SHELL_EMPTY: Msg = msg("chat-composer-shell-empty");
/// The composer's accessible name.
pub(crate) const FIELD: Msg = msg("chat-composer-field");
/// The Send button.
pub(crate) const SEND: Msg = msg("chat-composer-send");
/// The Stop button.
pub(crate) const STOP: Msg = msg("chat-composer-stop");
/// Stop's tooltip.
pub(crate) const STOP_TOOLTIP: Msg = msg("chat-composer-stop-tooltip");
/// The attach button's tooltip.
pub(crate) const ATTACH: Msg = msg("chat-composer-attach");
/// A tray item's remove button.
pub(crate) const REMOVE: Msg = msg("chat-composer-remove");
/// An attachment chip's tooltip: what a click on it opens.
pub(crate) fn open_attachment(name: &str) -> String {
    tr_with("chat-composer-open-attachment", &[("name", name.into())])
}
/// A folder chip's tooltip: a click shows it in the file manager.
pub(crate) fn reveal_attachment(name: &str) -> String {
    tr_with("chat-composer-reveal-attachment", &[("name", name.into())])
}
/// A Linear issue's chip's tooltip: a click opens it in the Issues view.
pub(crate) fn open_in_linear(name: &str) -> String {
    tr_with("chat-composer-open-in-linear", &[("name", name.into())])
}
/// Returns the browser action for Kaneo issue `name`.
pub(crate) fn open_in_kaneo(name: &str) -> String {
    tr_with("chat-composer-open-in-kaneo", &[("name", name.into())])
}
/// Returns the tooltip of a forge issue's chip that opens `name` in the Issues
/// view.
pub(crate) fn open_in_issues(name: &str) -> String {
    tr_with("chat-composer-open-in-issues", &[("name", name.into())])
}

/// A GitHub issue's or pull request's chip's tooltip.
pub(crate) fn open_in_browser(name: &str) -> String {
    tr_with("chat-composer-open-in-browser", &[("name", name.into())])
}
/// A Session's chip's tooltip: a click brings its tab to the front.
pub(crate) fn show_chat(name: &str) -> String {
    tr_with("chat-composer-show-chat", &[("name", name.into())])
}
/// A terminal's chip's tooltip: a click shows it in the Dock.
pub(crate) fn show_terminal(name: &str) -> String {
    tr_with("chat-composer-show-terminal", &[("name", name.into())])
}
/// An attachment chip's tooltip while the daemon stores it.
pub(crate) const STILL_ATTACHING: Msg = msg("chat-composer-still-attaching");

/// The tray's count of the cards past its two rows.
pub(crate) fn more_attachments(count: usize) -> String {
    tr_with("chat-composer-more-attachments", &[("count", count.into())])
}

/// The opened tray's way back to two rows.
pub(crate) const FEWER_ATTACHMENTS: Msg = msg("chat-composer-fewer-attachments");
/// The tooltip on the problem strip's close button.
pub(crate) const DISMISS: Msg = msg("chat-composer-dismiss");
/// A token's mark while the daemon stores it.
pub(crate) const STORING: Msg = msg("chat-composer-storing");
/// The tray's name for a long paste.
pub(crate) const PASTED_TEXT: &str = "Pasted text.txt";

/// The `#` popup with neither Linear nor GitHub to ask.
pub(crate) const NO_TRACKER: Msg = msg("chat-composer-no-tracker");
/// The `#` popup when no issue or pull request matches.
pub(crate) const NO_ISSUES: Msg = msg("chat-composer-no-issues");
/// The `#` popup while the daemon looks for issues and pull requests.
pub(crate) const LISTING_ISSUES: Msg = msg("chat-composer-listing-issues");
/// A `#` row's tag for a closed issue of `forge` (GitHub's, GitLab's, or
/// neutral when it isn't known).
pub(crate) fn closed_issue_tag(forge: Option<Forge>) -> String {
    tr_with("chat-composer-issue-closed-tag", &[forge_arg(forge)])
}
/// A `#` row's tag for a Linear issue: its `organization` (`Linear` when
/// it has no name) and its state as its team names it (`In Progress`).
pub(crate) fn linear_tag(organization: Option<&str>, state: &str) -> String {
    let organization = organization.unwrap_or(tr("chat-composer-linear"));
    if state.is_empty() {
        organization.to_owned()
    } else {
        tr_with(
            "chat-composer-linear-tag",
            &[
                ("organization", organization.into()),
                ("state", state.into()),
            ],
        )
    }
}
/// A `#` row's tag for a pull request of GitHub, or a merge request when
/// `forge` is GitLab, which says its state in words as its mark does in
/// shape.
pub(crate) fn pull_request(forge: Option<Forge>, state: PullState) -> String {
    match state {
        PullState::Open => tr_with("chat-composer-pull-request", &[forge_arg(forge)]),
        PullState::Draft => tr_with("chat-composer-pull-request-draft", &[forge_arg(forge)]),
        PullState::Merged => tr_with("chat-composer-pull-request-merged", &[forge_arg(forge)]),
        PullState::Closed => tr_with("chat-composer-pull-request-closed", &[forge_arg(forge)]),
    }
}
/// An `@` row's tag for another Session: what it is in its delegation
/// tree, as its tab's icon shows, and whether its tab is closed.
pub(crate) fn chat_tag(kind: Kind, closed: bool) -> &'static str {
    match (kind, closed) {
        (Kind::Chat, false) => tr("chat-composer-tag-chat"),
        (Kind::Chat, true) => tr("chat-composer-tag-chat-closed"),
        (Kind::Manager, false) => tr("chat-composer-tag-manager"),
        (Kind::Manager, true) => tr("chat-composer-tag-manager-closed"),
        (Kind::Leaf, false) => tr("chat-composer-tag-leaf"),
        (Kind::Leaf, true) => tr("chat-composer-tag-leaf-closed"),
    }
}
/// The `/` popup when what was typed matches none.
pub(crate) const NO_COMMANDS: Msg = msg("chat-composer-no-commands");
/// The `/` popup when the agent listed none to match.
pub(crate) const NONE_LISTED: Msg = msg("chat-composer-none-listed");
/// The `/` popup while the daemon looks up the agent's commands.
pub(crate) const LISTING_COMMANDS: Msg = msg("chat-composer-listing-commands");
/// The `@` popup with nothing to list.
pub(crate) const NO_FILES: Msg = msg("chat-composer-no-files");
/// The `@` popup when the search failed.
pub(crate) const SEARCH_FAILED: Msg = msg("chat-composer-search-failed");
/// The `@` popup while the index is still being built and nothing
/// matched yet.
pub(crate) const INDEXING_NONE: Msg = msg("chat-composer-indexing-none");
/// The `@` popup while the index is still being built.
pub(crate) const INDEXING: Msg = msg("chat-composer-indexing");
/// The `@` popup past the index's cap.
pub(crate) const CAPPED: Msg = msg("chat-composer-capped");

/// Why something couldn't go to the daemon.
pub(crate) const NOT_CONNECTED: Msg = msg("chat-composer-not-connected");
/// Send while an attachment is still on its way.
pub(crate) const STILL_STORING: Msg = msg("chat-composer-still-storing");
/// A file on this computer that couldn't be read to send to another one.
pub(crate) const UNREADABLE: Msg = msg("chat-composer-unreadable");
/// A folder dropped on a chat whose Workspace is on another computer.
pub(crate) const FOLDER_REMOTE: Msg = msg("chat-composer-folder-remote");
/// A pasted picture that couldn't be kept.
pub(crate) const PICTURE_UNKEPT: Msg = msg("chat-composer-picture-unkept");
/// An attachment refused while its Workspace moves to another Environment.
pub(crate) const SWITCHING: Msg = msg("chat-composer-switching");
/// A message refused because the Workspace blocks follow-ups.
pub(crate) const BLOCKED: Msg = msg("chat-composer-blocked");
/// Retry or Edit prompt on a turn whose prompt the window no longer holds.
pub(crate) const PROMPT_GONE: Msg = msg("chat-composer-prompt-gone");
/// The Continue recovery button label.
pub(crate) const CONTINUE: Msg = msg("chat-composer-continue");

/// The queue's strip, over its messages.
pub(crate) fn queued(count: usize) -> String {
    tr_with("chat-composer-queued", &[("count", count.into())])
}
/// The strip's word on a queue a stop or a failure held.
pub(crate) const PARKED: Msg = msg("chat-composer-parked");
/// Resume.
pub(crate) const RESUME: Msg = msg("chat-composer-resume");
/// A queued message's buttons.
pub(crate) const EDIT_QUEUED: Msg = msg("chat-composer-edit-queued");
/// Send a queued message at once, out of its turn.
pub(crate) const SEND_QUEUED_NOW: Msg = msg("chat-composer-send-queued-now");
/// A queued message's grip.
pub(crate) const DRAG_QUEUED: Msg = msg("chat-composer-drag-queued");

/// The model picker's button when the tab runs on the Harness's default.
pub(crate) const DEFAULT_MODEL: Msg = msg("chat-composer-default-model");
/// The model picker's accessible name.
pub(crate) const PICK_MODEL: Msg = msg("chat-composer-pick-model");
/// The catalogue not there yet.
pub(crate) const NO_MODELS: Msg = msg("chat-composer-no-models");

/// Why another Harness's model is disabled once a Session has sent.
pub(crate) fn other_harness(model: &str) -> String {
    tr_with("chat-composer-other-harness", &[("model", model.into())])
}

/// A thinking level's name.
pub(crate) fn level(level: ThinkingLevel) -> &'static str {
    match level {
        ThinkingLevel::Low => tr("chat-composer-level-low"),
        ThinkingLevel::Medium => tr("chat-composer-level-medium"),
        ThinkingLevel::High => tr("chat-composer-level-high"),
        ThinkingLevel::Xhigh => tr("chat-composer-level-xhigh"),
        ThinkingLevel::Max => tr("chat-composer-level-max"),
    }
}

/// The send key's hint: which Enter sends, with ⌘ or Ctrl as `mac` says.
pub(crate) fn send_hint(key: SendKey, mac: bool) -> String {
    match key {
        SendKey::Enter => tr("chat-composer-send-hint-enter").to_owned(),
        SendKey::ModEnter => tr_with(
            "chat-composer-send-hint-mod-enter",
            &[("key", ensemblr_ui::keys::secondary("↵", mac).into())],
        ),
    }
}

/// What Send does now, for its tooltip: what a plain click will do.
pub(crate) fn send_does(disposition: Disposition) -> &'static str {
    match disposition {
        Disposition::Start => tr("chat-composer-send-does-start"),
        Disposition::Steer => tr("chat-composer-send-does-steer"),
        Disposition::Queue => tr("chat-composer-send-does-queue"),
        Disposition::Refuse => tr("chat-composer-send-does-refuse"),
    }
}

/// The gauge's popover title.
pub(crate) const CONTEXT: Msg = msg("chat-composer-context");
/// The gauge of a window that was never measured.
pub(crate) const NOT_MEASURED: Msg = msg("chat-composer-not-measured");

/// Tokens used of the window's, as the gauge's popover says them.
pub(crate) fn tokens(used: u64, window: u64) -> String {
    tr_with(
        "chat-composer-tokens",
        &[
            ("used", thousands(used).into()),
            ("window", thousands(window).into()),
        ],
    )
}

/// The share used, as the gauge's button shows it.
pub(crate) fn percent(percent: u8) -> String {
    tr_with("chat-composer-percent", &[("percent", percent.into())])
}

/// The share used.
pub(crate) fn percent_used(percent: u8) -> String {
    tr_with("chat-composer-percent-used", &[("percent", percent.into())])
}

/// The gauge's tooltip and accessible name.
pub(crate) fn gauge(percent: Option<u8>) -> String {
    percent.map_or_else(
        || tr("chat-composer-gauge-unmeasured").to_owned(),
        |percent| tr_with("chat-composer-gauge", &[("percent", percent.into())]),
    )
}

/// The mark the language on screen writes between groups of three digits.
pub(crate) fn group_separator() -> char {
    match ensemblr_lang::current() {
        Language::German | Language::Spanish | Language::Italian | Language::Greek => '.',
        Language::French => '\u{202f}',
        Language::Russian => '\u{a0}',
        Language::English
        | Language::Japanese
        | Language::Korean
        | Language::ChineseSimplified
        | Language::ChineseTraditional => ',',
    }
}

/// `text`, a whole number as typed or as [`thousands`] wrote it, without the
/// marks between its digit groups.
pub(crate) fn ungrouped(text: &str) -> String {
    text.replace([',', ' ', group_separator()], "")
}

/// `n` with [`group_separator`] between groups of three digits.
pub(crate) fn thousands(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (at, digit) in digits.chars().enumerate() {
        if at > 0 && (digits.len() - at).is_multiple_of(3) {
            out.push(group_separator());
        }
        out.push(digit);
    }
    out
}

/// Before an empty chat's suggested summaries of the Workspace's earlier
/// chats.
pub(crate) const EARLIER_CHATS: Msg = msg("chat-composer-earlier-chats");
/// A suggested summary's tooltip: its whole title, which the chip may cut,
/// what a click does, and how old it is.
pub(crate) fn attach_summary(title: &str, ago: &str) -> String {
    tr_with(
        "chat-composer-attach-summary",
        &[("title", title.into()), ("ago", ago.into())],
    )
}

/// Send's tooltip: what a click does, and the key hint after it.
pub(crate) fn send_tip(does: &str, hint: &str) -> String {
    tr_with(
        "chat-composer-send-tip",
        &[("does", does.into()), ("hint", hint.into())],
    )
}

/// A problem strip's `sentence` with the Harness's `reason` after it.
pub(crate) fn with_reason(sentence: &str, reason: &str) -> String {
    tr_with(
        "chat-composer-with-reason",
        &[("sentence", sentence.into()), ("reason", reason.into())],
    )
}

/// Returns the organization and `state` tag for a Kaneo issue, using its Tracker name without metadata.
pub(crate) fn kaneo_tag(organization: Option<&str>, state: &str) -> String {
    linear_tag(
        Some(organization.unwrap_or(tr("integrations-trackers-source-kaneo"))),
        state,
    )
}

#[cfg(test)]
mod tests {

    use super::{queued, tokens, ungrouped};

    #[test]
    fn numbers_read_as_people_write_them() {
        assert_eq!(tokens(92_431, 200_000), "92,431 of 200,000");
        assert_eq!(tokens(7, 1_000), "7 of 1,000");
        assert_eq!(queued(1), "1 queued message");
        assert_eq!(queued(3), "3 queued messages");
    }

    #[test]
    fn german_groups_digits_with_a_dot_and_reads_it_back() {
        let _language = ensemblr_lang::serial();
        ensemblr_lang::set(ensemblr_lang::Language::German);
        assert!(tokens(92_431, 200_000).contains("92.431"));
        assert_eq!(ungrouped("50.000"), "50000");
    }
}
