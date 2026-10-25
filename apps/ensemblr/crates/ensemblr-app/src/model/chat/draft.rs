//! A chat tab's draft (phase 8, Builder C; Concierge ADR 0043): what the
//! composer holds while the user writes, kept in `AppState` per tab, so it
//! survives switching tabs and Workspaces and an approval card taking the
//! composer's place, but not a restart (phase 8 Q18). A message leaves it
//! when sent; one the daemon refuses comes back.

use ensemblr_core::ThinkingLevel;
use ensemblr_core::message::Message;

/// One tab's draft.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Draft {
    /// The text with its attachments, and the tray.
    pub(crate) message: Message,
    /// Where the caret was, a byte offset into the text.
    pub(crate) cursor: usize,
    /// The draft shows as Markdown rather than in the field.
    pub(crate) preview: bool,
    /// A draft tab's model, picked before its first message opens the
    /// Session (`None`: the Harness's default).
    pub(crate) model: Option<String>,
    /// A draft tab's thinking level (`None`: the model's default).
    pub(crate) thinking: Option<ThinkingLevel>,
}
