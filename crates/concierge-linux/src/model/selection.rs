//! What the Main window's content pane shows.

use concierge_core::{AutomationId, TaskId};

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
