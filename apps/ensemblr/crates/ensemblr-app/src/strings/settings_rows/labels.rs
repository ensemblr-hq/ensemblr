//! Each setting's label, and the line under it where it needs one.

use ensemblr_core::config::spec::SettingId as S;
use ensemblr_lang::Msg;

use crate::strings::msg;

/// Each setting's label.
const LABELS: &[(S, Msg)] = &[
    (S::SendShortcut, msg("settings-rows-labels-send-shortcut")),
    (
        S::FollowUpBehavior,
        msg("settings-rows-labels-follow-up-behavior"),
    ),
    (S::Language, msg("settings-rows-labels-language")),
    (
        S::DesktopNotifications,
        msg("settings-rows-labels-desktop-notifications"),
    ),
    (
        S::NotificationSound,
        msg("settings-rows-labels-notification-sound"),
    ),
    (
        S::AutoConvertLongText,
        msg("settings-rows-labels-auto-convert-long-text"),
    ),
    (
        S::AlwaysShowContextUsage,
        msg("settings-rows-labels-always-show-context-usage"),
    ),
    (
        S::CaffeinateWhileRunning,
        msg("settings-rows-labels-caffeinate-while-running"),
    ),
    (
        S::AutomaticUpdates,
        msg("settings-rows-labels-automatic-updates"),
    ),
    (
        S::ToolCallCollapse,
        msg("settings-rows-labels-tool-call-collapse"),
    ),
    (S::DefaultModel, msg("settings-rows-labels-default-model")),
    (
        S::DefaultThinkingLevel,
        msg("settings-rows-labels-default-thinking-level"),
    ),
    (
        S::ReviewThinkingLevel,
        msg("settings-rows-labels-review-thinking-level"),
    ),
    (S::ReviewModel, msg("settings-rows-labels-review-model")),
    (
        S::TextGenerationModel,
        msg("settings-rows-labels-text-generation-model"),
    ),
    (
        S::TextGenerationThinkingLevel,
        msg("settings-rows-labels-text-generation-thinking-level"),
    ),
    (
        S::TitleInstructions,
        msg("settings-rows-labels-title-instructions"),
    ),
    (S::HiddenModels, msg("settings-rows-labels-hidden-models")),
    (S::StarredModels, msg("settings-rows-labels-starred-models")),
    (
        S::AllowCrossRuntimeDelegation,
        msg("settings-rows-labels-allow-cross-runtime-delegation"),
    ),
    (
        S::DelegationInitiative,
        msg("settings-rows-labels-delegation-initiative"),
    ),
    (
        S::RoleAssignments,
        msg("settings-rows-labels-role-assignments"),
    ),
    (
        S::ClaudeSubagentMode,
        msg("settings-rows-labels-claude-subagent-mode"),
    ),
    (
        S::PiReadOnlyTools,
        msg("settings-rows-labels-pi-read-only-tools"),
    ),
    (
        S::PiExecutablePath,
        msg("settings-rows-labels-pi-executable-path"),
    ),
    (
        S::MuseReadOnlyTools,
        msg("settings-rows-labels-muse-read-only-tools"),
    ),
    (
        S::MuseContributorMode,
        msg("settings-rows-labels-muse-contributor-mode"),
    ),
    (
        S::MuseExecutablePath,
        msg("settings-rows-labels-muse-executable-path"),
    ),
    (
        S::ClaudeReadOnlyTools,
        msg("settings-rows-labels-claude-read-only-tools"),
    ),
    (
        S::ClaudeExecutablePath,
        msg("settings-rows-labels-claude-executable-path"),
    ),
    (
        S::BranchPrefixSource,
        msg("settings-rows-labels-branch-prefix-source"),
    ),
    (
        S::BranchPrefixCustom,
        msg("settings-rows-labels-branch-prefix-custom"),
    ),
    (
        S::RenameWorkspaceOnBranch,
        msg("settings-rows-labels-rename-workspace-on-branch"),
    ),
    (
        S::DeleteLocalBranchOnArchive,
        msg("settings-rows-labels-delete-local-branch-on-archive"),
    ),
    (
        S::ArchiveAfterMerge,
        msg("settings-rows-labels-archive-after-merge"),
    ),
    (
        S::UpdateBaseAfterMerge,
        msg("settings-rows-labels-update-base-after-merge"),
    ),
    (
        S::SetUpstreamOnPush,
        msg("settings-rows-labels-set-upstream-on-push"),
    ),
    (
        S::CoAuthorEnsemblr,
        msg("settings-rows-labels-co-author-ensemblr"),
    ),
    (S::Theme, msg("settings-rows-labels-theme")),
    (
        S::AccessibleColors,
        msg("settings-rows-labels-accessible-colors"),
    ),
    (
        S::IncreaseContrast,
        msg("settings-rows-labels-increase-contrast"),
    ),
    (S::ReduceMotion, msg("settings-rows-labels-reduce-motion")),
    (S::CodeTheme, msg("settings-rows-labels-code-theme")),
    (S::MonoFont, msg("settings-rows-labels-mono-font")),
    (S::CodeLigatures, msg("settings-rows-labels-code-ligatures")),
    (S::MarkdownStyle, msg("settings-rows-labels-markdown-style")),
    (
        S::LoadImagesFromWeb,
        msg("settings-rows-labels-load-images-from-web"),
    ),
    (S::TerminalFont, msg("settings-rows-labels-terminal-font")),
    (
        S::TerminalFontSize,
        msg("settings-rows-labels-terminal-font-size"),
    ),
    (
        S::TerminalScrollbackMb,
        msg("settings-rows-labels-terminal-scrollback-mb"),
    ),
    (
        S::DictationEnabled,
        msg("settings-rows-labels-dictation-enabled"),
    ),
    (
        S::DictationSpeechModel,
        msg("settings-rows-labels-dictation-speech-model"),
    ),
    (
        S::ConciergeProvider,
        msg("settings-rows-labels-concierge-provider"),
    ),
    (
        S::ConciergeModel,
        msg("settings-rows-labels-concierge-model"),
    ),
    (
        S::ConciergeThinkingLevel,
        msg("settings-rows-labels-concierge-thinking-level"),
    ),
    (
        S::ConciergeAutoClearAtPercent,
        msg("settings-rows-labels-concierge-auto-clear-at-percent"),
    ),
    (
        S::AutoRunAfterSetup,
        msg("settings-rows-labels-auto-run-after-setup"),
    ),
    (S::DeveloperMode, msg("settings-rows-labels-developer-mode")),
    (S::QueueEnabled, msg("settings-rows-labels-queue-enabled")),
    (
        S::QueueConcurrency,
        msg("settings-rows-labels-queue-concurrency"),
    ),
    (S::QueueNiceness, msg("settings-rows-labels-queue-niceness")),
    (
        S::QueueExtraPatterns,
        msg("settings-rows-labels-queue-extra-patterns"),
    ),
    (
        S::QueueExemptPatterns,
        msg("settings-rows-labels-queue-exempt-patterns"),
    ),
    (
        S::OnboardingCompletedAt,
        msg("settings-rows-labels-onboarding-completed-at"),
    ),
    (S::Environment, msg("settings-rows-labels-environment")),
    (
        S::PermissionMode,
        msg("settings-rows-labels-permission-mode"),
    ),
    (
        S::CodexExecutablePath,
        msg("settings-rows-labels-codex-executable-path"),
    ),
];

/// A setting's label.
pub(crate) fn label(id: S) -> &'static str {
    LABELS
        .iter()
        .find(|(setting, _)| *setting == id)
        .map_or("", |(_, label)| label.get())
}

/// The lines under the labels that need one.
const DESCRIPTIONS: &[(S, Msg)] = &[
    (
        S::AutoConvertLongText,
        msg("settings-rows-labels-auto-convert-long-text-description"),
    ),
    (
        S::AlwaysShowContextUsage,
        msg("settings-rows-labels-always-show-context-usage-description"),
    ),
    (
        S::ToolCallCollapse,
        msg("settings-rows-labels-tool-call-collapse-description"),
    ),
    (
        S::PermissionMode,
        msg("settings-rows-labels-permission-mode-description"),
    ),
    (
        S::MuseContributorMode,
        msg("settings-rows-labels-muse-contributor-mode-description"),
    ),
    (
        S::HiddenModels,
        msg("settings-rows-labels-hidden-models-description"),
    ),
    (
        S::AllowCrossRuntimeDelegation,
        msg("settings-rows-labels-allow-cross-runtime-delegation-description"),
    ),
    (
        S::RoleAssignments,
        msg("settings-rows-labels-role-assignments-description"),
    ),
    (
        S::TextGenerationModel,
        msg("settings-rows-labels-text-generation-model-description"),
    ),
    (
        S::TitleInstructions,
        msg("settings-rows-labels-title-instructions-description"),
    ),
    (
        S::RenameWorkspaceOnBranch,
        msg("settings-rows-labels-rename-workspace-on-branch-description"),
    ),
    (
        S::CoAuthorEnsemblr,
        msg("settings-rows-labels-co-author-ensemblr-description"),
    ),
    (
        S::IncreaseContrast,
        msg("settings-rows-labels-increase-contrast-description"),
    ),
    (
        S::ReduceMotion,
        msg("settings-rows-labels-reduce-motion-description"),
    ),
    (
        S::AccessibleColors,
        msg("settings-rows-labels-accessible-colors-description"),
    ),
    (
        S::LoadImagesFromWeb,
        msg("settings-rows-labels-load-images-from-web-description"),
    ),
    (
        S::CodeLigatures,
        msg("settings-rows-labels-code-ligatures-description"),
    ),
    (
        S::TerminalScrollbackMb,
        msg("settings-rows-labels-terminal-scrollback-mb-description"),
    ),
    (
        S::QueueNiceness,
        msg("settings-rows-labels-queue-niceness-description"),
    ),
    (
        S::QueueExtraPatterns,
        msg("settings-rows-labels-queue-extra-patterns-description"),
    ),
    (
        S::QueueExemptPatterns,
        msg("settings-rows-labels-queue-exempt-patterns-description"),
    ),
    (
        S::AutoRunAfterSetup,
        msg("settings-rows-labels-auto-run-after-setup-description"),
    ),
    (
        S::DeveloperMode,
        msg("settings-rows-labels-developer-mode-description"),
    ),
    (
        S::DictationEnabled,
        msg("settings-rows-labels-dictation-enabled-description"),
    ),
    (
        S::DictationSpeechModel,
        msg("settings-rows-labels-dictation-speech-model-description"),
    ),
    (
        S::OnboardingCompletedAt,
        msg("settings-rows-labels-onboarding-completed-at-description"),
    ),
];

/// A setting's line under its label, where it needs one.
pub(crate) fn description(id: S) -> Option<&'static str> {
    DESCRIPTIONS
        .iter()
        .find(|(setting, _)| *setting == id)
        .map(|(_, line)| line.get())
}
