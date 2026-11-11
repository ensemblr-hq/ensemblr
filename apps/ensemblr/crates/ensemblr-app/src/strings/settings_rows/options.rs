//! Each choice's name, by setting and its value in `config.json`, and
//! the line under it where it needs one.

use ensemblr_core::config::spec::SettingId as S;

/// Each choice's name, by setting and value.
const OPTIONS: &[(S, &str, &str)] = &[
    (S::Language, "system", "Match system"),
    (S::Theme, "system", "System"),
    (S::IncreaseContrast, "system", "System"),
    (S::ReduceMotion, "system", "System"),
    (S::SendShortcut, "enter", "Return"),
    (S::FollowUpBehavior, "steer", "Steer at the next step"),
    (S::FollowUpBehavior, "queue", "Queue until the turn ends"),
    (
        S::FollowUpBehavior,
        "block",
        "Disable sending during the turn",
    ),
    (S::Language, "en", "English"),
    (S::Language, "ru", "Russian"),
    (S::Language, "el", "Greek"),
    (S::ToolCallCollapse, "collapsed", "Collapsed"),
    (S::ToolCallCollapse, "expanded", "Expanded"),
    (S::DelegationInitiative, "automatic", "On their own"),
    (S::DelegationInitiative, "on-request", "When asked"),
    (S::ClaudeSubagentMode, "ensemblr", "As Ensemblr Chat tabs"),
    (S::ClaudeSubagentMode, "native", "As Claude Code's own"),
    (
        S::BranchPrefixSource,
        "github-username",
        "Your GitHub username",
    ),
    (S::BranchPrefixSource, "custom", "Custom"),
    (S::BranchPrefixSource, "none", "None"),
    (S::Theme, "light", "Light"),
    (S::Theme, "dark", "Dark"),
    (S::AccessibleColors, "default", "Default"),
    (S::MarkdownStyle, "default", "Default"),
    (S::AccessibleColors, "protanopia", "Protanopia"),
    (S::AccessibleColors, "deuteranopia", "Deuteranopia"),
    (S::AccessibleColors, "tritanopia", "Tritanopia"),
    (S::IncreaseContrast, "on", "On"),
    (S::ReduceMotion, "on", "On"),
    (S::IncreaseContrast, "off", "Off"),
    (S::ReduceMotion, "off", "Off"),
    (S::CodeTheme, "catppuccin-mocha", "Catppuccin"),
    (S::CodeTheme, "catppuccin-latte", "Catppuccin"),
    (S::CodeTheme, "github-dark", "GitHub"),
    (S::CodeTheme, "github-light", "GitHub"),
    (S::CodeTheme, "one-dark-pro", "One Dark Pro"),
    (S::CodeTheme, "solarized-dark", "Solarized"),
    (S::MarkdownStyle, "compact", "Compact"),
    (S::MarkdownStyle, "prose", "Prose"),
    // The glossary's names, as Repository → Security and the composer say
    // them.
    (S::PermissionMode, "workspace-trusted", "Workspace trusted"),
    (S::PermissionMode, "approval-required", "Approval required"),
    (S::PermissionMode, "read-only", "Read only"),
];

/// A choice's name, by the setting and its value in `config.json`.
pub(crate) fn option(id: S, value: &str) -> &'static str {
    if (id, value) == (S::SendShortcut, "mod+enter") {
        return if cfg!(target_os = "macos") {
            "Command-Return"
        } else {
            "Ctrl+Return"
        };
    }
    OPTIONS
        .iter()
        .find(|(setting, choice, _)| *setting == id && *choice == value)
        .map_or("", |(_, _, name)| name)
}

/// The lines under the choices that need one.
const OPTION_LINES: &[(S, &str, &str)] = &[
    (S::BranchPrefixSource, "github-username", "you/fix-login"),
    (S::BranchPrefixSource, "custom", "Your own, below."),
    (S::BranchPrefixSource, "none", "fix-login"),
    (S::Theme, "system", "Use the system setting."),
    (S::AccessibleColors, "default", "Blue, red and green."),
    (
        S::AccessibleColors,
        "protanopia",
        "Blue and orange, for red-green.",
    ),
    (
        S::AccessibleColors,
        "deuteranopia",
        "Blue and orange, for red-green.",
    ),
    (
        S::AccessibleColors,
        "tritanopia",
        "Blue and red, for blue-yellow.",
    ),
    (S::IncreaseContrast, "system", "Use the system setting."),
    (S::ReduceMotion, "system", "Use the system setting."),
    (
        S::MarkdownStyle,
        "default",
        "Headings and spacing as written.",
    ),
    (
        S::MarkdownStyle,
        "compact",
        "Tighter spacing for long answers.",
    ),
    (S::MarkdownStyle, "prose", "Wider spacing for reading."),
    (
        S::PermissionMode,
        "workspace-trusted",
        "Agents edit and run inside the Workspace.",
    ),
    (
        S::PermissionMode,
        "approval-required",
        "Agents ask before every change.",
    ),
    (
        S::PermissionMode,
        "read-only",
        "Agents read and answer; they change nothing.",
    ),
    (
        S::DelegationInitiative,
        "automatic",
        "Agents hand work to others when it helps.",
    ),
    (
        S::DelegationInitiative,
        "on-request",
        "Agents do the work themselves until you ask them to delegate. AFK ignores it.",
    ),
    (
        S::ClaudeSubagentMode,
        "ensemblr",
        "Each sub-agent gets a tab you can follow.",
    ),
    (
        S::ClaudeSubagentMode,
        "native",
        "Claude Code runs them inside its Session.",
    ),
];

/// The line under a choice, where it needs one.
pub(crate) fn option_line(id: S, value: &str) -> &'static str {
    OPTION_LINES
        .iter()
        .find(|(setting, choice, _)| *setting == id && *choice == value)
        .map_or("", |(_, _, line)| line)
}
