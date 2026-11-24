//! A chat tab's draft (phase 8, Builder C; Concierge ADR 0043): what the
//! composer holds while the user writes, kept in `AppState` per tab, so it
//! survives switching tabs and Workspaces and an approval card taking the
//! composer's place, but not a restart (phase 8 Q18). A message leaves it
//! when sent; one the daemon refuses comes back.

use std::path::PathBuf;

use ensemblr_core::message::Message;
use ensemblr_core::modes::SessionModes;
use ensemblr_core::{ThinkingLevel, WorktreeId};

/// One tab's draft.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Draft {
    /// The text with its attachments, and the tray.
    pub(crate) message: Message,
    /// Where the caret was, a byte offset into the text.
    pub(crate) cursor: usize,
    /// A draft tab's model, picked before its first message opens the
    /// Session (`None`: the Harness's default).
    pub(crate) model: Option<String>,
    /// A draft tab's thinking level (`None`: the model's default).
    pub(crate) thinking: Option<ThinkingLevel>,
    /// A draft tab's Plan Mode and AFK, which its first message opens the
    /// Session with (phase 11).
    pub(crate) modes: SessionModes,
    /// A draft tab's linked directories, which its first message opens
    /// the Session with (phase 11).
    pub(crate) linked: Vec<PathBuf>,
    /// The Child worktree a draft tab's Session opens in (phase 21); `None`
    /// is the root worktree.
    pub(crate) worktree: Option<WorktreeId>,
}
