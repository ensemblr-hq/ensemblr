//! Every You pane's row labels, descriptions and group titles, and the
//! badges' words (phase 15, Builder C). The settings' labels and the
//! lines under them are in `labels`, their choices' names in `options`.

use ensemblr_core::config::spec::{Kind, SettingId as S};
use ensemblr_core::product::Product;
use ensemblr_core::setup::SettingsPane;
use ensemblr_core::{DiagnosticCode, Format, ValueKind};

use crate::model::settings::panes::GroupId;
use crate::model::settings::rows::{Badge, Off, RowModel};

mod labels;
mod options;

pub(crate) use labels::{description, label};
pub(crate) use options::{option, option_line};

/// What a pane is for, under its title.
pub(crate) const fn pane_line(pane: SettingsPane) -> &'static str {
    match pane {
        SettingsPane::RepoEnvironment
        | SettingsPane::RepoSecrets
        | SettingsPane::RepoGit
        | SettingsPane::RepoScripts
        | SettingsPane::RepoSettingsFile
        | SettingsPane::RepoActions
        | SettingsPane::RepoSecurity => project_pane_line(pane),
        _ => you_pane_line(pane),
    }
}

/// What a You pane is for.
const fn you_pane_line(pane: SettingsPane) -> &'static str {
    match pane {
        SettingsPane::About => "Version, creator and open source software.",
        SettingsPane::General => "How the composer, notifications and agents behave.",
        SettingsPane::Models => {
            "The models new Sessions and reviews start on, and the one that names Chat tabs."
        }
        SettingsPane::Harnesses => "The agent programs Ensemblr runs for you.",
        SettingsPane::Environment => "Variables every agent, Run script and terminal gets.",
        SettingsPane::Git => "How Workspaces name, push and clean up their branches.",
        SettingsPane::Appearance => "Theme, colour, motion, code and the terminal.",
        SettingsPane::Integrations => "Dictation and the services Ensemblr connects to.",
        SettingsPane::Environments => crate::strings::environments::PANE_LINE,
        SettingsPane::Diagnostics => "Whether everything Ensemblr needs is in place.",
        SettingsPane::Shortcuts => "Every command's keys. Shortcuts can't be changed yet.",
        SettingsPane::Experimental => "Features still taking shape.",
        _ => "",
    }
}

/// What a Project's pane is for.
const fn project_pane_line(pane: SettingsPane) -> &'static str {
    match pane {
        SettingsPane::RepoEnvironment => "This Project's variables, shared and your own.",
        SettingsPane::RepoSecrets => "The secrets this Project's agents get.",
        SettingsPane::RepoGit => "How this Project's Workspaces branch, push and merge.",
        SettingsPane::RepoScripts => "The commands this Project's Workspaces run.",
        SettingsPane::RepoSettingsFile => {
            "The Project's settings file and edits not on a branch yet."
        }
        SettingsPane::RepoActions => "The extra instructions agents get for each action.",
        SettingsPane::RepoSecurity => "How freely this Project's agents act.",
        _ => "",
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
        Off::AppOnly => "Only Ensemblr on that computer reads this, so it changes nothing here.",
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
pub(crate) const ROOT_BODY: &str = "New Projects and Workspaces go there. Existing Workspaces \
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
pub(crate) const ROOT_LINE: &str = "Where new Projects and Workspaces are kept.";

/// The root row's button.
pub(crate) const CHANGE: &str = "Change";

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

/// How the running program was installed, as About says.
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

/// Models' words.
pub(crate) mod text_generation;

/// Delegation's roles.
pub(crate) mod roles;

pub(crate) mod models {
    use ensemblr_core::ThinkingLevel;

    /// The model picker's `null` for new sessions.
    pub(crate) const HARNESS_DEFAULT: &str = "Harness default";
    /// The review model picker's `null`.
    pub(crate) const SAME_AS_NEW: &str = "Same as new Sessions";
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
    pub(crate) const CHOOSE: &str = "Choose";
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
            Readiness::ModelsUnreadable => "Models unreadable",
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
    pub(crate) const COMPACT: &str = "Compact store";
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
    pub(crate) const LINE: &str = "A Project's own variables win over yours.";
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
    pub(crate) const RESERVED_NAME: &str = "Ensemblr sets that one in every Workspace.";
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
            "ENSEMBLR_WORKSPACE_NAME" => "The Workspace's name.",
            "ENSEMBLR_WORKSPACE_PATH" => "The Workspace's folder.",
            "ENSEMBLR_ROOT_PATH" => "Ensemblr's root folder.",
            "ENSEMBLR_DEFAULT_BRANCH" => "The repository's default branch.",
            "ENSEMBLR_PORT" => "The port this Workspace may use.",
            _ => "A provider's key that Ensemblr passes to agents.",
        }
    }
}

/// The Shortcuts pane's filter.
pub(crate) const FILTER_SHORTCUTS: &str = "Filter shortcuts";

// Last in the file: the glossary's case scan reads only what comes before
// a file's first `#[cfg(test)]`.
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
