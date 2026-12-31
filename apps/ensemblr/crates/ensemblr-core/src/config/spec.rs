//! Every `config.json` key the Settings window shows, edits or keeps aside
//! (phase 15, ADR 0107): one [`SettingId`] per leaf of `app` in
//! `apps/ensemblr/schemas/config.schema.json`, plus `environment`,
//! `security.permissionMode` and the three Harnesses' executables in
//! `repositoryDefaults`, which the Harnesses pane sets (phase 15 Q27).
//! [`SPECS`] says each one's kind, default and what agents may do with it
//! (phase 12's `update_app_settings`).
//!
//! The rest of the file is not a setting here: `$schema` and
//! `schemaVersion` gate the file, `managed` locks keys, `ui.theme` is
//! [`SettingId::Theme`]'s legacy fallback, and the other
//! `repositoryDefaults` keys and `repositoryRules` are the Repo panes'
//! read-only User default layer (phase 15 Q25).

use ensemblr_base::SpeechModelId;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// Declares [`SettingId`] with each id's dotted key, which is also its
/// serde name, so the two can't drift apart.
macro_rules! settings {
    ($($(#[doc = $doc:literal])* $id:ident = $key:literal,)*) => {
        /// One setting, by its dotted key in `config.json`.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        pub enum SettingId {
            $($(#[doc = $doc])* #[serde(rename = $key)] $id,)*
        }

        impl SettingId {
            /// Every setting, in the table's order.
            pub const ALL: &[Self] = &[$(Self::$id,)*];

            /// Its dotted key: `app.general.sendShortcut`.
            #[must_use]
            pub const fn key(self) -> &'static str {
                match self {
                    $(Self::$id => $key,)*
                }
            }
        }
    };
}

settings! {
    /// The composer sends on ↵, or on ⌘↵ (Ctrl+↵ on Linux).
    SendShortcut = "app.general.sendShortcut",
    /// What a message sent while a turn runs does.
    FollowUpBehavior = "app.general.followUpBehavior",
    /// The language the app's UI is in: the system's, or one of the three
    /// it ships in (ADR 0212). Agents answer in the conversation's language,
    /// whatever this says.
    Language = "app.general.language",
    /// Notifications when an agent needs the user.
    DesktopNotifications = "app.general.desktopNotifications",
    /// A sound with them.
    NotificationSound = "app.general.notificationSound",
    /// Long pasted text becomes an attachment.
    AutoConvertLongText = "app.general.autoConvertLongText",
    /// The composer always shows the context window's use.
    AlwaysShowContextUsage = "app.general.alwaysShowContextUsage",
    /// Keep the computer awake while agents run.
    CaffeinateWhileRunning = "app.general.caffeinateWhileRunning",
    /// Install updates automatically.
    AutomaticUpdates = "app.general.automaticUpdates",
    /// Tool calls start collapsed or expanded.
    ToolCallCollapse = "app.general.toolCallCollapse",
    /// The model new Sessions open on; `null` for the Harness's default.
    DefaultModel = "app.models.defaultModel",
    /// Their thinking level; `null` for the model's.
    DefaultThinkingLevel = "app.models.defaultThinkingLevel",
    /// The model Review Sessions open on; `null` for the default model.
    ReviewModel = "app.models.reviewModel",
    /// Their thinking level.
    ReviewThinkingLevel = "app.models.reviewThinkingLevel",
    /// The model Session titles are made on; `null` for the default
    /// (new since Ensemblr 0.2, ADR 0147).
    TextGenerationModel = "app.models.textGenerationModel",
    /// Its thinking level; `null` for the model's quickest.
    TextGenerationThinkingLevel = "app.models.textGenerationThinkingLevel",
    /// The user's instructions added to every title prompt.
    TitleInstructions = "app.models.titleInstructions",
    /// Model ids the pickers leave out.
    HiddenModels = "app.models.hiddenModels",
    /// Model ids the user starred, in the order starred: the model
    /// picker's Favorites (ADR 0144).
    StarredModels = "app.models.starredModels",
    /// Agents may delegate to another Harness.
    AllowCrossRuntimeDelegation = "app.models.allowCrossRuntimeDelegation",
    /// Agents delegate on their own, or when asked.
    DelegationInitiative = "app.models.delegationInitiative",
    /// Which model plays which role in delegation.
    RoleAssignments = "app.models.roleAssignments",
    /// Claude Code delegates through Ensemblr's tabs or its own sub-agents.
    ClaudeSubagentMode = "app.providers.claudeSubagentMode",
    /// Pi tools the user trusts as read-only.
    PiReadOnlyTools = "app.providers.piReadOnlyTools",
    /// Claude Code MCP tools the user trusts as read-only.
    ClaudeReadOnlyTools = "app.providers.claudeReadOnlyTools",
    /// Muse Code MCP tools the user trusts as read-only.
    MuseReadOnlyTools = "app.providers.museReadOnlyTools",
    /// Whether Muse Code Sessions may run in Meta's Contributor mode.
    MuseContributorMode = "app.providers.museContributorMode",
    /// Where a new branch's prefix comes from.
    BranchPrefixSource = "app.git.branchPrefixSource",
    /// The prefix when the source is `custom`.
    BranchPrefixCustom = "app.git.branchPrefixCustom",
    /// Agents may name the Workspace and its branch.
    RenameWorkspaceOnBranch = "app.git.renameWorkspaceOnBranch",
    /// Archiving deletes the local branch.
    DeleteLocalBranchOnArchive = "app.git.deleteLocalBranchOnArchive",
    /// A merged pull request archives its Workspace.
    ArchiveAfterMerge = "app.git.archiveAfterMerge",
    /// A merge fast-forwards the local Base branch.
    UpdateBaseAfterMerge = "app.git.updateBaseAfterMerge",
    /// The first push sets the upstream.
    SetUpstreamOnPush = "app.git.setUpstreamOnPush",
    /// Agents' commits credit Ensemblr as a co-author.
    CoAuthorEnsemblr = "app.git.coAuthorEnsemblr",
    /// Light, dark or the system's.
    Theme = "app.appearance.theme",
    /// The colour-blind palette.
    AccessibleColors = "app.appearance.accessibleColors",
    /// Stronger borders and text, opaque chrome (new since Ensemblr 0.2).
    IncreaseContrast = "app.appearance.increaseContrast",
    /// No animations (new since Ensemblr 0.2).
    ReduceMotion = "app.appearance.reduceMotion",
    /// The code theme's family.
    CodeTheme = "app.appearance.codeTheme",
    /// The code font.
    MonoFont = "app.appearance.monoFont",
    /// Ligatures in code.
    CodeLigatures = "app.appearance.codeLigatures",
    /// How Markdown in the timeline is set.
    MarkdownStyle = "app.appearance.markdownStyle",
    /// The daemon fetches the pictures answers link to over https (new since
    /// Ensemblr 0.2, ADR 0132).
    LoadImagesFromWeb = "app.appearance.loadImagesFromWeb",
    /// The terminal's font.
    TerminalFont = "app.appearance.terminalFont",
    /// Its size.
    TerminalFontSize = "app.appearance.terminalFontSize",
    /// Its scrollback, in MB.
    TerminalScrollbackMb = "app.appearance.terminalScrollbackMb",
    /// The composer shows the microphone, which dictates on this Machine
    /// (ADR 0142).
    DictationEnabled = "app.dictation.enabled",
    /// The speech model dictation transcribes with (ADR 0289).
    DictationSpeechModel = "app.dictation.speechModel",
    /// Ensemblr 0.2's built-in Concierge, which the Concierge Bridge
    /// replaces (ADR 0112).
    ConciergeProvider = "app.concierge.provider",
    /// Its model.
    ConciergeModel = "app.concierge.model",
    /// Its thinking level.
    ConciergeThinkingLevel = "app.concierge.thinkingLevel",
    /// When it clears its context.
    ConciergeAutoClearAtPercent = "app.concierge.autoClearAtPercent",
    /// Run scripts start once setup finishes.
    AutoRunAfterSetup = "app.experimental.autoRunAfterSetup",
    /// Diagnostics shows what developers need.
    DeveloperMode = "app.experimental.developerMode",
    /// The compute queue is on.
    QueueEnabled = "app.computeQueue.enabled",
    /// How many heavy commands run at once.
    QueueConcurrency = "app.computeQueue.concurrency",
    /// Their niceness.
    QueueNiceness = "app.computeQueue.niceness",
    /// More patterns that count as heavy.
    QueueExtraPatterns = "app.computeQueue.extraPatterns",
    /// Patterns that never count as heavy.
    QueueExemptPatterns = "app.computeQueue.exemptPatterns",
    /// When the first-run wizard finished; `null` shows it again.
    OnboardingCompletedAt = "app.onboarding.completedAt",
    /// Variables every agent, run script and terminal gets.
    Environment = "environment",
    /// The lowest layer of every Workspace's Permission mode.
    PermissionMode = "security.permissionMode",
    /// The `claude` to run instead of `PATH`'s.
    ClaudeExecutablePath = "repositoryDefaults.claudeExecutablePath",
    /// The `codex` to run instead of `PATH`'s.
    CodexExecutablePath = "repositoryDefaults.codexExecutablePath",
    /// The `pi` to run instead of `PATH`'s.
    PiExecutablePath = "repositoryDefaults.piExecutablePath",
    /// The `muse` to run instead of `PATH`'s.
    MuseExecutablePath = "repositoryDefaults.museExecutablePath",
}

impl SettingId {
    /// The setting whose dotted key is `key`.
    #[must_use]
    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|id| id.key() == key)
    }

    /// Its key's segments: `["app", "general", "sendShortcut"]`.
    pub fn segments(self) -> impl Iterator<Item = &'static str> {
        self.key().split('.')
    }

    /// Its entry in [`SPECS`], which lists every id; a test holds it.
    #[must_use]
    pub fn spec(self) -> Option<&'static Spec> {
        SPECS.iter().find(|spec| spec.id == self)
    }
}

/// The kind of value a setting takes, which picks its control and how
/// [`super::patch::validate`] checks it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    /// `true` or `false`.
    Bool,
    /// One of these strings.
    Choice(&'static [&'static str]),
    /// A whole number in a range.
    Int {
        /// The smallest.
        min: i64,
        /// The largest.
        max: i64,
    },
    /// A number in a range.
    Fraction {
        /// The smallest.
        min: f64,
        /// The largest.
        max: f64,
    },
    /// Any string.
    Text,
    /// A string, or `null`.
    OptText,
    /// An absolute URI.
    Uri,
    /// An RFC 3339 date and time, or `null`.
    DateTime,
    /// A list of strings.
    Strings,
    /// Variable names to strings.
    EnvMap,
    /// A model id from the catalogue, or `null`.
    ModelId,
    /// A thinking level of the chosen model, or `null`.
    ThinkingId,
    /// `roleAssignments`' list of `{ modelId, roles, runtime }`.
    RoleAssignments,
    /// Tool names; with `mcp_only`, only `mcp__<server>__<tool>` and `Skill`.
    ToolNames {
        /// Only MCP tools, and `Skill`, count.
        mcp_only: bool,
    },
    /// An executable's absolute path; absent means `PATH`'s.
    Executable,
}

/// What agents may do with a setting through phase 12's
/// `get_app_settings` and `update_app_settings`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentAccess {
    /// Read it and change it.
    ReadWrite,
    /// Read it only.
    Read,
    /// Neither: it may hold secrets, or it is the user's alone.
    None,
}

/// One setting's kind, default and agent access.
#[derive(Debug, Clone, Copy)]
pub struct Spec {
    /// Which.
    pub id: SettingId,
    /// Its kind.
    pub kind: Kind,
    /// Its built-in value, the schema's `default`; `null` for none.
    pub default: fn() -> Value,
    /// What agents may do with it.
    pub agent: AgentAccess,
}

/// A shorthand for the table's entries.
const fn spec(id: SettingId, kind: Kind, default: fn() -> Value, agent: AgentAccess) -> Spec {
    Spec {
        id,
        kind,
        default,
        agent,
    }
}

const ON: fn() -> Value = || Value::Bool(true);
const OFF: fn() -> Value = || Value::Bool(false);
const NULL: fn() -> Value = || Value::Null;
const EMPTY_LIST: fn() -> Value = || json!([]);
const SYSTEM: fn() -> Value = || json!("system");
const MONO: fn() -> Value = || json!("JetBrainsMono Nerd Font Mono");
const SPEECH_MODELS: &[&str] = &[
    SpeechModelId::CohereTranscribe2Nano.word(),
    SpeechModelId::WhisperBaseEn.word(),
];
const ON_OFF: &[&str] = &["system", "on", "off"];
const THEMES: &[&str] = &["system", "light", "dark"];
const MODES: &[&str] = &["workspace-trusted", "approval-required", "read-only"];

use AgentAccess::{None as Hidden, Read, ReadWrite};
use Kind::{Bool, Choice, Strings};
use SettingId as S;

/// Every setting, in [`SettingId::ALL`]'s order: the schema's defaults,
/// and phase 12's rule that agents never change the compute queue, the
/// read-only tool lists or the environment.
pub const SPECS: &[Spec] = &[
    spec(
        S::SendShortcut,
        Choice(&["enter", "mod+enter"]),
        || json!("enter"),
        ReadWrite,
    ),
    spec(
        S::FollowUpBehavior,
        Choice(&["steer", "queue", "block"]),
        || json!("steer"),
        ReadWrite,
    ),
    spec(
        S::Language,
        Choice(&[
            "system", "en", "de", "es", "fr", "it", "ru", "el", "ja", "ko", "zh-Hans", "zh-Hant",
        ]),
        SYSTEM,
        ReadWrite,
    ),
    spec(S::DesktopNotifications, Bool, ON, ReadWrite),
    spec(S::NotificationSound, Bool, ON, ReadWrite),
    spec(S::AutoConvertLongText, Bool, ON, ReadWrite),
    spec(S::AlwaysShowContextUsage, Bool, ON, ReadWrite),
    spec(S::CaffeinateWhileRunning, Bool, OFF, ReadWrite),
    spec(S::AutomaticUpdates, Bool, ON, Read),
    spec(
        S::ToolCallCollapse,
        Choice(&["collapsed", "expanded"]),
        || json!("collapsed"),
        ReadWrite,
    ),
    spec(S::DefaultModel, Kind::ModelId, NULL, ReadWrite),
    spec(S::DefaultThinkingLevel, Kind::ThinkingId, NULL, ReadWrite),
    spec(S::ReviewModel, Kind::ModelId, NULL, ReadWrite),
    spec(S::ReviewThinkingLevel, Kind::ThinkingId, NULL, ReadWrite),
    spec(S::TextGenerationModel, Kind::ModelId, NULL, ReadWrite),
    spec(
        S::TextGenerationThinkingLevel,
        Kind::ThinkingId,
        NULL,
        ReadWrite,
    ),
    spec(S::TitleInstructions, Kind::Text, || json!(""), ReadWrite),
    spec(S::HiddenModels, Strings, EMPTY_LIST, ReadWrite),
    spec(S::StarredModels, Strings, EMPTY_LIST, ReadWrite),
    spec(S::AllowCrossRuntimeDelegation, Bool, OFF, ReadWrite),
    spec(
        S::DelegationInitiative,
        Choice(&["automatic", "on-request"]),
        || json!("automatic"),
        ReadWrite,
    ),
    spec(
        S::RoleAssignments,
        Kind::RoleAssignments,
        EMPTY_LIST,
        ReadWrite,
    ),
    spec(
        S::ClaudeSubagentMode,
        Choice(&["ensemblr", "native"]),
        || json!("ensemblr"),
        ReadWrite,
    ),
    spec(
        S::PiReadOnlyTools,
        Kind::ToolNames { mcp_only: false },
        EMPTY_LIST,
        Read,
    ),
    spec(
        S::ClaudeReadOnlyTools,
        Kind::ToolNames { mcp_only: true },
        EMPTY_LIST,
        Read,
    ),
    spec(
        S::MuseReadOnlyTools,
        Kind::ToolNames { mcp_only: true },
        EMPTY_LIST,
        Read,
    ),
    spec(
        S::MuseContributorMode,
        Choice(&["off", "as_in_muse"]),
        || json!("as_in_muse"),
        Read,
    ),
    spec(
        S::BranchPrefixSource,
        Choice(&["github-username", "custom", "none"]),
        || json!("github-username"),
        ReadWrite,
    ),
    spec(S::BranchPrefixCustom, Kind::Text, || json!(""), ReadWrite),
    spec(S::RenameWorkspaceOnBranch, Bool, ON, ReadWrite),
    spec(S::DeleteLocalBranchOnArchive, Bool, OFF, ReadWrite),
    spec(S::ArchiveAfterMerge, Bool, OFF, ReadWrite),
    spec(S::UpdateBaseAfterMerge, Bool, ON, ReadWrite),
    spec(S::SetUpstreamOnPush, Bool, ON, ReadWrite),
    spec(S::CoAuthorEnsemblr, Bool, ON, ReadWrite),
    spec(S::Theme, Choice(THEMES), SYSTEM, ReadWrite),
    spec(
        S::AccessibleColors,
        Choice(&["default", "protanopia", "deuteranopia", "tritanopia"]),
        || json!("default"),
        ReadWrite,
    ),
    spec(S::IncreaseContrast, Choice(ON_OFF), SYSTEM, ReadWrite),
    spec(S::ReduceMotion, Choice(ON_OFF), SYSTEM, ReadWrite),
    spec(
        S::CodeTheme,
        Choice(&[
            "catppuccin-mocha",
            "catppuccin-latte",
            "github-dark",
            "github-light",
            "one-dark-pro",
            "solarized-dark",
        ]),
        || json!("catppuccin-mocha"),
        ReadWrite,
    ),
    spec(S::MonoFont, Kind::Text, MONO, ReadWrite),
    spec(S::CodeLigatures, Bool, ON, ReadWrite),
    spec(
        S::MarkdownStyle,
        Choice(&["default", "compact", "prose"]),
        || json!("default"),
        ReadWrite,
    ),
    spec(S::LoadImagesFromWeb, Bool, ON, ReadWrite),
    spec(S::TerminalFont, Kind::Text, MONO, ReadWrite),
    spec(
        S::TerminalFontSize,
        Kind::Int { min: 8, max: 24 },
        || json!(12),
        ReadWrite,
    ),
    spec(
        S::TerminalScrollbackMb,
        Kind::Int { min: 1, max: 200 },
        || json!(10),
        ReadWrite,
    ),
    spec(S::DictationEnabled, Bool, ON, Read),
    spec(
        S::DictationSpeechModel,
        Choice(SPEECH_MODELS),
        || json!(SpeechModelId::default().word()),
        Read,
    ),
    spec(
        S::ConciergeProvider,
        Choice(&["pi", "claude"]),
        || json!("pi"),
        Read,
    ),
    spec(S::ConciergeModel, Kind::ModelId, NULL, Read),
    spec(S::ConciergeThinkingLevel, Kind::ThinkingId, NULL, Read),
    spec(
        S::ConciergeAutoClearAtPercent,
        Kind::Fraction { min: 0.0, max: 1.0 },
        || json!(0.8),
        Read,
    ),
    spec(S::AutoRunAfterSetup, Bool, OFF, ReadWrite),
    spec(S::DeveloperMode, Bool, OFF, ReadWrite),
    spec(S::QueueEnabled, Bool, ON, Read),
    spec(
        S::QueueConcurrency,
        Kind::Int { min: 1, max: 16 },
        || json!(1),
        Read,
    ),
    spec(
        S::QueueNiceness,
        Kind::Int { min: 0, max: 19 },
        || json!(10),
        Read,
    ),
    spec(S::QueueExtraPatterns, Strings, EMPTY_LIST, Read),
    spec(S::QueueExemptPatterns, Strings, EMPTY_LIST, Read),
    spec(S::OnboardingCompletedAt, Kind::DateTime, NULL, Read),
    spec(S::Environment, Kind::EnvMap, || json!({}), Hidden),
    spec(
        S::PermissionMode,
        Choice(MODES),
        || json!("workspace-trusted"),
        Read,
    ),
    spec(S::ClaudeExecutablePath, Kind::Executable, NULL, Read),
    spec(S::CodexExecutablePath, Kind::Executable, NULL, Read),
    spec(S::PiExecutablePath, Kind::Executable, NULL, Read),
    spec(S::MuseExecutablePath, Kind::Executable, NULL, Read),
];

/// Settings a later build removed (ADR 0141): an old `config.json` that
/// still sets one loads without a diagnostic, and nothing reads it.
pub const RETIRED: &[&str] = &[
    "app.experimental.architectureDiagram",
    "app.experimental.tuiHarnesses",
    // Dictation through an OpenAI-compatible endpoint, retired when it moved
    // onto this Machine (ADR 0142).
    "app.dictation.baseUrl",
    "app.dictation.model",
    "app.dictation.language",
    // The system's title bar on Linux: Ensemblr ships only its own frame.
    "app.appearance.titleBar",
];

/// Why a setting has no row in the Settings window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HiddenWhy {
    /// Ensemblr 0.2's built-in Concierge; the Concierge Bridge replaces it
    /// (ADR 0112).
    ConciergeBridge,
    /// The model picker's stars set it, where the models are (ADR 0144).
    ModelPicker,
}

/// The settings kept on every write but given no row, each with why
/// (phase 15 Q13).
pub const HIDDEN: &[(SettingId, HiddenWhy)] = &[
    (S::ConciergeProvider, HiddenWhy::ConciergeBridge),
    (S::ConciergeModel, HiddenWhy::ConciergeBridge),
    (S::ConciergeThinkingLevel, HiddenWhy::ConciergeBridge),
    (S::ConciergeAutoClearAtPercent, HiddenWhy::ConciergeBridge),
    (S::StarredModels, HiddenWhy::ModelPicker),
];

#[cfg(test)]
mod tests {
    use super::{SPECS, SettingId};

    #[test]
    fn the_specs_list_every_setting_once_in_order() {
        let listed: Vec<SettingId> = SPECS.iter().map(|spec| spec.id).collect();
        assert_eq!(listed, SettingId::ALL);
        for id in SettingId::ALL {
            assert_eq!(id.spec().map(|spec| spec.id), Some(*id));
        }
    }

    #[test]
    fn a_setting_is_written_as_its_dotted_key() {
        for id in SettingId::ALL {
            assert_eq!(
                serde_json::to_value(id).ok(),
                Some(serde_json::Value::from(id.key()))
            );
            assert_eq!(SettingId::from_key(id.key()), Some(*id));
        }
    }
}
