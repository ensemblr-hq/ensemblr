//! The chat tabs' words (phase 8): each module is one part's (the phase 8
//! contracts): `timeline` (B) the rows, the cards and every failure's and
//! notice's sentence; `composer` (C) the composer, attachments and the
//! queue; `tabs` (C) the strip and the notifications; `sub_agent` a
//! sub-agent's tab, which has no composer. Here: the chat tab
//! commands' labels and what an attachment failure says.

pub(crate) mod activity;
pub(crate) mod composer;
pub(crate) mod file_menu;
pub(crate) mod pictures;
pub(crate) mod problems;
pub(crate) mod question_heads;
pub(crate) mod status;
pub(crate) mod sub_agent;
pub(crate) mod tabs;
pub(crate) mod timeline;

use ensemblr_client::AttachmentProblem;

use crate::command::chat::ChatTabCommand;
use crate::strings::{tr, tr_with};

/// What a chat tab command is called in every menu.
pub(crate) fn label(id: ChatTabCommand) -> &'static str {
    match id {
        ChatTabCommand::NewTab => tr("chat-new-tab"),
        ChatTabCommand::CloseTab => tr("chat-close-tab"),
        ChatTabCommand::ReopenClosedTab => tr("chat-reopen-closed-tab"),
        ChatTabCommand::NextTab => tr("chat-next-tab"),
        ChatTabCommand::PreviousTab => tr("chat-previous-tab"),
        ChatTabCommand::GoToTab(index) => go_to(index),
        ChatTabCommand::GoToLastTab => tr("chat-go-to-last-tab"),
        ChatTabCommand::Send => tr("chat-send"),
        ChatTabCommand::SendNow => tr("chat-send-now"),
        ChatTabCommand::Queue => tr("chat-queue"),
        ChatTabCommand::Stop => tr("chat-stop"),
        _ => view_label(id),
    }
}

/// The label of a command on what the open tab shows. [`label`] answers
/// the rest; a test holds that every command has one.
fn view_label(id: ChatTabCommand) -> &'static str {
    match id {
        ChatTabCommand::CollapseToolCalls => tr("chat-collapse-tool-calls"),
        ChatTabCommand::FocusComposer => tr("chat-focus-composer"),
        ChatTabCommand::JumpToLatest => tr("chat-jump-to-latest"),
        ChatTabCommand::PreviousPrompt => tr("chat-previous-prompt"),
        ChatTabCommand::NextPrompt => tr("chat-next-prompt"),
        ChatTabCommand::AttachFile => tr("chat-attach-file"),
        ChatTabCommand::ToggleModelPicker => tr("chat-toggle-model-picker"),
        ChatTabCommand::CycleThinking => tr("chat-cycle-thinking"),
        _ => "",
    }
}

/// ⌘1–⌘8's labels.
fn go_to(index: u8) -> &'static str {
    match index {
        1 => tr("chat-go-to-tab-1"),
        2 => tr("chat-go-to-tab-2"),
        3 => tr("chat-go-to-tab-3"),
        4 => tr("chat-go-to-tab-4"),
        5 => tr("chat-go-to-tab-5"),
        6 => tr("chat-go-to-tab-6"),
        7 => tr("chat-go-to-tab-7"),
        _ => tr("chat-go-to-tab-8"),
    }
}

/// What an attachment the daemon couldn't store says, in the composer's
/// error strip.
pub(crate) fn attachment(problem: &AttachmentProblem) -> String {
    match problem {
        AttachmentProblem::Unreadable { path } => tr_with(
            "chat-attachment-unreadable",
            &[("path", path.display().to_string().into())],
        ),
        AttachmentProblem::TooLarge { cap, .. } => tr_with(
            "chat-attachment-too-large",
            &[("megabytes", (cap / (1024 * 1024)).into())],
        ),
        AttachmentProblem::FolderOutsideWorkspace { path } => tr_with(
            "chat-attachment-outside-workspace",
            &[("path", path.display().to_string().into())],
        ),
    }
}
