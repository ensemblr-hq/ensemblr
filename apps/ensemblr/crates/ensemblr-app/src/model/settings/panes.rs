//! Which rows each You pane has, in which group, and the settings it
//! leaves out with why (phase 15, Builder C).
//! `settings_rows_cover_every_spec` holds that every `SettingId` is in one
//! pane or in `HIDDEN`.

use ensemblr_core::config::spec::SettingId as S;

use super::Pane;

/// A group of rows in a pane, by its title.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum GroupId {
    Composer,
    Timeline,
    Language,
    Notifications,
    Power,
    Updates,
    ComputeQueue,
    Agents,
    Storage,
    Startup,
    NewSessions,
    Review,
    TextGeneration,
    Visibility,
    Delegation,
    Executable,
    SubAgents,
    ContributorMode,
    ReadOnlyTools,
    YourVariables,
    Branches,
    Archive,
    AfterMerge,
    Push,
    Commits,
    Theme,
    Colour,
    Motion,
    Code,
    Terminal,
    Dictation,
    SetupWizard,
    Experimental,
}

/// A group: its title and its settings, in order. A group with none
/// holds rows that aren't settings (the root, the version).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Group {
    /// Its title.
    pub(crate) id: GroupId,
    /// Its settings.
    pub(crate) settings: &'static [S],
}

const fn group(id: GroupId, settings: &'static [S]) -> Group {
    Group { id, settings }
}

const GENERAL: &[Group] = &[
    group(
        GroupId::Composer,
        &[
            S::SendShortcut,
            S::FollowUpBehavior,
            S::AutoConvertLongText,
            S::AlwaysShowContextUsage,
        ],
    ),
    group(GroupId::Timeline, &[S::ToolCallCollapse]),
    group(GroupId::Agents, &[S::PermissionMode]),
    group(GroupId::Language, &[S::Language]),
    group(
        GroupId::Notifications,
        &[S::DesktopNotifications, S::NotificationSound],
    ),
    group(
        GroupId::ComputeQueue,
        &[
            S::QueueEnabled,
            S::QueueConcurrency,
            S::QueueNiceness,
            S::QueueExtraPatterns,
            S::QueueExemptPatterns,
        ],
    ),
    group(GroupId::Power, &[S::CaffeinateWhileRunning]),
    group(GroupId::Updates, &[S::AutomaticUpdates]),
    group(GroupId::Storage, &[]),
    group(GroupId::Startup, &[]),
];

const MODELS: &[Group] = &[
    group(
        GroupId::NewSessions,
        &[S::DefaultModel, S::DefaultThinkingLevel],
    ),
    group(GroupId::Review, &[S::ReviewModel, S::ReviewThinkingLevel]),
    group(
        GroupId::TextGeneration,
        &[
            S::TextGenerationModel,
            S::TextGenerationThinkingLevel,
            S::TitleInstructions,
        ],
    ),
    group(GroupId::Visibility, &[S::HiddenModels]),
    group(
        GroupId::Delegation,
        &[
            S::DelegationInitiative,
            S::AllowCrossRuntimeDelegation,
            S::RoleAssignments,
        ],
    ),
];

const HARNESSES: &[Group] = &[
    group(
        GroupId::Executable,
        &[
            S::ClaudeExecutablePath,
            S::CodexExecutablePath,
            S::PiExecutablePath,
            S::MuseExecutablePath,
        ],
    ),
    group(GroupId::SubAgents, &[S::ClaudeSubagentMode]),
    group(GroupId::ContributorMode, &[S::MuseContributorMode]),
    group(
        GroupId::ReadOnlyTools,
        &[
            S::ClaudeReadOnlyTools,
            S::PiReadOnlyTools,
            S::MuseReadOnlyTools,
        ],
    ),
];

const ENVIRONMENT: &[Group] = &[group(GroupId::YourVariables, &[S::Environment])];

const GIT: &[Group] = &[
    group(
        GroupId::Branches,
        &[
            S::BranchPrefixSource,
            S::BranchPrefixCustom,
            S::RenameWorkspaceOnBranch,
        ],
    ),
    group(GroupId::Commits, &[S::CoAuthorEnsemblr]),
    group(GroupId::Push, &[S::SetUpstreamOnPush]),
    group(
        GroupId::AfterMerge,
        &[S::ArchiveAfterMerge, S::UpdateBaseAfterMerge],
    ),
    group(GroupId::Archive, &[S::DeleteLocalBranchOnArchive]),
];

const APPEARANCE: &[Group] = &[
    group(GroupId::Theme, &[S::Theme]),
    group(GroupId::Colour, &[S::AccessibleColors, S::IncreaseContrast]),
    group(GroupId::Motion, &[S::ReduceMotion]),
    group(
        GroupId::Code,
        &[S::CodeTheme, S::MonoFont, S::CodeLigatures],
    ),
    group(GroupId::Timeline, &[S::MarkdownStyle, S::LoadImagesFromWeb]),
    group(
        GroupId::Terminal,
        &[
            S::TerminalFont,
            S::TerminalFontSize,
            S::TerminalScrollbackMb,
        ],
    ),
];

const INTEGRATIONS: &[Group] = &[group(
    GroupId::Dictation,
    &[S::DictationEnabled, S::DictationSpeechModel],
)];

const DIAGNOSTICS: &[Group] = &[group(GroupId::SetupWizard, &[S::OnboardingCompletedAt])];

const EXPERIMENTAL: &[Group] = &[group(
    GroupId::Experimental,
    &[S::AutoRunAfterSetup, S::DeveloperMode],
)];

/// `pane`'s groups, top to bottom. The Repository panes are A's and list
/// none here, as Shortcuts, which shows the command table.
pub(crate) const fn groups(pane: Pane) -> &'static [Group] {
    match pane {
        Pane::General => GENERAL,
        Pane::Models => MODELS,
        Pane::Harnesses => HARNESSES,
        Pane::Environment => ENVIRONMENT,
        Pane::Git => GIT,
        Pane::Appearance => APPEARANCE,
        Pane::Integrations => INTEGRATIONS,
        Pane::Diagnostics => DIAGNOSTICS,
        Pane::Experimental => EXPERIMENTAL,
        Pane::Automations
        | Pane::RepoAutomations
        | Pane::Memory
        | Pane::RepoMemory
        | Pane::About
        | Pane::Environments
        | Pane::Shortcuts
        | Pane::RepoEnvironment
        | Pane::RepoSecrets
        | Pane::RepoIssues
        | Pane::RepoGit
        | Pane::RepoScripts
        | Pane::RepoSettingsFile
        | Pane::RepoActions
        | Pane::RepoSecurity => &[],
    }
}

/// `pane`'s group `id`'s settings.
pub(crate) fn settings_of(pane: Pane, id: GroupId) -> &'static [S] {
    groups(pane)
        .iter()
        .find(|group| group.id == id)
        .map_or(&[], |group| group.settings)
}

/// The variables Ensemblr documents that a user may set, and whether each
/// is a secret (Ensemblr 0.2's guide 11 catalogue).
pub(crate) const DOCUMENTED: &[(&str, bool)] = &[
    ("PI_CODING_AGENT_DIR", false),
    ("HTTP_PROXY", true),
    ("HTTPS_PROXY", true),
    ("ALL_PROXY", true),
    ("NO_PROXY", false),
    ("OPENAI_API_KEY", true),
    ("ANTHROPIC_API_KEY", true),
    ("GOOGLE_API_KEY", true),
    ("GEMINI_API_KEY", true),
    ("GROQ_API_KEY", true),
    ("MISTRAL_API_KEY", true),
    ("OPENROUTER_API_KEY", true),
    ("VERCEL_AI_GATEWAY_API_KEY", true),
    ("DEBUG", false),
    ("CI", false),
];

/// The variables Ensemblr sets in every Workspace; nobody else may.
pub(crate) const RESERVED: &[&str] = &[
    ensemblr_core::env::WORKSPACE_NAME,
    ensemblr_core::env::WORKSPACE_PATH,
    ensemblr_core::env::ROOT_PATH,
    ensemblr_core::env::DEFAULT_BRANCH,
    ensemblr_core::env::PORT,
];

/// Whether `name`'s value is a secret: the catalogue says so, or the name
/// looks like one.
pub(crate) fn is_secret(name: &str) -> bool {
    if let Some((_, secret)) = DOCUMENTED.iter().find(|(known, _)| *known == name) {
        return *secret;
    }
    let upper = name.to_ascii_uppercase();
    [
        "TOKEN",
        "KEY",
        "SECRET",
        "PASSWORD",
        "PASSWD",
        "CREDENTIAL",
        "PRIVATE",
        "AUTH",
    ]
    .iter()
    .any(|word| upper.contains(word))
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use ensemblr_core::config::spec::{HIDDEN, SettingId};

    use super::groups;
    use crate::model::settings::Pane;

    #[test]
    fn settings_rows_cover_every_spec() {
        let mut found: BTreeMap<SettingId, Vec<String>> = BTreeMap::new();
        for pane in Pane::YOU {
            for group in groups(pane) {
                for id in group.settings {
                    found
                        .entry(*id)
                        .or_default()
                        .push(format!("{pane:?}/{:?}", group.id));
                }
            }
        }
        for (id, _) in HIDDEN {
            found.entry(*id).or_default().push("HIDDEN".to_owned());
        }
        for id in SettingId::ALL {
            let places = found.get(id).cloned().unwrap_or_default();
            assert_eq!(places.len(), 1, "{} is in {places:?}", id.key());
        }
    }
}
