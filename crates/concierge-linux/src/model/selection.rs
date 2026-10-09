//! What the Main window's content pane shows.

use concierge_core::{AutomationId, TaskId};

/// Opening something else (or nothing), or closing the Main window, held
/// back while the editor has unsaved edits and the user is asked what
/// becomes of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Switch {
    /// Opening `Selection`, or nothing.
    Open(Option<Selection>),
    /// Closing the Main window, which takes the editor with it.
    CloseWindow,
}

/// What the user opened from the sidebar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Selection {
    /// A Task, including a Run, which is a Task.
    Task(TaskId),
    /// An Automation's editor and Run history.
    Automation(AutomationId),
    /// The editor for an Automation that isn't saved yet.
    NewAutomation,
}
