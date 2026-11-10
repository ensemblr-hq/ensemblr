//! Every You pane's row labels, descriptions and group titles, and the
//! badges' words (phase 15, Builder C).

use ensemblr_core::config::spec::{Kind, SettingId as S};
use ensemblr_core::product::Product;
use ensemblr_core::setup::SettingsPane;
use ensemblr_core::{DiagnosticCode, Format, ValueKind};

use crate::model::settings::panes::GroupId;
use crate::model::settings::rows::{Badge, Off, RowModel};

/// What a pane is for, under its title.
pub(crate) const fn pane_line(pane: SettingsPane) -> &'static str {
    match pane {
        SettingsPane::General => "How the composer, notifications and agents behave.",
        SettingsPane::Models => {
            "The models new Sessions and reviews start on, and the one that names Chat tabs."
        }
        SettingsPane::Harnesses => "The agent programs Ensemblr runs for you.",
        SettingsPane::Environment => "Variables every agent, Run script and terminal gets.",
        SettingsPane::Git => "How Workspaces name, push and clean up their branches.",
        SettingsPane::Appearance => "Theme, colour, motion, code and the terminal.",
        SettingsPane::Integrations => "Dictation and the services Ensemblr connects to.",
        SettingsPane::Diagnostics => "Whether everything Ensemblr needs is in place.",
        SettingsPane::Shortcuts => "Every command's keys. Shortcuts can't be changed yet.",
        SettingsPane::Experimental => "Features still taking shape.",
        SettingsPane::RepoEnvironment => "This Project's variables, shared and your own.",
        SettingsPane::RepoSecrets => "The secrets this Project's agents get.",
        SettingsPane::RepoGit => "How this Project's Workspaces branch, push and merge.",
        SettingsPane::RepoScripts => "The commands this Project's Workspaces run.",
        SettingsPane::RepoSettingsFile => {
            "The Project's settings file and edits not on a branch yet."
        }
        SettingsPane::RepoActions => "The extra instructions agents get for each action.",
        SettingsPane::RepoSecurity => "How freely this Project's agents act.",
    }
}

/// Each group's title.
const GROUPS: &[(GroupId, &str)] = &[
    (GroupId::Composer, "Composer"),
    (GroupId::Timeline, "Timeline"),
    (GroupId::Language, "Language"),
    (GroupId::Notifications, "Notifications"),
    (GroupId::Power, "Power"),
    (GroupId::Updates, "Updates"),
    (GroupId::ComputeQueue, "Compute queue"),
    (GroupId::Agents, "Agents"),
    (GroupId::Storage, "Storage"),
    (GroupId::Startup, "Startup"),
    (GroupId::Version, "Version"),
    (GroupId::NewSessions, "New Sessions"),
    (GroupId::Review, "Review"),
    (GroupId::TextGeneration, "Text generation"),
    (GroupId::Visibility, "Visibility"),
    (GroupId::Delegation, "Delegation"),
    (GroupId::Executable, "Program"),
    (GroupId::SubAgents, "Sub-agents"),
    (GroupId::ReadOnlyTools, "Read-only tools"),
    (GroupId::YourVariables, "Your variables"),
    (GroupId::Branches, "Branches"),
    (GroupId::Archive, "Archive"),
    (GroupId::AfterMerge, "After merge"),
    (GroupId::Push, "Push"),
    (GroupId::Commits, "Commits"),
    (GroupId::Theme, "Interface"),
    (GroupId::Colour, "Colour"),
    (GroupId::Motion, "Motion"),
    (GroupId::Code, "Code"),
    (GroupId::Terminal, "Terminal"),
    (GroupId::Dictation, "Dictation"),
    (GroupId::SetupWizard, "Setup wizard"),
    (GroupId::Experimental, "Experiments"),
];

/// A group's title.
pub(crate) fn group(id: GroupId) -> &'static str {
    GROUPS
        .iter()
        .find(|(group, _)| *group == id)
        .map_or("", |(_, title)| title)
}

/// A group's line under its title, where it needs one.
pub(crate) const fn group_line(id: GroupId) -> Option<&'static str> {
    match id {
        GroupId::ComputeQueue => {
            Some("Runs heavy commands agents start one at a time, so the computer stays usable.")
        }
        GroupId::Visibility => Some("Hidden models stay out of the pickers."),
        GroupId::ReadOnlyTools => {
            Some("Tools you trust to only read, so agents may use them without asking.")
        }
        GroupId::Colour => Some("Only the status and diff colours change; shapes stay."),
        _ => None,
    }
}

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

/// A badge's words.
pub(crate) const fn badge(badge: Badge) -> &'static str {
    match badge {
        Badge::Config => "config.json",
        Badge::Locked => "Locked",
        Badge::SettingsToml => "settings.toml",
        Badge::Personal => "Personal",
        Badge::UserDefault => "User default",
        Badge::WorktreeInclude => ".worktreeinclude",
        Badge::Environment => "Environment",
    }
}

/// Why a row's control is off, in its tooltip.
pub(crate) const fn off(off: Off) -> &'static str {
    match off {
        Off::Unparseable => "config.json doesn't parse, so changes can't be saved.",
        Off::Disconnected => "Ensemblr isn't connected to its daemon.",
        Off::Locked => "Your organisation manages this setting.",
        Off::Inert => "Ensemblr doesn't use this setting yet. Its value in config.json is kept.",
        Off::NeedsAnother => "Turn on the setting above first.",
    }
}

/// The tooltip of the mark after a label whose value config.json sets.
pub(crate) const SET_IN_CONFIG: &str = "Set in config.json";

/// What an inert setting shows in place of its control.
pub(crate) const INERT: &str = "Not available yet";

/// The tooltips on a number's − and + buttons.
pub(crate) const LESS: &str = "Decrease";
pub(crate) const MORE: &str = "Increase";

/// A list with nothing in it.
pub(crate) const NONE: &str = "None";

/// The text button under a row with a bad value, and in the block error.
pub(crate) const OPEN_CONFIG: &str = "Open config.json";

/// The block error's second action.
pub(crate) const CHECK_AGAIN: &str = "Check again";

/// The nav's way out.
pub(crate) const BACK: &str = "Back";

/// The nav's groups.
pub(crate) const YOU: &str = "You";

/// The Repository group's heading.
pub(crate) const REPOSITORY: &str = "Repository";

/// The Project picker before one is picked.
pub(crate) const PICK_PROJECT: &str = "Choose a Project";

/// The Project picker with no Project at all.
pub(crate) const NO_PROJECTS: &str = "No Projects yet";

/// What the block error says while `config.json` doesn't parse:
/// `when` is the last good copy's time, if any.
pub(crate) fn unparseable(line: u32, column: u32, when: Option<&str>) -> String {
    let using = when.map_or_else(
        || "Using the built-in values".to_owned(),
        |when| format!("Using the values from {when}"),
    );
    format!(
        "config.json doesn't parse (line {line}, column {column}). {using}; changes can't be \
         saved until it's fixed."
    )
}

/// What a row with an ignored value says: `found` as the file has it,
/// `using` the value in its place.
pub(crate) fn ignored(found: &str, problem: &str, using: &str) -> String {
    format!("Ignored {found}: {problem}. Using {using}.")
}

/// What a row says of the value the file has that was ignored: "Ignored
/// "blue": expected Match system, Light or Dark. Using Match system."
pub(crate) fn diagnostic(row: &RowModel) -> Option<String> {
    let diagnostic = row.diagnostic.as_ref()?;
    let found = diagnostic
        .found
        .as_ref()
        .map_or_else(|| "the value".to_owned(), ToString::to_string);
    let problem = problem(row.id, &diagnostic.diagnostic.code);
    let using = row.text().map_or_else(
        || row.value.to_string(),
        |text| match option(row.id, text) {
            "" => format!("\"{text}\""),
            name => name.to_owned(),
        },
    );
    Some(ignored(&found, &problem, &using))
}

/// Why a value was ignored, for `id`.
fn problem(id: S, code: &DiagnosticCode) -> String {
    match code {
        DiagnosticCode::InvalidValue => match id.spec().map(|spec| spec.kind) {
            Some(Kind::Choice(values)) => {
                let names: Vec<&str> = values
                    .iter()
                    .map(|value| option(id, value))
                    .filter(|name| !name.is_empty())
                    .collect();
                format!("expected {}", either(&names))
            }
            _ => "it isn't a value this setting takes".to_owned(),
        },
        DiagnosticCode::OutOfRange { min, max } => format!("expected a number from {min} to {max}"),
        DiagnosticCode::WrongType { expected } => format!(
            "expected {}",
            match expected {
                ValueKind::String => "text",
                ValueKind::Boolean => "true or false",
                ValueKind::Number => "a number",
                ValueKind::Array => "a list",
                ValueKind::Table => "an object",
            }
        ),
        DiagnosticCode::BadFormat { format } => format!(
            "expected {}",
            match format {
                Format::Uri => "a web address",
                Format::DateTime => "a date and time",
                Format::EnvName => "a variable name",
            }
        ),
        DiagnosticCode::LockedWithoutValue => {
            "it's locked, but the managed layer gives no value".to_owned()
        }
        DiagnosticCode::ToolNotMcp => "expected an MCP tool name, mcp__server__tool".to_owned(),
        DiagnosticCode::EmptyValue => "it's empty".to_owned(),
        DiagnosticCode::Unparseable { .. }
        | DiagnosticCode::UnsupportedSchemaVersion { .. }
        | DiagnosticCode::UnknownKey
        | DiagnosticCode::MissingRequired { .. }
        | DiagnosticCode::RunScriptWithoutCommand
        | DiagnosticCode::SecondDefault => "it isn't a value this setting takes".to_owned(),
    }
}

/// `names` as "A, B or C".
fn either(names: &[&str]) -> String {
    match names {
        [] => String::new(),
        [one] => (*one).to_owned(),
        [rest @ .., last] => format!("{} or {last}", rest.join(", ")),
    }
}

/// How long ago `at` was, at `now` (both in ms since the epoch): "a moment
/// ago", "12 minutes ago", "3 hours ago", "2 days ago".
pub(crate) fn ago(now: u64, at: u64) -> String {
    let minutes = now.saturating_sub(at) / 60_000;
    let (count, unit) = match minutes {
        0 => return "a moment ago".to_owned(),
        1..=59 => (minutes, "minute"),
        60..=1439 => (minutes / 60, "hour"),
        _ => (minutes / 1440, "day"),
    };
    format!("{count} {unit}{} ago", if count == 1 { "" } else { "s" })
}

#[cfg(test)]
mod tests {
    use super::{ago, either, models, unparseable};

    #[test]
    fn every_setting_has_a_label_and_every_choice_a_name() {
        use ensemblr_core::config::spec::{HIDDEN, Kind, SettingId};

        for pane in crate::model::settings::Pane::YOU {
            for group in crate::model::settings::panes::groups(pane) {
                assert!(!super::group(group.id).is_empty(), "{:?}", group.id);
            }
        }
        for id in SettingId::ALL {
            assert!(!super::label(*id).is_empty(), "{}", id.key());
            let hidden = HIDDEN.iter().any(|(hidden, _)| hidden == id);
            if let Some(Kind::Choice(values)) = id.spec().map(|spec| spec.kind)
                && !hidden
            {
                for value in values {
                    assert!(
                        !super::option(*id, value).is_empty(),
                        "{} {value}",
                        id.key()
                    );
                }
            }
        }
    }

    #[test]
    fn an_empty_model_list_with_no_filter_says_none_is_offered() {
        assert_eq!(models::no_match("  "), "No Harness offers a model yet.");
        assert_eq!(models::no_match(" opus "), "No model matches “opus”.");
    }

    #[test]
    fn times_read_as_words() {
        assert_eq!(ago(60_000, 30_000), "a moment ago");
        assert_eq!(ago(12 * 60_000, 0), "12 minutes ago");
        assert_eq!(ago(61 * 60_000, 0), "1 hour ago");
        assert_eq!(ago(3 * 1440 * 60_000, 0), "3 days ago");
    }

    #[test]
    fn choices_read_as_a_list() {
        assert_eq!(either(&["A"]), "A");
        assert_eq!(either(&["A", "B", "C"]), "A, B or C");
    }

    #[test]
    fn the_block_error_says_where_and_what_it_uses() {
        assert_eq!(
            unparseable(12, 4, Some("3 minutes ago")),
            "config.json doesn't parse (line 12, column 4). Using the values from 3 minutes \
             ago; changes can't be saved until it's fixed."
        );
    }
}

/// The folder picker's button, for the root.
pub(crate) const ROOT_PICK: &str = "Use as root";

/// A dialog's way out.
pub(crate) const CANCEL: &str = "Cancel";

/// The root confirmation's button.
pub(crate) const ROOT_USE: &str = "Use this root";

/// The root confirmation's title: `shown` is the folder, home as `~`.
pub(crate) fn root_title(shown: &str) -> String {
    format!("Use {shown} as the root?")
}

/// What changing the root does, and doesn't.
pub(crate) const ROOT_BODY: &str = "New projects and workspaces go there. Existing workspaces \
                                    stay where they are. Nothing is moved or deleted.";

/// The managed folders that already hold something there.
pub(crate) fn root_shared(dirs: &[ensemblr_core::root::ManagedDir]) -> String {
    let names: Vec<&str> = dirs.iter().map(|dir| dir.name()).collect();
    let one = names.len() == 1;
    format!(
        "The {} {} already {} files; Ensemblr only adds to {}.",
        either(&names),
        if one { "folder" } else { "folders" },
        if one { "has" } else { "have" },
        if one { "it" } else { "them" },
    )
}

/// The root row's label and its Change… button.
pub(crate) const ROOT: &str = "Root folder";

/// Under the root row.
pub(crate) const ROOT_LINE: &str = "Where new projects and workspaces are kept.";

/// The root row's button.
pub(crate) const CHANGE: &str = "Change…";

/// Why the root row is locked: this channel's environment variable sets
/// it.
pub(crate) fn root_from_environment() -> String {
    let variable = Product::built().channel.spec().environment.root;
    format!("Set by {variable}.")
}

/// The Startup row.
pub(crate) const OPEN_AT_LOGIN: &str = "Open at login";

/// Under it.
pub(crate) const OPEN_AT_LOGIN_LINE: &str = "Ensemblr starts in the tray when you log in.";

/// Why open at login can't be switched here.
pub(crate) const LOGIN_DECIDED_ELSEWHERE: &str = "Your system decides this.";

/// Under it, where a Nix configuration decides (ADR 0143).
pub(crate) const LOGIN_MANAGED_BY_NIX: &str = "Managed by your Nix configuration.";

/// What a locked setting is now.
pub(crate) const ON: &str = "On";

/// What a locked setting is now.
pub(crate) const OFF: &str = "Off";

/// The Version group's facts.
pub(crate) const VERSION: &str = "Version";

/// The build fact.
pub(crate) const BUILD: &str = "Build";

/// How Ensemblr was installed.
pub(crate) const INSTALLED: &str = "Installed";

/// The licence fact.
pub(crate) const LICENSE: &str = "Licence";

/// Copy, for the version.
pub(crate) const COPY: &str = "Copy";

/// A build's kind.
pub(crate) const fn build(debug: bool) -> &'static str {
    if debug { "Debug" } else { "Release" }
}

/// How the running program was installed.
pub(crate) const fn installed(kind: Install) -> &'static str {
    match kind {
        Install::AppImage => "AppImage",
        Install::Nix => "Nix",
        Install::MacApp => "Mac app",
        Install::Source => "Built from source",
    }
}

/// How the running program was installed, as General → Version says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Install {
    /// An AppImage.
    AppImage,
    /// A Nix package.
    Nix,
    /// The Mac app's bundle.
    MacApp,
    /// A build from this checkout.
    Source,
}

/// What Copy puts on the clipboard for the version.
pub(crate) fn version_line(version: &str, debug: bool, kind: Install) -> String {
    format!("Ensemblr {version} ({}, {})", build(debug), installed(kind))
}

/// Under the version's facts.
pub(crate) const NOTICES: &str =
    "Ensemblr is free software. The fonts, icons and libraries it ships keep their own licences.";

/// Models' words.
pub(crate) mod text_generation;

/// Delegation's roles.
pub(crate) mod roles;

pub(crate) mod models {
    use ensemblr_core::ThinkingLevel;

    /// The model picker's `null` for new sessions.
    pub(crate) const HARNESS_DEFAULT: &str = "Harness default";
    /// The review model picker's `null`.
    pub(crate) const SAME_AS_NEW: &str = "Same as new sessions";
    /// Under a model picker's `null`.
    pub(crate) const NONE_LINE: &str = "Each Harness starts on the model it prefers.";
    /// The thinking picker's `null`.
    pub(crate) const MODEL_DEFAULT: &str = "Model's default";
    /// Under it.
    pub(crate) const MODEL_DEFAULT_LINE: &str = "As much as the model thinks by default.";
    /// The visibility list's filter.
    pub(crate) const FILTER: &str = "Filter models";
    /// While the Harnesses list their models.
    pub(crate) const LOADING: &str = "Asking the Harnesses for their models…";
    /// A provider's Hide all.
    pub(crate) const HIDE_ALL: &str = "Hide all";
    /// A provider's Show all.
    pub(crate) const SHOW_ALL: &str = "Show all";
    /// Why the last visible model can't be hidden.
    pub(crate) const LAST_MODEL: &str = "At least one model stays visible.";

    /// No model matches `filter`; with no filter, no Harness offers one.
    pub(crate) fn no_match(filter: &str) -> String {
        match filter.trim() {
            "" => "No Harness offers a model yet.".to_owned(),
            filter => format!("No model matches “{filter}”."),
        }
    }

    /// A provider's name, from the catalogue's id.
    pub(crate) fn provider(id: &str) -> String {
        match id {
            "anthropic" => "Anthropic".to_owned(),
            "openai" => "OpenAI".to_owned(),
            "google" => "Google".to_owned(),
            "mistral" => "Mistral".to_owned(),
            "xai" => "xAI".to_owned(),
            "deepseek" => "DeepSeek".to_owned(),
            "openrouter" => "OpenRouter".to_owned(),
            "groq" => "Groq".to_owned(),
            "ollama" => "Ollama".to_owned(),
            other => other.to_owned(),
        }
    }

    /// A thinking level's name.
    pub(crate) const fn level(level: ThinkingLevel) -> &'static str {
        match level {
            ThinkingLevel::Low => "Low",
            ThinkingLevel::Medium => "Medium",
            ThinkingLevel::High => "High",
            ThinkingLevel::Xhigh => "Extra high",
            ThinkingLevel::Max => "Max",
        }
    }

    /// A stored level's name, as `config.json` writes it.
    pub(crate) fn level_of(word: &str) -> &'static str {
        ThinkingLevel::ALL
            .into_iter()
            .find(|level| level.word() == word)
            .map_or("Unknown", level)
    }
}

/// Harnesses' words.
pub(crate) mod harnesses {
    use ensemblr_client::Readiness;

    /// The program row.
    pub(crate) const PROGRAM: &str = "Executable";
    /// Under it, with no override: true whether or not it was found.
    pub(crate) const FROM_PATH: &str = "Looked for on your PATH.";
    /// Its button.
    pub(crate) const CHOOSE: &str = "Choose…";
    /// The file picker's button.
    pub(crate) const CHOOSE_PROMPT: &str = "Use this program";
    /// Back to PATH's.
    pub(crate) const RESET: &str = "Reset";

    /// Under the program row with an override.
    pub(crate) fn overridden(path: &str) -> String {
        format!("{path}, from config.json.")
    }

    /// A Harness's readiness, in its pill.
    pub(crate) const fn readiness(readiness: &Readiness) -> &'static str {
        match readiness {
            Readiness::Ready {
                untested: false, ..
            } => "Ready",
            Readiness::Ready { untested: true, .. } => crate::strings::setup::UNTESTED,
            Readiness::Unprobed => "Checking",
            Readiness::NotInstalled => "Not installed",
            Readiness::NotExecutable { .. } => "Can't run",
            Readiness::VersionUnreadable => "Version unreadable",
            Readiness::NotSignedIn => "Not signed in",
            Readiness::NoModels => "No models",
            Readiness::ProbeTimedOut => "Didn't answer",
        }
    }
}

/// Diagnostics' words.
pub(crate) mod diagnostics {
    /// The checks' section.
    pub(crate) const SETUP: &str = "Setup";
    /// Under it, when a Harness is ready.
    pub(crate) const READY: &str = "Ensemblr is ready: at least one Harness runs.";
    /// Under it, when none is.
    pub(crate) const NOT_READY: &str = "No Harness runs yet. Each check below says how to fix it.";
    /// Before the first report.
    pub(crate) const CHECKING: &str = "Checking what Ensemblr needs…";
    /// The daemon's section.
    pub(crate) const DAEMON: &str = "Daemon";
    /// Its version.
    pub(crate) const DAEMON_VERSION: &str = "Version";
    /// A fact not known yet.
    pub(crate) const UNKNOWN: &str = "Not known yet";
    /// `config.json`'s place.
    pub(crate) const CONFIG_FILE: &str = "Settings file";
    /// The root.
    pub(crate) const ROOT: &str = "Root folder";
    /// The protocol, in developer mode.
    pub(crate) const PROTOCOL: &str = "Protocol";
    /// Copy diagnostics bundle.
    pub(crate) const COPY_BUNDLE: &str = "Copy diagnostics bundle";
    /// Compact store, first click.
    pub(crate) const COMPACT: &str = "Compact store…";
    /// Second click.
    pub(crate) const COMPACT_NOW: &str = "Compact now";
    /// The question before compacting.
    pub(crate) const COMPACT_QUESTION: &str = "Compact the store?";
    /// While it runs.
    pub(crate) const COMPACTING: &str = "Compacting…";
    /// Beside the second click.
    pub(crate) const COMPACT_CONFIRM: &str =
        "Ensemblr pauses its history for a moment while it compacts.";
    /// Re-run wizard.
    pub(crate) const RERUN: &str = "Re-run wizard";
    /// The wizard never finished.
    pub(crate) const NOT_FINISHED: &str = "Not finished yet";

    /// The wizard finished at `at`, as `config.json` writes it.
    pub(crate) fn finished(at: &str) -> String {
        let day = at.split('T').next().unwrap_or(at);
        format!("Finished on {day}")
    }

    /// What Compact store gave back.
    pub(crate) fn reclaimed(bytes: u64) -> String {
        // Shown to one decimal: a store is megabytes, not bytes.
        #[expect(
            clippy::cast_precision_loss,
            reason = "a size shown to one decimal; precision past 2^52 bytes doesn't show"
        )]
        let megabytes = bytes as f64 / 1_048_576.;
        format!("Reclaimed {megabytes:.1} MB.")
    }
}

/// Environment's words.
pub(crate) mod environment {
    /// Under Variables.
    pub(crate) const LINE: &str = "A project's own variables win over yours.";
    /// The name field.
    pub(crate) const NAME: &str = "NAME";
    /// The value field.
    pub(crate) const VALUE: &str = "Value";
    /// The button that adds one.
    pub(crate) const ADD: &str = "Add";
    /// A row's remove button.
    pub(crate) const REMOVE: &str = "Remove";
    /// The question before removing a variable.
    pub(crate) fn remove_question(name: &str) -> String {
        format!("Remove {name}?")
    }
    /// What removing one does.
    pub(crate) const REMOVE_LINE: &str = "Programs started after this no longer see it.";
    /// No variable yet.
    pub(crate) const NONE_YET: &str = "No variables yet.";
    /// A name that isn't one.
    pub(crate) const BAD_NAME: &str =
        "A name has only letters, digits and underscores, and doesn't start with a digit.";
    /// A name already in the list.
    pub(crate) const ALREADY_SET: &str =
        "That variable is already set. Change its value in its own row.";
    /// A secret, until phase 14's keyring.
    pub(crate) const SECRET_WAITS: &str = "That looks like a secret. Secrets go in the keyring, \
                                           not config.json; they can be added once it's here.";
    /// A name Ensemblr sets.
    pub(crate) const RESERVED_NAME: &str = "Ensemblr sets that one in every workspace.";
    /// The disclosure.
    pub(crate) const SHOW_DOCUMENTED: &str = "Show documented variables";
    /// A documented variable with no value.
    pub(crate) const NOT_SET: &str = "Not set";
    /// A documented secret.
    pub(crate) const SECRET: &str = "Secret: kept in the keyring";
    /// A reserved one.
    pub(crate) const BY_ENSEMBLR: &str = "Set by Ensemblr";

    /// What a documented variable is for.
    pub(crate) fn purpose(name: &str) -> &'static str {
        match name {
            "PI_CODING_AGENT_DIR" => "Where Pi keeps its agent files, if not its own default.",
            "HTTP_PROXY" | "HTTPS_PROXY" => "The proxy for tools that honour the usual variables.",
            "ALL_PROXY" => "The fallback proxy for tools that read ALL_PROXY.",
            "NO_PROXY" => "Hosts, comma-separated, that skip the proxies.",
            "DEBUG" => "The debug selector tools and scripts read.",
            "CI" => "Tells tools they run in continuous integration.",
            "ENSEMBLR_WORKSPACE_NAME" => "The workspace's name.",
            "ENSEMBLR_WORKSPACE_PATH" => "The workspace's folder.",
            "ENSEMBLR_ROOT_PATH" => "Ensemblr's root folder.",
            "ENSEMBLR_DEFAULT_BRANCH" => "The repository's default branch.",
            "ENSEMBLR_PORT" => "The port this workspace may use.",
            _ => "A provider's key that Ensemblr passes to agents.",
        }
    }
}

/// The Shortcuts pane's filter.
pub(crate) const FILTER_SHORTCUTS: &str = "Filter shortcuts";
