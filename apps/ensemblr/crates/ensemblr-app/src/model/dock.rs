//! The dock as plain data (phase 9, Builder C): its tabs from a
//! Workspace's `Dock` (Setup, Run with the running or default script's
//! icon, then each Shell and Terminal agent), each tab's mark (running,
//! finished, failed, needs you, idle) and label, and the actions each
//! state offers: Set up scripts, Run setup script, Run, Open :PORT and
//! Stop (Ensemblr 0.2's UX conventions).

use ensemblr_core::terminal::TerminalId;
use serde::{Deserialize, Serialize};

/// The dock tab a Workspace had open, kept in the layout file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "tab", rename_all = "snake_case")]
pub(crate) enum DockTab {
    /// The setup script's output.
    Setup,
    /// The run scripts'.
    Run,
    /// A Shell or a Terminal agent.
    Terminal {
        /// Which.
        terminal: TerminalId,
    },
}
