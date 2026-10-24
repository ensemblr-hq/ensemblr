//! A chat tab's draft (phase 8, Builder C; Concierge ADR 0043): what the
//! composer holds while the user writes, kept in `AppState` per tab, so it
//! survives switching tabs and Workspaces and an approval card taking the
//! composer's place, but not a restart (phase 8 Q18). A message leaves it
//! when sent; one the daemon refuses comes back.

use ensemblr_core::message::Message;

/// One tab's draft. Builder C adds what else the composer keeps (the
/// caret, the preview toggle, the picked model for a draft tab).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Draft {
    /// The text with its attachments, and the tray.
    pub(crate) message: Message,
}
