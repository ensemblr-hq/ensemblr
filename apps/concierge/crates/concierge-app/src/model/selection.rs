//! What the Main window's content pane shows: a Task, a Project's screen,
//! an Automation's editor, or Settings.

use concierge_core::{AutomationId, ProjectId, TaskId};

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
    pub(crate) const GROUPS: [(&'static str, &'static [Self]); 4] = [
        ("App", &[Self::General, Self::Hotkeys, Self::Storage]),
        (
            "Tasks",
            &[
                Self::Defaults,
                Self::Connectors,
                Self::Ensemblr,
                Self::Skills,
                Self::Network,
            ],
        ),
        ("You", &[Self::Account]),
        ("Help", &[Self::Diagnostics, Self::About]),
    ];

    /// The section's name in the list.
    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::General => "General",
            Self::Hotkeys => "Hotkeys",
            Self::Defaults => "Defaults for new Tasks",
            Self::Account => "Account",
            Self::Connectors => "Connectors",
            Self::Ensemblr => "Ensemblr Bridge",
            Self::Skills => "Skills",
            Self::Network => "Network",
            Self::Storage => "Tasks and storage",
            Self::Diagnostics => "Diagnostics",
            Self::About => "About",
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
