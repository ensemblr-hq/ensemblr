//! The chat tabs' words (phase 8): each module is one part's (the phase 8
//! contracts): `timeline` (B) the rows, the cards and every failure's and
//! notice's sentence; `composer` (C) the composer, attachments and the
//! queue; `tabs` (C) the strip and the notifications; `sub_agent` a
//! sub-agent's tab, which has no composer. Here: the chat tab
//! commands' labels and what an attachment failure says.

pub(crate) mod activity;
pub(crate) mod composer;
pub(crate) mod pictures;
pub(crate) mod problems;
pub(crate) mod status;
pub(crate) mod sub_agent;
pub(crate) mod tabs;
pub(crate) mod timeline;

use ensemblr_client::AttachmentProblem;

use crate::command::chat::ChatTabCommand;

/// What a chat tab command is called in every menu.
pub(crate) fn label(id: ChatTabCommand) -> &'static str {
    match id {
        ChatTabCommand::NewTab => "New Chat Tab",
        ChatTabCommand::CloseTab => "Close Tab",
        ChatTabCommand::ReopenClosedTab => "Reopen Closed Tab",
        ChatTabCommand::NextTab => "Next Tab",
        ChatTabCommand::PreviousTab => "Previous Tab",
        ChatTabCommand::GoToTab(index) => go_to(index),
        ChatTabCommand::GoToLastTab => "Go to Last Tab",
        ChatTabCommand::Send => "Send",
        ChatTabCommand::SendNow => "Send Now",
        ChatTabCommand::Queue => "Queue Follow-up",
        ChatTabCommand::Stop => "Stop",
        _ => view_label(id),
    }
}

/// The label of a command on what the open tab shows. [`label`] answers
/// the rest; a test holds that every command has one.
const fn view_label(id: ChatTabCommand) -> &'static str {
    match id {
        ChatTabCommand::CollapseToolCalls => "Collapse or Expand Tool Calls",
        ChatTabCommand::FocusComposer => "Focus Composer",
        ChatTabCommand::JumpToLatest => "Jump to Latest",
        ChatTabCommand::PreviousPrompt => "Previous Prompt",
        ChatTabCommand::NextPrompt => "Next Prompt",
        ChatTabCommand::AttachFile => "Attach File…",
        ChatTabCommand::ToggleModelPicker => "Choose Model",
        ChatTabCommand::CycleThinking => "Next Thinking Level",
        _ => "",
    }
}

/// ⌘1–⌘8's labels.
const fn go_to(index: u8) -> &'static str {
    match index {
        1 => "Go to Tab 1",
        2 => "Go to Tab 2",
        3 => "Go to Tab 3",
        4 => "Go to Tab 4",
        5 => "Go to Tab 5",
        6 => "Go to Tab 6",
        7 => "Go to Tab 7",
        _ => "Go to Tab 8",
    }
}

/// What an attachment the daemon couldn't store says, in the composer's
/// error strip.
pub(crate) fn attachment(problem: &AttachmentProblem) -> String {
    match problem {
        AttachmentProblem::Unreadable { path } => {
            format!("{} can't be read.", path.display())
        }
        AttachmentProblem::TooLarge { cap, .. } => format!(
            "That's too large to attach: {} MB at most.",
            cap / (1024 * 1024)
        ),
        // Phase 11: the composer offers Link Directory… beside it.
        AttachmentProblem::FolderOutsideWorkspace { path } => format!(
            "{} is outside this Workspace. Link it to let the agent read it.",
            path.display()
        ),
    }
}
