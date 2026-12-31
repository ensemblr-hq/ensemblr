//! Each choice's name, by setting and its value in `config.json`, and
//! the line under it where it needs one.

use ensemblr_base::SpeechModelId;
use ensemblr_core::config::spec::SettingId as S;
use ensemblr_lang::{Language, Msg};
use ensemblr_ui::dictation::model_name;

use crate::strings::msg;

/// Each choice's name, by setting and value.
const OPTIONS: &[(S, &str, Msg)] = &[
    (
        S::DictationSpeechModel,
        SpeechModelId::CohereTranscribe2Nano.word(),
        model_name(SpeechModelId::CohereTranscribe2Nano),
    ),
    (
        S::DictationSpeechModel,
        SpeechModelId::WhisperBaseEn.word(),
        model_name(SpeechModelId::WhisperBaseEn),
    ),
    (
        S::Language,
        "system",
        msg("settings-rows-options-language-system"),
    ),
    (
        S::Theme,
        "system",
        msg("settings-rows-options-theme-system"),
    ),
    (
        S::IncreaseContrast,
        "system",
        msg("settings-rows-options-increase-contrast-system"),
    ),
    (
        S::ReduceMotion,
        "system",
        msg("settings-rows-options-reduce-motion-system"),
    ),
    (
        S::FollowUpBehavior,
        "steer",
        msg("settings-rows-options-follow-up-behavior-steer"),
    ),
    (
        S::FollowUpBehavior,
        "queue",
        msg("settings-rows-options-follow-up-behavior-queue"),
    ),
    (
        S::FollowUpBehavior,
        "block",
        msg("settings-rows-options-follow-up-behavior-block"),
    ),
    (
        S::ToolCallCollapse,
        "collapsed",
        msg("settings-rows-options-tool-call-collapse-collapsed"),
    ),
    (
        S::ToolCallCollapse,
        "expanded",
        msg("settings-rows-options-tool-call-collapse-expanded"),
    ),
    (
        S::DelegationInitiative,
        "automatic",
        msg("settings-rows-options-delegation-initiative-automatic"),
    ),
    (
        S::DelegationInitiative,
        "on-request",
        msg("settings-rows-options-delegation-initiative-on-request"),
    ),
    (
        S::ClaudeSubagentMode,
        "ensemblr",
        msg("settings-rows-options-claude-subagent-mode-ensemblr"),
    ),
    (
        S::ClaudeSubagentMode,
        "native",
        msg("settings-rows-options-claude-subagent-mode-native"),
    ),
    (
        S::MuseContributorMode,
        "as_in_muse",
        msg("settings-rows-options-muse-contributor-mode-as-in-muse"),
    ),
    (
        S::MuseContributorMode,
        "off",
        msg("settings-rows-options-muse-contributor-mode-off"),
    ),
    (
        S::BranchPrefixSource,
        "github-username",
        msg("settings-rows-options-branch-prefix-source-github-username"),
    ),
    (
        S::BranchPrefixSource,
        "custom",
        msg("settings-rows-options-branch-prefix-source-custom"),
    ),
    (
        S::BranchPrefixSource,
        "none",
        msg("settings-rows-options-branch-prefix-source-none"),
    ),
    (S::Theme, "light", msg("settings-rows-options-theme-light")),
    (S::Theme, "dark", msg("settings-rows-options-theme-dark")),
    (
        S::AccessibleColors,
        "default",
        msg("settings-rows-options-accessible-colors-default"),
    ),
    (
        S::MarkdownStyle,
        "default",
        msg("settings-rows-options-markdown-style-default"),
    ),
    (
        S::AccessibleColors,
        "protanopia",
        msg("settings-rows-options-accessible-colors-protanopia"),
    ),
    (
        S::AccessibleColors,
        "deuteranopia",
        msg("settings-rows-options-accessible-colors-deuteranopia"),
    ),
    (
        S::AccessibleColors,
        "tritanopia",
        msg("settings-rows-options-accessible-colors-tritanopia"),
    ),
    (
        S::IncreaseContrast,
        "on",
        msg("settings-rows-options-increase-contrast-on"),
    ),
    (
        S::ReduceMotion,
        "on",
        msg("settings-rows-options-reduce-motion-on"),
    ),
    (
        S::IncreaseContrast,
        "off",
        msg("settings-rows-options-increase-contrast-off"),
    ),
    (
        S::ReduceMotion,
        "off",
        msg("settings-rows-options-reduce-motion-off"),
    ),
    (
        S::CodeTheme,
        "catppuccin-mocha",
        msg("settings-rows-options-code-theme-catppuccin-mocha"),
    ),
    (
        S::CodeTheme,
        "catppuccin-latte",
        msg("settings-rows-options-code-theme-catppuccin-latte"),
    ),
    (
        S::CodeTheme,
        "github-dark",
        msg("settings-rows-options-code-theme-github-dark"),
    ),
    (
        S::CodeTheme,
        "github-light",
        msg("settings-rows-options-code-theme-github-light"),
    ),
    (
        S::CodeTheme,
        "one-dark-pro",
        msg("settings-rows-options-code-theme-one-dark-pro"),
    ),
    (
        S::CodeTheme,
        "solarized-dark",
        msg("settings-rows-options-code-theme-solarized-dark"),
    ),
    (
        S::MarkdownStyle,
        "compact",
        msg("settings-rows-options-markdown-style-compact"),
    ),
    (
        S::MarkdownStyle,
        "prose",
        msg("settings-rows-options-markdown-style-prose"),
    ),
    (
        S::PermissionMode,
        "workspace-trusted",
        msg("settings-rows-options-permission-mode-workspace-trusted"),
    ),
    (
        S::PermissionMode,
        "approval-required",
        msg("settings-rows-options-permission-mode-approval-required"),
    ),
    (
        S::PermissionMode,
        "read-only",
        msg("settings-rows-options-permission-mode-read-only"),
    ),
];

/// A choice's name, by the setting and its value in `config.json`: a
/// language's own name for each language choice, which is never translated.
pub(crate) fn option(id: S, value: &str) -> &'static str {
    if id == S::SendShortcut {
        return send_shortcut(value, cfg!(target_os = "macos"));
    }
    if id == S::Language
        && let Some(language) = Language::from_code(value)
    {
        return language.endonym();
    }
    OPTIONS
        .iter()
        .find(|(setting, choice, _)| *setting == id && *choice == value)
        .map_or("", |(_, _, name)| name.get())
}

/// Send with's choices as the keys read on this platform: the Mac's key
/// symbols, as its menus and the Shortcuts list show them, or their names.
fn send_shortcut(value: &str, mac: bool) -> &'static str {
    match (value, mac) {
        ("enter", true) => "\u{21a9}",
        ("mod+enter", true) => "\u{2318}\u{21a9}",
        ("enter", false) => "Enter",
        ("mod+enter", false) => "Ctrl+Enter",
        _ => "",
    }
}

/// The lines under the choices that need one.
const OPTION_LINES: &[(S, &str, Msg)] = &[
    (
        S::Language,
        "system",
        msg("settings-rows-options-language-system-line"),
    ),
    (
        S::BranchPrefixSource,
        "github-username",
        msg("settings-rows-options-branch-prefix-source-github-username-line"),
    ),
    (
        S::BranchPrefixSource,
        "custom",
        msg("settings-rows-options-branch-prefix-source-custom-line"),
    ),
    (
        S::BranchPrefixSource,
        "none",
        msg("settings-rows-options-branch-prefix-source-none-line"),
    ),
    (
        S::Theme,
        "system",
        msg("settings-rows-options-theme-system-line"),
    ),
    (
        S::AccessibleColors,
        "default",
        msg("settings-rows-options-accessible-colors-default-line"),
    ),
    (
        S::AccessibleColors,
        "protanopia",
        msg("settings-rows-options-accessible-colors-protanopia-line"),
    ),
    (
        S::AccessibleColors,
        "deuteranopia",
        msg("settings-rows-options-accessible-colors-deuteranopia-line"),
    ),
    (
        S::AccessibleColors,
        "tritanopia",
        msg("settings-rows-options-accessible-colors-tritanopia-line"),
    ),
    (
        S::IncreaseContrast,
        "system",
        msg("settings-rows-options-increase-contrast-system-line"),
    ),
    (
        S::ReduceMotion,
        "system",
        msg("settings-rows-options-reduce-motion-system-line"),
    ),
    (
        S::MarkdownStyle,
        "default",
        msg("settings-rows-options-markdown-style-default-line"),
    ),
    (
        S::MarkdownStyle,
        "compact",
        msg("settings-rows-options-markdown-style-compact-line"),
    ),
    (
        S::MarkdownStyle,
        "prose",
        msg("settings-rows-options-markdown-style-prose-line"),
    ),
    (
        S::PermissionMode,
        "workspace-trusted",
        msg("settings-rows-options-permission-mode-workspace-trusted-line"),
    ),
    (
        S::PermissionMode,
        "approval-required",
        msg("settings-rows-options-permission-mode-approval-required-line"),
    ),
    (
        S::PermissionMode,
        "read-only",
        msg("settings-rows-options-permission-mode-read-only-line"),
    ),
    (
        S::DelegationInitiative,
        "automatic",
        msg("settings-rows-options-delegation-initiative-automatic-line"),
    ),
    (
        S::DelegationInitiative,
        "on-request",
        msg("settings-rows-options-delegation-initiative-on-request-line"),
    ),
    (
        S::ClaudeSubagentMode,
        "ensemblr",
        msg("settings-rows-options-claude-subagent-mode-ensemblr-line"),
    ),
    (
        S::ClaudeSubagentMode,
        "native",
        msg("settings-rows-options-claude-subagent-mode-native-line"),
    ),
    (
        S::MuseContributorMode,
        "as_in_muse",
        msg("settings-rows-options-muse-contributor-mode-as-in-muse-line"),
    ),
    (
        S::MuseContributorMode,
        "off",
        msg("settings-rows-options-muse-contributor-mode-off-line"),
    ),
];

/// The line under a choice, where it needs one.
pub(crate) fn option_line(id: S, value: &str) -> &'static str {
    OPTION_LINES
        .iter()
        .find(|(setting, choice, _)| *setting == id && *choice == value)
        .map_or("", |(_, _, line)| line.get())
}

#[cfg(test)]
mod tests {
    use super::send_shortcut;

    #[test]
    fn the_mac_names_send_with_by_its_key_symbols() {
        assert_eq!(send_shortcut("enter", true), "↩");
        assert_eq!(send_shortcut("mod+enter", true), "⌘↩");
    }

    #[test]
    fn linux_names_send_with_as_the_shortcuts_list_does() {
        assert_eq!(send_shortcut("enter", false), "Enter");
        assert_eq!(send_shortcut("mod+enter", false), "Ctrl+Enter");
        assert_eq!(send_shortcut("shift+enter", false), "");
    }
}
