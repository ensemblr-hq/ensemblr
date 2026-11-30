//! What the Main window's content pane shows: a Task, a Project's screen,
//! an Automation's editor, or Settings.

use concierge_core::{AutomationId, ProjectId, TaskId};
use ensemblr_lang::Msg;

use crate::words::{msg, tr};

/// Opening something else (or nothing), or closing the Main window, held
/// back while the editor has unsaved edits and the user is asked what
/// becomes of them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Switch {
    /// Opening `Selection`, or nothing.
    Open(Option<Selection>),
    /// Closing the Main window, which takes the editor with it.
    CloseWindow,
    /// Quitting the app after handling the editor's changes.
    Quit,
    /// Restarting to install the version the user saw in this window.
    Restart(String, gpui::AnyWindowHandle),
}

/// What the user opened from the sidebar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Selection {
    /// A Task, including a Run, which is a Task.
    Task(TaskId),
    /// A Project's screen: its Tasks, Outputs, Folders, Automations and
    /// Instructions.
    Project(ProjectId),
    /// An Automation's editor and Run history.
    Automation(AutomationId),
    /// The editor for an Automation that isn't saved yet, starting in the
    /// Project it was started from, if any.
    NewAutomation(Option<ProjectId>),
    /// Settings, open on one of its sections.
    Settings(SettingsSection),
}

/// One of Settings' sections, in the order its list shows them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum SettingsSection {
    /// Whether the app opens at login.
    #[default]
    General,
    /// The global shortcuts, the send key and the in-app shortcuts.
    Hotkeys,
    /// What new Tasks start with.
    Defaults,
    /// This Machine's Account on a Sync server.
    Account,
    /// Every MCP server Claude Code loads, and what Tasks may do with each.
    Connectors,
    /// The Ensemblr Bridge: Ensemblr's state, its default for every Task
    /// and where its messages go. Shown only where Ensemblr is installed.
    Ensemblr,
    /// Concierge Skills, which every agent gets, beside each agent's own.
    Skills,
    /// The hosts a sandbox may reach below Home access.
    Network,
    /// The Tasks, which can be deleted several at once, and what Concierge
    /// and its Tasks keep on disk, deleted Tasks included (ADR 0101).
    Storage,
    /// The state Concierge, Claude Code and this machine are in.
    Diagnostics,
    /// The version, the build and who made it.
    About,
}

impl SettingsSection {
    /// Every section, in the list's order: [`Self::GROUPS`] one after the
    /// other.
    pub(crate) const ALL: [Self; 11] = [
        Self::General,
        Self::Hotkeys,
        Self::Storage,
        Self::Defaults,
        Self::Connectors,
        Self::Ensemblr,
        Self::Skills,
        Self::Network,
        Self::Account,
        Self::Diagnostics,
        Self::About,
    ];

    /// The list's groups, each under its heading: the app itself, what new
    /// Tasks start with and may reach, the user's Account, and help.
    pub(crate) const GROUPS: [(Msg, &'static [Self]); 4] = [
        (
            msg("main-window-group-app"),
            &[Self::General, Self::Hotkeys, Self::Storage],
        ),
        (
            msg("main-window-group-tasks"),
            &[
                Self::Defaults,
                Self::Connectors,
                Self::Ensemblr,
                Self::Skills,
                Self::Network,
            ],
        ),
        (msg("main-window-group-you"), &[Self::Account]),
        (
            msg("main-window-group-help"),
            &[Self::Diagnostics, Self::About],
        ),
    ];

    /// The section's name in the list.
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::General => tr("main-window-section-general"),
            Self::Hotkeys => tr("main-window-section-hotkeys"),
            Self::Defaults => tr("main-window-section-defaults"),
            Self::Account => tr("main-window-section-account"),
            Self::Connectors => tr("main-window-section-connectors"),
            Self::Ensemblr => tr("main-window-section-ensemblr"),
            Self::Skills => tr("main-window-section-skills"),
            Self::Network => tr("main-window-section-network"),
            Self::Storage => tr("main-window-section-storage"),
            Self::Diagnostics => tr("main-window-section-diagnostics"),
            Self::About => tr("main-window-section-about"),
        }
    }

    /// A name for the section's element ids.
    pub(crate) const fn id(self) -> &'static str {
        match self {
            Self::General => "settings-general",
            Self::Hotkeys => "settings-hotkeys",
            Self::Defaults => "settings-defaults",
            Self::Account => "settings-account",
            Self::Connectors => "settings-connectors",
            Self::Ensemblr => "settings-ensemblr",
            Self::Skills => "settings-skills",
            Self::Network => "settings-network",
            Self::Storage => "settings-storage",
            Self::Diagnostics => "settings-diagnostics",
            Self::About => "settings-about",
        }
    }
}

#[cfg(test)]
mod settings_tests {
    use super::SettingsSection;

    #[test]
    fn the_groups_hold_every_section_once_in_the_lists_order() {
        let grouped: Vec<SettingsSection> = SettingsSection::GROUPS
            .iter()
            .flat_map(|(_, sections)| sections.iter().copied())
            .collect();
        assert_eq!(grouped, SettingsSection::ALL);
    }
}
