//! Each setting's label, and the line under it where it needs one.

use ensemblr_core::config::spec::SettingId as S;

use crate::strings::tr;

/// Returns the label of setting `id`.
pub(crate) fn label(id: S) -> &'static str {
    match id {
        S::SendShortcut => tr("settings-rows-labels-send-shortcut"),
        S::FollowUpBehavior => tr("settings-rows-labels-follow-up-behavior"),
        S::Language => tr("settings-rows-labels-language"),
        S::DesktopNotifications => tr("settings-rows-labels-desktop-notifications"),
        S::NotificationSound => tr("settings-rows-labels-notification-sound"),
        S::AutoConvertLongText => tr("settings-rows-labels-auto-convert-long-text"),
        S::AlwaysShowContextUsage => tr("settings-rows-labels-always-show-context-usage"),
        S::CaffeinateWhileRunning => tr("settings-rows-labels-caffeinate-while-running"),
        S::AutomaticUpdates => tr("settings-rows-labels-automatic-updates"),
        S::ToolCallCollapse => tr("settings-rows-labels-tool-call-collapse"),
        S::DefaultModel => tr("settings-rows-labels-default-model"),
        S::DefaultThinkingLevel => tr("settings-rows-labels-default-thinking-level"),
        S::ReviewThinkingLevel => tr("settings-rows-labels-review-thinking-level"),
        S::ReviewModel => tr("settings-rows-labels-review-model"),
        S::TextGenerationModel => tr("settings-rows-labels-text-generation-model"),
        S::TextGenerationThinkingLevel => tr("settings-rows-labels-text-generation-thinking-level"),
        S::TitleInstructions => tr("settings-rows-labels-title-instructions"),
        S::HiddenModels => tr("settings-rows-labels-hidden-models"),
        S::StarredModels => tr("settings-rows-labels-starred-models"),
        S::AllowCrossRuntimeDelegation => tr("settings-rows-labels-allow-cross-runtime-delegation"),
        S::DelegationInitiative => tr("settings-rows-labels-delegation-initiative"),
        S::RoleAssignments => tr("settings-rows-labels-role-assignments"),
        S::ClaudeSubagentMode => tr("settings-rows-labels-claude-subagent-mode"),
        S::PiReadOnlyTools => tr("settings-rows-labels-pi-read-only-tools"),
        S::PiExecutablePath => tr("settings-rows-labels-pi-executable-path"),
        S::ClaudeReadOnlyTools => tr("settings-rows-labels-claude-read-only-tools"),
        S::ClaudeExecutablePath => tr("settings-rows-labels-claude-executable-path"),
        S::BranchPrefixSource => tr("settings-rows-labels-branch-prefix-source"),
        S::BranchPrefixCustom => tr("settings-rows-labels-branch-prefix-custom"),
        S::RenameWorkspaceOnBranch => tr("settings-rows-labels-rename-workspace-on-branch"),
        S::DeleteLocalBranchOnArchive => tr("settings-rows-labels-delete-local-branch-on-archive"),
        S::ArchiveAfterMerge => tr("settings-rows-labels-archive-after-merge"),
        S::UpdateBaseAfterMerge => tr("settings-rows-labels-update-base-after-merge"),
        S::SetUpstreamOnPush => tr("settings-rows-labels-set-upstream-on-push"),
        S::CoAuthorEnsemblr => tr("settings-rows-labels-co-author-ensemblr"),
        S::Theme => tr("settings-rows-labels-theme"),
        S::AccessibleColors => tr("settings-rows-labels-accessible-colors"),
        S::IncreaseContrast => tr("settings-rows-labels-increase-contrast"),
        S::ReduceMotion => tr("settings-rows-labels-reduce-motion"),
        S::CodeTheme => tr("settings-rows-labels-code-theme"),
        S::MonoFont => tr("settings-rows-labels-mono-font"),
        S::CodeLigatures => tr("settings-rows-labels-code-ligatures"),
        S::MarkdownStyle => tr("settings-rows-labels-markdown-style"),
        S::LoadImagesFromWeb => tr("settings-rows-labels-load-images-from-web"),
        S::TerminalFont => tr("settings-rows-labels-terminal-font"),
        S::TerminalFontSize => tr("settings-rows-labels-terminal-font-size"),
        S::TerminalScrollbackMb => tr("settings-rows-labels-terminal-scrollback-mb"),
        S::DictationEnabled => tr("settings-rows-labels-dictation-enabled"),
        S::ConciergeProvider => tr("settings-rows-labels-concierge-provider"),
        S::ConciergeModel => tr("settings-rows-labels-concierge-model"),
        S::ConciergeThinkingLevel => tr("settings-rows-labels-concierge-thinking-level"),
        S::ConciergeAutoClearAtPercent => {
            tr("settings-rows-labels-concierge-auto-clear-at-percent")
        }
        S::AutoRunAfterSetup => tr("settings-rows-labels-auto-run-after-setup"),
        S::DeveloperMode => tr("settings-rows-labels-developer-mode"),
        S::QueueEnabled => tr("settings-rows-labels-queue-enabled"),
        S::QueueConcurrency => tr("settings-rows-labels-queue-concurrency"),
        S::QueueNiceness => tr("settings-rows-labels-queue-niceness"),
        S::QueueExtraPatterns => tr("settings-rows-labels-queue-extra-patterns"),
        S::QueueExemptPatterns => tr("settings-rows-labels-queue-exempt-patterns"),
        S::OnboardingCompletedAt => tr("settings-rows-labels-onboarding-completed-at"),
        S::Environment => tr("settings-rows-labels-environment"),
        S::PermissionMode => tr("settings-rows-labels-permission-mode"),
        S::CodexExecutablePath => tr("settings-rows-labels-codex-executable-path"),
    }
}

/// Returns the line under the label of setting `id`, where it needs one.
pub(crate) fn description(id: S) -> Option<&'static str> {
    match id {
        S::AutoConvertLongText => Some(tr(
            "settings-rows-labels-auto-convert-long-text-description",
        )),
        S::AlwaysShowContextUsage => Some(tr(
            "settings-rows-labels-always-show-context-usage-description",
        )),
        S::ToolCallCollapse => Some(tr("settings-rows-labels-tool-call-collapse-description")),
        S::PermissionMode => Some(tr("settings-rows-labels-permission-mode-description")),
        S::HiddenModels => Some(tr("settings-rows-labels-hidden-models-description")),
        S::AllowCrossRuntimeDelegation => Some(tr(
            "settings-rows-labels-allow-cross-runtime-delegation-description",
        )),
        S::RoleAssignments => Some(tr("settings-rows-labels-role-assignments-description")),
        S::TextGenerationModel => {
            Some(tr("settings-rows-labels-text-generation-model-description"))
        }
        S::TitleInstructions => Some(tr("settings-rows-labels-title-instructions-description")),
        S::RenameWorkspaceOnBranch => Some(tr(
            "settings-rows-labels-rename-workspace-on-branch-description",
        )),
        S::CoAuthorEnsemblr => Some(tr("settings-rows-labels-co-author-ensemblr-description")),
        S::IncreaseContrast => Some(tr("settings-rows-labels-increase-contrast-description")),
        S::ReduceMotion => Some(tr("settings-rows-labels-reduce-motion-description")),
        S::AccessibleColors => Some(tr("settings-rows-labels-accessible-colors-description")),
        S::LoadImagesFromWeb => Some(tr("settings-rows-labels-load-images-from-web-description")),
        S::CodeLigatures => Some(tr("settings-rows-labels-code-ligatures-description")),
        S::TerminalScrollbackMb => Some(tr(
            "settings-rows-labels-terminal-scrollback-mb-description",
        )),
        S::QueueNiceness => Some(tr("settings-rows-labels-queue-niceness-description")),
        S::QueueExtraPatterns => Some(tr("settings-rows-labels-queue-extra-patterns-description")),
        S::QueueExemptPatterns => {
            Some(tr("settings-rows-labels-queue-exempt-patterns-description"))
        }
        S::AutoRunAfterSetup => Some(tr("settings-rows-labels-auto-run-after-setup-description")),
        S::DeveloperMode => Some(tr("settings-rows-labels-developer-mode-description")),
        S::DictationEnabled => Some(tr("settings-rows-labels-dictation-enabled-description")),
        S::OnboardingCompletedAt => Some(tr(
            "settings-rows-labels-onboarding-completed-at-description",
        )),
        _ => None,
    }
}
