//! Each setting's label, and the line under it where it needs one.

use ensemblr_core::config::spec::SettingId as S;

/// Each setting's label.
const LABELS: &[(S, &str)] = &[
    (S::SendShortcut, "Send with"),
    (S::FollowUpBehavior, "A message sent while an agent works"),
    (S::Language, "Language agents answer in"),
    (S::DesktopNotifications, "Notify me when an agent needs me"),
    (S::NotificationSound, "Play a sound"),
    (S::AutoConvertLongText, "Attach long pasted text"),
    (S::AlwaysShowContextUsage, "Always show context use"),
    (
        S::CaffeinateWhileRunning,
        "Keep the computer awake while agents work",
    ),
    (S::AutomaticUpdates, "Install updates automatically"),
    (S::ToolCallCollapse, "Expand tool calls"),
    (S::DefaultModel, "Model"),
    (S::DefaultThinkingLevel, "Thinking"),
    (S::ReviewThinkingLevel, "Thinking"),
    (S::ReviewModel, "Review model"),
    (S::TextGenerationModel, "Text generation model"),
    (S::TextGenerationThinkingLevel, "Thinking"),
    (S::TitleInstructions, "Title instructions"),
    (S::HiddenModels, "Models in the pickers"),
    (S::StarredModels, "Favorite models"),
    (S::AllowCrossRuntimeDelegation, "Delegate across Harnesses"),
    (S::DelegationInitiative, "Agents delegate"),
    (S::RoleAssignments, "Roles"),
    (S::ClaudeSubagentMode, "Claude Code's sub-agents"),
    (S::PiReadOnlyTools, "Pi"),
    (S::PiExecutablePath, "Pi"),
    (S::ClaudeReadOnlyTools, "Claude Code"),
    (S::ClaudeExecutablePath, "Claude Code"),
    (S::BranchPrefixSource, "Branch prefix"),
    (S::BranchPrefixCustom, "Custom prefix"),
    (
        S::RenameWorkspaceOnBranch,
        "Let agents name the Workspace and branch",
    ),
    (S::DeleteLocalBranchOnArchive, "Delete the local branch"),
    (S::ArchiveAfterMerge, "Archive the Workspace"),
    (S::UpdateBaseAfterMerge, "Update the base branch"),
    (S::SetUpstreamOnPush, "Set the upstream on the first push"),
    (S::CoAuthorEnsemblr, "Credit Ensemblr as a co-author"),
    (S::Theme, "Theme"),
    (S::AccessibleColors, "Status colours"),
    (S::IncreaseContrast, "Increase contrast"),
    (S::ReduceMotion, "Reduce motion"),
    (S::CodeTheme, "Code theme"),
    (S::MonoFont, "Code font"),
    (S::CodeLigatures, "Ligatures"),
    (S::MarkdownStyle, "Markdown"),
    (S::LoadImagesFromWeb, "Load images from the web"),
    (S::TerminalFont, "Font"),
    (S::TerminalFontSize, "Size"),
    (S::TerminalScrollbackMb, "Scrollback"),
    (S::DictationEnabled, "Dictation"),
    (S::ConciergeProvider, "Concierge"),
    (S::ConciergeModel, "Concierge's model"),
    (S::ConciergeThinkingLevel, "Concierge's thinking"),
    (S::ConciergeAutoClearAtPercent, "Concierge clears at"),
    (S::AutoRunAfterSetup, "Start Run scripts after setup"),
    (S::DeveloperMode, "Developer mode"),
    (S::QueueEnabled, "Use the Compute queue"),
    (S::QueueConcurrency, "Commands at once"),
    (S::QueueNiceness, "Niceness"),
    (S::QueueExtraPatterns, "Also heavy"),
    (S::QueueExemptPatterns, "Never heavy"),
    (S::OnboardingCompletedAt, "Finished"),
    (S::Environment, "Variables"),
    (S::PermissionMode, "Default permission mode"),
    (S::CodexExecutablePath, "Codex"),
];

/// A setting's label.
pub(crate) fn label(id: S) -> &'static str {
    LABELS
        .iter()
        .find(|(setting, _)| *setting == id)
        .map_or("", |(_, label)| label)
}

/// The lines under the labels that need one.
const DESCRIPTIONS: &[(S, &str)] = &[
    (
        S::AutoConvertLongText,
        "Text over 5,000 characters becomes an attachment.",
    ),
    (
        S::AlwaysShowContextUsage,
        "How full the context window is, in the composer.",
    ),
    (
        S::ToolCallCollapse,
        "Show each tool call's input and output in the timeline.",
    ),
    (
        S::PermissionMode,
        "What agents may do without asking, unless a Project says otherwise.",
    ),
    (S::HiddenModels, "Uncheck the models you never pick."),
    (
        S::AllowCrossRuntimeDelegation,
        "Lets a sub-agent run on another Harness's model when its brief names one. One that \
         names none stays on its parent's Harness.",
    ),
    (
        S::RoleAssignments,
        "Agents see each model's roles when they choose one for a sub-agent.",
    ),
    (
        S::TextGenerationModel,
        "Names Chat tabs from their first message, apart from the Session's own model.",
    ),
    (
        S::TitleInstructions,
        "Added to the prompt for every new Chat tab's title.",
    ),
    (
        S::RenameWorkspaceOnBranch,
        "Agents may rename them once they know what the work is.",
    ),
    (
        S::CoAuthorEnsemblr,
        "Adds a Co-authored-by line to agents' commits.",
    ),
    (
        S::IncreaseContrast,
        "Stronger borders and text, and opaque chrome without blur.",
    ),
    (S::ReduceMotion, "Stops the working marks and fades."),
    (
        S::AccessibleColors,
        "Only the status and diff colours change; shapes stay.",
    ),
    (
        S::LoadImagesFromWeb,
        "Shows the pictures an answer links to over https. Off, each waits for Load image.",
    ),
    (
        S::CodeLigatures,
        "Joins characters such as -> and != in code.",
    ),
    (
        S::TerminalScrollbackMb,
        "How much output each terminal keeps, in MB.",
    ),
    (
        S::QueueNiceness,
        "From 0, the computer's usual priority, to 19, the lowest.",
    ),
    (S::QueueExtraPatterns, "One command pattern a line."),
    (S::QueueExemptPatterns, "One command pattern a line."),
    (
        S::AutoRunAfterSetup,
        "A Workspace's Run scripts start once its setup finishes.",
    ),
    (
        S::DeveloperMode,
        "Diagnostics also shows the protocol, raw checks and the log.",
    ),
    (
        S::DictationEnabled,
        "The microphone in the composer. Speech is turned into text on this computer.",
    ),
    (
        S::OnboardingCompletedAt,
        "Run it again any time. It changes nothing you set.",
    ),
];

/// A setting's line under its label, where it needs one.
pub(crate) fn description(id: S) -> Option<&'static str> {
    DESCRIPTIONS
        .iter()
        .find(|(setting, _)| *setting == id)
        .map(|(_, line)| *line)
}
