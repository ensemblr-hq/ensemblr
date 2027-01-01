//! What the timeline's components do when the user acts: callbacks the app
//! supplies. The components never call a client (ADR 0131); a callback the
//! app leaves out turns its control off.

use std::fmt;
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;

use gpui::{AnyElement, App, SharedString, Window};

use super::model::{CallState, Id, ToolCall, ToolKind};
use crate::markdown::Resolver;

/// An action on a line.
pub type OnLine = Rc<dyn Fn(&Id, &mut Window, &mut App)>;

/// Focuses the open chat tab whose identifier a call names.
pub type FocusChatTab = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;

/// An action on one of a line's choices: an approval's answer, a recovery.
pub type OnChoice = Rc<dyn Fn(&Id, &SharedString, &mut Window, &mut App)>;

/// Whether an outgoing recovery choice or notice action is paused.
pub type RecoveryPaused = Rc<dyn Fn(&Id, Option<&str>, &App) -> bool>;

/// An action on a file a line shows.
pub type OnFile = Rc<dyn Fn(&Id, &Path, FileAction, &mut Window, &mut App)>;

/// Opens the file a tool call names in a tab of the app's own, showing it
/// as [`TabShown`] asks.
pub type OpenTab = Rc<dyn Fn(&Id, &Path, TabShown, &mut Window, &mut App)>;

/// What a tool call's file opens to in a tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabShown {
    /// What a finished edit or write changed: the file's diff while the
    /// worktree has a change to it, else the file as it is.
    Change {
        /// The first line to reveal if the file opens instead.
        line: Option<u32>,
    },
    /// The file as it is now: a read's, an image read's picture, or the
    /// file of a call that changed nothing (still running, waiting for the
    /// user, failed, refused or stopped).
    File {
        /// The first line to reveal in the file.
        line: Option<u32>,
    },
}

impl TabShown {
    /// What the file of `call` opens to: its change for an edit or a write
    /// that finished, else the file.
    ///
    /// # Remarks
    /// A call that hasn't finished made no change of its own, so its diff
    /// would show earlier edits as if they were this one.
    #[must_use]
    pub fn of(call: &ToolCall) -> Self {
        let changed =
            matches!(call.kind, ToolKind::Edit | ToolKind::Write) && call.state == CallState::Done;
        if changed {
            Self::Change { line: None }
        } else {
            Self::File { line: call.line }
        }
    }
}

/// Shows all of a turn's files, or folds them to their first row again.
pub type OnFiles = Rc<dyn Fn(&Id, FilesPress, &mut Window, &mut App)>;

/// Where the user pressed to show all of a turn's files, or fold them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilesPress {
    /// Their heading, which stays where it is either way.
    Heading,
    /// The control under them, which a fold pulls up: the app keeps it on
    /// screen.
    End,
}

/// Draws a line's text: the app may keep its own state for it, such as a
/// selection that spans messages.
pub type DrawText = Rc<dyn Fn(&Id, TextPart, &SharedString, &mut App) -> AnyElement>;

/// Draws what the app puts in a slot.
pub type DrawSlot = Rc<dyn Fn(&Id, &mut App) -> AnyElement>;

/// Wraps an element that shows a file.
pub type WrapFile = Rc<dyn Fn(&Id, &Path, FilePlace, AnyElement, &mut App) -> AnyElement>;

/// What a press on a file asks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileAction {
    /// Open it, as its app would.
    Open,
    /// Open or fold a text file's first lines.
    Lines,
    /// Show an opened Markdown file as its source, or formatted again.
    Source,
}

/// Where a file shows, for the app's wrapper.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilePlace {
    /// A tool call that read, wrote or edited it.
    Call,
    /// A tile among a turn's changes that opens on a click.
    Tile,
    /// A tile that can't be opened now: gone, or somewhere else.
    ClosedTile,
    /// A prompt's attachment.
    Attachment,
    /// The picture an opened image read shows, given the path it was drawn
    /// from rather than the agent's.
    Picture,
}

/// Which part of a line a text is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextPart {
    /// A prompt's words, verbatim.
    Prompt,
    /// An answer's Markdown.
    Answer,
    /// An answer still being written.
    Streaming,
    /// What a command printed.
    Printed,
    /// A sub-agent's report.
    Report,
    /// A thinking block's text.
    Thinking,
}

/// The callbacks the app supplies.
#[derive(Clone, Default)]
pub struct Actions {
    /// Opens or folds a line: a tool call, thinking, a work line, a
    /// sub-agent, the task list, a long prompt, an approval's Details.
    pub toggle: Option<OnLine>,
    /// Focuses the chat tab linked in a call.
    pub focus_chat_tab: Option<FocusChatTab>,
    /// Opens or folds an opened image read's raw Details.
    pub details: Option<OnLine>,
    /// Copies an answer as its Markdown.
    pub copy: Option<OnLine>,
    /// Copies an answer as plain text.
    pub copy_plain: Option<OnLine>,
    /// Branches the chat from a prompt.
    pub branch: Option<OnLine>,
    /// Restores a checkpoint.
    pub restore: Option<OnLine>,
    /// Stops a running sub-agent whose card says it can be stopped.
    pub stop: Option<OnLine>,
    /// Moves the command of a running call that offers it to the background.
    pub to_background: Option<OnLine>,
    /// Follows a notice's link.
    pub act: Option<OnLine>,
    /// Takes a recovery: a failure's, or a refused prompt's.
    pub recover: Option<OnChoice>,
    /// Pauses a recovery button. A notice's action has no choice id.
    pub recovery_paused: Option<RecoveryPaused>,
    /// Answers an approval card with one of its choices.
    pub answer: Option<OnChoice>,
    /// Acts on a file a line shows.
    pub file: Option<OnFile>,
    /// Opens the file a read, write or edit names in a tab: under the
    /// technical tool line its path is a link, and an image read's
    /// picture opens there too. Without it the path is plain text and the
    /// picture opens through `media`, in the system's viewer.
    pub open_tab: Option<OpenTab>,
    /// Shows all of a turn's files, or folds them to their first row;
    /// without it they all show.
    pub files: Option<OnFiles>,
    /// Wraps an element that shows a file, such as with the app's menu.
    pub wrap_file: Option<WrapFile>,
    /// Draws a line's text; without it the text is a plain `TextView`.
    pub text: Option<DrawText>,
    /// Draws an [`super::Entry::Slot`].
    pub slot: Option<DrawSlot>,
    /// Says what an answer's pictures show as and opens them; without it
    /// each shows its placeholder (ADR 0132).
    pub media: Option<Arc<dyn Resolver>>,
}

impl fmt::Debug for Actions {
    /// Writes each action as `set` or `-`, since a closure has no `Debug`.
    ///
    /// `f` is the formatter; returns its result.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let on = |set: bool| if set { "set" } else { "-" };
        f.debug_struct("Actions")
            .field("toggle", &on(self.toggle.is_some()))
            .field("details", &on(self.details.is_some()))
            .field("copy", &on(self.copy.is_some()))
            .field("stop", &on(self.stop.is_some()))
            .field("to_background", &on(self.to_background.is_some()))
            .field("recover", &on(self.recover.is_some()))
            .field("answer", &on(self.answer.is_some()))
            .field("file", &on(self.file.is_some()))
            .field("files", &on(self.files.is_some()))
            .field("open_tab", &on(self.open_tab.is_some()))
            .field("text", &on(self.text.is_some()))
            .field("slot", &on(self.slot.is_some()))
            .field("media", &on(self.media.is_some()))
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use super::TabShown;
    use crate::timeline::model::{CallState, ToolCall, ToolKind};

    /// A call of `kind` in `state`, with nothing else known.
    fn call(kind: ToolKind, state: CallState) -> ToolCall {
        ToolCall {
            state,
            ..ToolCall::new(kind, "Edit")
        }
    }

    /// Checks that a ranged Read reveals the first line of its file.
    #[test]
    fn a_ranged_read_opens_its_file_at_its_first_line() {
        let read = ToolCall {
            line: Some(40),
            ..call(ToolKind::Read, CallState::Done)
        };
        assert_eq!(TabShown::of(&read), TabShown::File { line: Some(40) });
    }

    /// Checks that only completed writes and edits open their changes.
    #[test]
    fn only_a_finished_edit_or_write_opens_its_change() {
        assert_eq!(
            TabShown::of(&call(ToolKind::Edit, CallState::Done)),
            TabShown::Change { line: None }
        );
        assert_eq!(
            TabShown::of(&call(ToolKind::Write, CallState::Done)),
            TabShown::Change { line: None }
        );
        assert_eq!(
            TabShown::of(&call(ToolKind::Read, CallState::Done)),
            TabShown::File { line: None }
        );
        for state in [
            CallState::Running,
            CallState::AwaitingApproval,
            CallState::Stopped,
            CallState::Refused,
        ] {
            assert_eq!(
                TabShown::of(&call(ToolKind::Edit, state)),
                TabShown::File { line: None }
            );
        }
    }
}
