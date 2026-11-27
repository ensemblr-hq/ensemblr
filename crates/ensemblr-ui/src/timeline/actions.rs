//! What the timeline's components do when the user acts: callbacks the app
//! supplies. The components never call a client (ADR 0131); a callback the
//! app leaves out turns its control off.

use std::fmt;
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;

use gpui::{AnyElement, App, SharedString, Window};

use super::model::Id;
use crate::markdown::Resolver;

/// An action on a line.
pub type OnLine = Rc<dyn Fn(&Id, &mut Window, &mut App)>;

/// Focuses the open chat tab whose identifier a call names.
pub type FocusChatTab = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;

/// An action on one of a line's choices: an approval's answer, a recovery.
pub type OnChoice = Rc<dyn Fn(&Id, &SharedString, &mut Window, &mut App)>;

/// An action on a file a line shows.
pub type OnFile = Rc<dyn Fn(&Id, &Path, FileAction, &mut Window, &mut App)>;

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
    /// Follows a notice's link.
    pub act: Option<OnLine>,
    /// Takes a recovery: a failure's, or a refused prompt's.
    pub recover: Option<OnChoice>,
    /// Answers an approval card with one of its choices.
    pub answer: Option<OnChoice>,
    /// Acts on a file a line shows.
    pub file: Option<OnFile>,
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
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let on = |set: bool| if set { "set" } else { "-" };
        f.debug_struct("Actions")
            .field("toggle", &on(self.toggle.is_some()))
            .field("details", &on(self.details.is_some()))
            .field("copy", &on(self.copy.is_some()))
            .field("recover", &on(self.recover.is_some()))
            .field("answer", &on(self.answer.is_some()))
            .field("file", &on(self.file.is_some()))
            .field("files", &on(self.files.is_some()))
            .field("text", &on(self.text.is_some()))
            .field("slot", &on(self.slot.is_some()))
            .field("media", &on(self.media.is_some()))
            .finish_non_exhaustive()
    }
}
