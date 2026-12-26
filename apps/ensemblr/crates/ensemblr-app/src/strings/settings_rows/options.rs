//! Each choice's name, by setting and its value in `config.json`, and
//! the line under it where it needs one.

use ensemblr_core::config::spec::SettingId as S;
use ensemblr_lang::Language;

use crate::strings::tr;

/// Returns the name of the choice `value` of setting `id` as `config.json`
/// holds it, empty where it has none: a language's own name for each
/// language choice, which is never translated.
pub(crate) fn option(id: S, value: &str) -> &'static str {
    if id == S::SendShortcut {
        return send_shortcut(value, cfg!(target_os = "macos"));
    }
    if id == S::Language
        && let Some(language) = Language::from_code(value)
    {
        return language.endonym();
    }
    match (id, value) {
        (S::Language, "system") => tr("settings-rows-options-language-system"),
        (S::Theme, "system") => tr("settings-rows-options-theme-system"),
        (S::IncreaseContrast, "system") => tr("settings-rows-options-increase-contrast-system"),
        (S::ReduceMotion, "system") => tr("settings-rows-options-reduce-motion-system"),
        (S::FollowUpBehavior, "steer") => tr("settings-rows-options-follow-up-behavior-steer"),
        (S::FollowUpBehavior, "queue") => tr("settings-rows-options-follow-up-behavior-queue"),
        (S::FollowUpBehavior, "block") => tr("settings-rows-options-follow-up-behavior-block"),
        (S::ToolCallCollapse, "collapsed") => {
            tr("settings-rows-options-tool-call-collapse-collapsed")
        }
        (S::ToolCallCollapse, "expanded") => {
            tr("settings-rows-options-tool-call-collapse-expanded")
        }
        (S::DelegationInitiative, "automatic") => {
            tr("settings-rows-options-delegation-initiative-automatic")
        }
        (S::DelegationInitiative, "on-request") => {
            tr("settings-rows-options-delegation-initiative-on-request")
        }
        (S::ClaudeSubagentMode, "ensemblr") => {
            tr("settings-rows-options-claude-subagent-mode-ensemblr")
        }
        (S::ClaudeSubagentMode, "native") => {
            tr("settings-rows-options-claude-subagent-mode-native")
        }
        (S::BranchPrefixSource, "github-username") => {
            tr("settings-rows-options-branch-prefix-source-github-username")
        }
        (S::BranchPrefixSource, "custom") => {
            tr("settings-rows-options-branch-prefix-source-custom")
        }
        (S::BranchPrefixSource, "none") => tr("settings-rows-options-branch-prefix-source-none"),
        (S::Theme, "light") => tr("settings-rows-options-theme-light"),
        (S::Theme, "dark") => tr("settings-rows-options-theme-dark"),
        (S::AccessibleColors, "default") => tr("settings-rows-options-accessible-colors-default"),
        (S::MarkdownStyle, "default") => tr("settings-rows-options-markdown-style-default"),
        (S::AccessibleColors, "protanopia") => {
            tr("settings-rows-options-accessible-colors-protanopia")
        }
        (S::AccessibleColors, "deuteranopia") => {
            tr("settings-rows-options-accessible-colors-deuteranopia")
        }
        (S::AccessibleColors, "tritanopia") => {
            tr("settings-rows-options-accessible-colors-tritanopia")
        }
        (S::IncreaseContrast, "on") => tr("settings-rows-options-increase-contrast-on"),
        (S::ReduceMotion, "on") => tr("settings-rows-options-reduce-motion-on"),
        (S::IncreaseContrast, "off") => tr("settings-rows-options-increase-contrast-off"),
        (S::ReduceMotion, "off") => tr("settings-rows-options-reduce-motion-off"),
        (S::CodeTheme, "catppuccin-mocha") => {
            tr("settings-rows-options-code-theme-catppuccin-mocha")
        }
        (S::CodeTheme, "catppuccin-latte") => {
            tr("settings-rows-options-code-theme-catppuccin-latte")
        }
        (S::CodeTheme, "github-dark") => tr("settings-rows-options-code-theme-github-dark"),
        (S::CodeTheme, "github-light") => tr("settings-rows-options-code-theme-github-light"),
        (S::CodeTheme, "one-dark-pro") => tr("settings-rows-options-code-theme-one-dark-pro"),
        (S::CodeTheme, "solarized-dark") => tr("settings-rows-options-code-theme-solarized-dark"),
        (S::MarkdownStyle, "compact") => tr("settings-rows-options-markdown-style-compact"),
        (S::MarkdownStyle, "prose") => tr("settings-rows-options-markdown-style-prose"),
        (S::PermissionMode, "workspace-trusted") => {
            tr("settings-rows-options-permission-mode-workspace-trusted")
        }
        (S::PermissionMode, "approval-required") => {
            tr("settings-rows-options-permission-mode-approval-required")
        }
        (S::PermissionMode, "read-only") => tr("settings-rows-options-permission-mode-read-only"),
        _ => "",
    }
}

/// Returns Send with's choice `value` as the keys read on this platform:
/// with `mac` the key symbols its menus and the Shortcuts list show, else
/// their names.
fn send_shortcut(value: &str, mac: bool) -> &'static str {
    match (value, mac) {
        ("enter", true) => "\u{21a9}",
        ("mod+enter", true) => "\u{2318}\u{21a9}",
        ("enter", false) => "Enter",
        ("mod+enter", false) => "Ctrl+Enter",
        _ => "",
    }
}

/// Returns the line under the choice `value` of setting `id`, empty where it
/// needs none.
pub(crate) fn option_line(id: S, value: &str) -> &'static str {
    match (id, value) {
        (S::Language, "system") => tr("settings-rows-options-language-system-line"),
        (S::BranchPrefixSource, "github-username") => {
            tr("settings-rows-options-branch-prefix-source-github-username-line")
        }
        (S::BranchPrefixSource, "custom") => {
            tr("settings-rows-options-branch-prefix-source-custom-line")
        }
        (S::BranchPrefixSource, "none") => {
            tr("settings-rows-options-branch-prefix-source-none-line")
        }
        (S::Theme, "system") => tr("settings-rows-options-theme-system-line"),
        (S::AccessibleColors, "default") => {
            tr("settings-rows-options-accessible-colors-default-line")
        }
        (S::AccessibleColors, "protanopia") => {
            tr("settings-rows-options-accessible-colors-protanopia-line")
        }
        (S::AccessibleColors, "deuteranopia") => {
            tr("settings-rows-options-accessible-colors-deuteranopia-line")
        }
        (S::AccessibleColors, "tritanopia") => {
            tr("settings-rows-options-accessible-colors-tritanopia-line")
        }
        (S::IncreaseContrast, "system") => {
            tr("settings-rows-options-increase-contrast-system-line")
        }
        (S::ReduceMotion, "system") => tr("settings-rows-options-reduce-motion-system-line"),
        (S::MarkdownStyle, "default") => tr("settings-rows-options-markdown-style-default-line"),
        (S::MarkdownStyle, "compact") => tr("settings-rows-options-markdown-style-compact-line"),
        (S::MarkdownStyle, "prose") => tr("settings-rows-options-markdown-style-prose-line"),
        (S::PermissionMode, "workspace-trusted") => {
            tr("settings-rows-options-permission-mode-workspace-trusted-line")
        }
        (S::PermissionMode, "approval-required") => {
            tr("settings-rows-options-permission-mode-approval-required-line")
        }
        (S::PermissionMode, "read-only") => {
            tr("settings-rows-options-permission-mode-read-only-line")
        }
        (S::DelegationInitiative, "automatic") => {
            tr("settings-rows-options-delegation-initiative-automatic-line")
        }
        (S::DelegationInitiative, "on-request") => {
            tr("settings-rows-options-delegation-initiative-on-request-line")
        }
        (S::ClaudeSubagentMode, "ensemblr") => {
            tr("settings-rows-options-claude-subagent-mode-ensemblr-line")
        }
        (S::ClaudeSubagentMode, "native") => {
            tr("settings-rows-options-claude-subagent-mode-native-line")
        }
        _ => "",
    }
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
