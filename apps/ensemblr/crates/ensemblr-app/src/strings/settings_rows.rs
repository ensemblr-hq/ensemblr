//! Every You pane's row labels, descriptions and group titles, and the
//! badges' words (phase 15, Builder C). The settings' labels and the
//! lines under them are in `labels`, their choices' names in `options`.

use ensemblr_core::config::spec::{Kind, SettingId as S};
use ensemblr_core::product::Product;
use ensemblr_core::setup::SettingsPane;
use ensemblr_core::{DiagnosticCode, Format, ValueKind};
use ensemblr_lang::Msg;

use crate::model::settings::panes::GroupId;
use crate::model::settings::rows::{Badge, Off, RowModel};
use crate::strings::{msg, tr, tr_with};

mod labels;
mod options;

pub(crate) use labels::{description, label};
pub(crate) use options::{option, option_line};

/// What a pane is for, under its title.
pub(crate) fn pane_line(pane: SettingsPane) -> &'static str {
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
fn you_pane_line(pane: SettingsPane) -> &'static str {
    match pane {
        SettingsPane::About => tr("settings-rows-pane-about"),
        SettingsPane::General => tr("settings-rows-pane-general"),
        SettingsPane::Models => tr("settings-rows-pane-models"),
        SettingsPane::Harnesses => tr("settings-rows-pane-harnesses"),
        SettingsPane::Environment => tr("settings-rows-pane-environment"),
        SettingsPane::Git => tr("settings-rows-pane-git"),
        SettingsPane::Appearance => tr("settings-rows-pane-appearance"),
        SettingsPane::Integrations => tr("settings-rows-pane-integrations"),
        SettingsPane::Environments => crate::strings::environments::PANE_LINE.get(),
        SettingsPane::Diagnostics => tr("settings-rows-pane-diagnostics"),
        SettingsPane::Shortcuts => tr("settings-rows-pane-shortcuts"),
        SettingsPane::Experimental => tr("settings-rows-pane-experimental"),
        _ => "",
    }
}

/// What a Project's pane is for.
fn project_pane_line(pane: SettingsPane) -> &'static str {
    match pane {
        SettingsPane::RepoEnvironment => tr("settings-rows-pane-repo-environment"),
        SettingsPane::RepoSecrets => tr("settings-rows-pane-repo-secrets"),
        SettingsPane::RepoGit => tr("settings-rows-pane-repo-git"),
        SettingsPane::RepoScripts => tr("settings-rows-pane-repo-scripts"),
        SettingsPane::RepoSettingsFile => tr("settings-rows-pane-repo-settings-file"),
        SettingsPane::RepoActions => tr("settings-rows-pane-repo-actions"),
        SettingsPane::RepoSecurity => tr("settings-rows-pane-repo-security"),
        _ => "",
    }
}

/// Each group's title.
const GROUPS: &[(GroupId, Msg)] = &[
    (GroupId::Composer, msg("settings-rows-group-composer")),
    (GroupId::Timeline, msg("settings-rows-group-timeline")),
    (GroupId::Language, msg("settings-rows-group-language")),
    (
        GroupId::Notifications,
        msg("settings-rows-group-notifications"),
    ),
    (GroupId::Power, msg("settings-rows-group-power")),
    (GroupId::Updates, msg("settings-rows-group-updates")),
    (
        GroupId::ComputeQueue,
        msg("settings-rows-group-compute-queue"),
    ),
    (GroupId::Agents, msg("settings-rows-group-agents")),
    (GroupId::Storage, msg("settings-rows-group-storage")),
    (GroupId::Startup, msg("settings-rows-group-startup")),
    (
        GroupId::NewSessions,
        msg("settings-rows-group-new-sessions"),
    ),
    (GroupId::Review, msg("settings-rows-group-review")),
    (
        GroupId::TextGeneration,
        msg("settings-rows-group-text-generation"),
    ),
    (GroupId::Visibility, msg("settings-rows-group-visibility")),
    (GroupId::Delegation, msg("settings-rows-group-delegation")),
    (GroupId::Executable, msg("settings-rows-group-executable")),
    (GroupId::SubAgents, msg("settings-rows-group-sub-agents")),
    (
        GroupId::ReadOnlyTools,
        msg("settings-rows-group-read-only-tools"),
    ),
    (
        GroupId::YourVariables,
        msg("settings-rows-group-your-variables"),
    ),
    (GroupId::Branches, msg("settings-rows-group-branches")),
    (GroupId::Archive, msg("settings-rows-group-archive")),
    (GroupId::AfterMerge, msg("settings-rows-group-after-merge")),
    (GroupId::Push, msg("settings-rows-group-push")),
    (GroupId::Commits, msg("settings-rows-group-commits")),
    (GroupId::Theme, msg("settings-rows-group-theme")),
    (GroupId::Colour, msg("settings-rows-group-colour")),
    (GroupId::Motion, msg("settings-rows-group-motion")),
    (GroupId::Code, msg("settings-rows-group-code")),
    (GroupId::Terminal, msg("settings-rows-group-terminal")),
    (GroupId::Dictation, msg("settings-rows-group-dictation")),
    (
        GroupId::SetupWizard,
        msg("settings-rows-group-setup-wizard"),
    ),
    (
        GroupId::Experimental,
        msg("settings-rows-group-experimental"),
    ),
];

/// A group's title.
pub(crate) fn group(id: GroupId) -> &'static str {
    GROUPS
        .iter()
        .find(|(group, _)| *group == id)
        .map_or("", |(_, title)| title.get())
}

/// A group's line under its title, where it needs one.
pub(crate) fn group_line(id: GroupId) -> Option<&'static str> {
    match id {
        GroupId::ComputeQueue => Some(tr("settings-rows-group-compute-queue-line")),
        GroupId::Visibility => Some(tr("settings-rows-group-visibility-line")),
        GroupId::ReadOnlyTools => Some(tr("settings-rows-group-read-only-tools-line")),
        GroupId::Colour => Some(tr("settings-rows-group-colour-line")),
        _ => None,
    }
}

/// A badge's words.
pub(crate) fn badge(badge: Badge) -> &'static str {
    match badge {
        Badge::Config => "config.json",
        Badge::Locked => tr("settings-rows-badge-locked"),
        Badge::SettingsToml => "settings.toml",
        Badge::Personal => tr("settings-rows-badge-personal"),
        Badge::UserDefault => tr("settings-rows-badge-user-default"),
        Badge::WorktreeInclude => ".worktreeinclude",
        Badge::Environment => tr("settings-rows-badge-environment"),
    }
}

/// Why a row's control is off, in its tooltip.
pub(crate) fn off(off: Off) -> &'static str {
    match off {
        Off::Unparseable => tr("settings-rows-off-unparseable"),
        Off::Disconnected => tr("settings-rows-off-disconnected"),
        Off::Locked => tr("settings-rows-off-locked"),
        Off::Inert => tr("settings-rows-off-inert"),
        Off::NeedsAnother => tr("settings-rows-off-needs-another"),
        Off::AppOnly => tr("settings-rows-off-app-only"),
    }
}

/// The tooltip of the mark after a label whose value config.json sets.
pub(crate) const SET_IN_CONFIG: Msg = msg("settings-rows-set-in-config");

/// What an inert setting shows in place of its control.
pub(crate) const INERT: Msg = msg("settings-rows-inert");

/// The tooltips on a number's − and + buttons.
pub(crate) const LESS: Msg = msg("settings-rows-less");
pub(crate) const MORE: Msg = msg("settings-rows-more");

/// A list with nothing in it.
pub(crate) const NONE: Msg = msg("settings-rows-none");

/// The text button under a row with a bad value, and in the block error.
pub(crate) const OPEN_CONFIG: Msg = msg("settings-rows-open-config");

/// The block error's second action.
pub(crate) const CHECK_AGAIN: Msg = msg("settings-rows-check-again");

/// The nav's way out.
pub(crate) const BACK: Msg = msg("settings-rows-back");

/// The nav's groups.
pub(crate) const YOU: Msg = msg("settings-rows-you");

/// The Repository group's heading.
pub(crate) const REPOSITORY: Msg = msg("settings-rows-repository");

/// The Project picker before one is picked.
pub(crate) const PICK_PROJECT: Msg = msg("settings-rows-pick-project");

/// The Project picker with no Project at all.
pub(crate) const NO_PROJECTS: Msg = msg("settings-rows-no-projects");

/// What the block error says while `config.json` doesn't parse:
/// `when` is the last good copy's time, if any.
pub(crate) fn unparseable(line: u32, column: u32, when: Option<&str>) -> String {
    match when {
        Some(when) => tr_with(
            "settings-rows-unparseable-saved",
            &[
                ("line", line.into()),
                ("column", column.into()),
                ("when", when.into()),
            ],
        ),
        None => tr_with(
            "settings-rows-unparseable-built-in",
            &[("line", line.into()), ("column", column.into())],
        ),
    }
}

/// What a row with an ignored value says: `found` as the file has it,
/// `using` the value in its place.
pub(crate) fn ignored(found: &str, problem: &str, using: &str) -> String {
    tr_with(
        "settings-rows-ignored",
        &[
            ("found", found.into()),
            ("problem", problem.into()),
            ("using", using.into()),
        ],
    )
}

/// What a row says of the value the file has that was ignored: "Ignored
/// "blue": expected Match system, Light or Dark. Using Match system."
pub(crate) fn diagnostic(row: &RowModel) -> Option<String> {
    let diagnostic = row.diagnostic.as_ref()?;
    let found = diagnostic.found.as_ref().map_or_else(
        || tr("settings-rows-the-value").to_owned(),
        ToString::to_string,
    );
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
                tr_with(
                    "settings-rows-problem-expected-choice",
                    &[("names", either(&names).into())],
                )
            }
            _ => tr("settings-rows-problem-not-a-value").to_owned(),
        },
        DiagnosticCode::OutOfRange { min, max } => tr_with(
            "settings-rows-problem-out-of-range",
            &[
                ("min", min.to_string().into()),
                ("max", max.to_string().into()),
            ],
        ),
        DiagnosticCode::WrongType { expected } => match expected {
            ValueKind::String => tr("settings-rows-problem-expected-text"),
            ValueKind::Boolean => tr("settings-rows-problem-expected-boolean"),
            ValueKind::Number => tr("settings-rows-problem-expected-number"),
            ValueKind::Array => tr("settings-rows-problem-expected-list"),
            ValueKind::Table => tr("settings-rows-problem-expected-object"),
        }
        .to_owned(),
        DiagnosticCode::BadFormat { format } => match format {
            Format::Uri => tr("settings-rows-problem-expected-uri"),
            Format::DateTime => tr("settings-rows-problem-expected-date-time"),
            Format::EnvName => tr("settings-rows-problem-expected-env-name"),
        }
        .to_owned(),
        DiagnosticCode::LockedWithoutValue => tr("settings-rows-problem-locked").to_owned(),
        DiagnosticCode::ToolNotMcp => tr("settings-rows-problem-tool-not-mcp").to_owned(),
        DiagnosticCode::EmptyValue => tr("settings-rows-problem-empty").to_owned(),
        DiagnosticCode::Unparseable { .. }
        | DiagnosticCode::UnsupportedSchemaVersion { .. }
        | DiagnosticCode::UnknownKey
        | DiagnosticCode::MissingRequired { .. }
        | DiagnosticCode::RunScriptWithoutCommand
        | DiagnosticCode::SecondDefault => tr("settings-rows-problem-not-a-value").to_owned(),
    }
}

/// `names` as "A, B or C".
fn either(names: &[&str]) -> String {
    match names {
        [] => String::new(),
        [one] => (*one).to_owned(),
        [rest @ .., last] => tr_with(
            "settings-rows-either",
            &[("rest", rest.join(", ").into()), ("last", (*last).into())],
        ),
    }
}

/// How long ago `at` was, at `now` (both in ms since the epoch): "a moment
/// ago", "12 minutes ago", "3 hours ago", "2 days ago".
pub(crate) fn ago(now: u64, at: u64) -> String {
    let minutes = now.saturating_sub(at) / 60_000;
    match minutes {
        0 => tr("settings-rows-ago-moment").to_owned(),
        1..=59 => tr_with("settings-rows-ago-minutes", &[("count", minutes.into())]),
        60..=1439 => tr_with(
            "settings-rows-ago-hours",
            &[("count", (minutes / 60).into())],
        ),
        _ => tr_with(
            "settings-rows-ago-days",
            &[("count", (minutes / 1440).into())],
        ),
    }
}

/// The folder picker's button, for the root.
pub(crate) const ROOT_PICK: Msg = msg("settings-rows-root-pick");

/// A dialog's way out.
pub(crate) const CANCEL: Msg = msg("settings-rows-cancel");

/// The root confirmation's button.
pub(crate) const ROOT_USE: Msg = msg("settings-rows-root-use");

/// The root confirmation's title: `shown` is the folder, home as `~`.
pub(crate) fn root_title(shown: &str) -> String {
    tr_with("settings-rows-root-title", &[("shown", shown.into())])
}

/// What changing the root does, and doesn't.
pub(crate) const ROOT_BODY: Msg = msg("settings-rows-root-body");

/// The managed folders that already hold something there.
pub(crate) fn root_shared(dirs: &[ensemblr_core::root::ManagedDir]) -> String {
    let names: Vec<&str> = dirs.iter().map(|dir| dir.name()).collect();
    tr_with(
        "settings-rows-root-shared",
        &[
            ("count", names.len().into()),
            ("names", either(&names).into()),
        ],
    )
}

/// The root row's label and its Change… button.
pub(crate) const ROOT: Msg = msg("settings-rows-root");

/// Under the root row.
pub(crate) const ROOT_LINE: Msg = msg("settings-rows-root-line");

/// The root row's button.
pub(crate) const CHANGE: Msg = msg("settings-rows-change");

/// Why the root row is locked: this channel's environment variable sets
/// it.
pub(crate) fn root_from_environment() -> String {
    let variable = Product::built().channel.spec().environment.root;
    tr_with(
        "settings-rows-root-from-environment",
        &[("variable", variable.into())],
    )
}

/// The Startup row.
pub(crate) const OPEN_AT_LOGIN: Msg = msg("settings-rows-open-at-login");

/// Under it.
pub(crate) const OPEN_AT_LOGIN_LINE: Msg = msg("settings-rows-open-at-login-line");

/// Why open at login can't be switched here.
pub(crate) const LOGIN_DECIDED_ELSEWHERE: Msg = msg("settings-rows-login-decided-elsewhere");

/// Under it, where a Nix configuration decides (ADR 0143).
pub(crate) const LOGIN_MANAGED_BY_NIX: Msg = msg("settings-rows-login-managed-by-nix");

/// What a locked setting is now.
pub(crate) const ON: Msg = msg("settings-rows-on");

/// What a locked setting is now.
pub(crate) const OFF: Msg = msg("settings-rows-off");

/// A build's kind.
pub(crate) fn build(debug: bool) -> &'static str {
    if debug {
        tr("settings-rows-build-debug")
    } else {
        tr("settings-rows-build-release")
    }
}

/// A build's kind in English, for the version report About copies.
pub(crate) const fn build_english(debug: bool) -> &'static str {
    if debug { "Debug" } else { "Release" }
}

/// How the running program was installed, in English, for the version
/// report About copies.
pub(crate) const fn installed_english(kind: Install) -> &'static str {
    match kind {
        Install::AppImage => "AppImage",
        Install::Nix => "Nix",
        Install::MacApp => "Mac app",
        Install::Source => "Built from source",
    }
}

/// How the running program was installed.
pub(crate) fn installed(kind: Install) -> &'static str {
    match kind {
        Install::AppImage => "AppImage",
        Install::Nix => "Nix",
        Install::MacApp => tr("settings-rows-install-mac-app"),
        Install::Source => tr("settings-rows-install-source"),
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
    use ensemblr_lang::Msg;

    use crate::strings::{msg, tr, tr_with};

    /// The model picker's `null` for new sessions.
    pub(crate) const HARNESS_DEFAULT: Msg = msg("settings-rows-models-harness-default");
    /// The review model picker's `null`.
    pub(crate) const SAME_AS_NEW: Msg = msg("settings-rows-models-same-as-new");
    /// Under a model picker's `null`.
    pub(crate) const NONE_LINE: Msg = msg("settings-rows-models-none-line");
    /// The thinking picker's `null`.
    pub(crate) const MODEL_DEFAULT: Msg = msg("settings-rows-models-model-default");
    /// Under it.
    pub(crate) const MODEL_DEFAULT_LINE: Msg = msg("settings-rows-models-model-default-line");
    /// The visibility list's filter.
    pub(crate) const FILTER: Msg = msg("settings-rows-models-filter");
    /// While the Harnesses list their models.
    pub(crate) const LOADING: Msg = msg("settings-rows-models-loading");
    /// A provider's Hide all.
    pub(crate) const HIDE_ALL: Msg = msg("settings-rows-models-hide-all");
    /// A provider's Show all.
    pub(crate) const SHOW_ALL: Msg = msg("settings-rows-models-show-all");
    /// Why the last visible model can't be hidden.
    pub(crate) const LAST_MODEL: Msg = msg("settings-rows-models-last-model");

    /// No model matches `filter`; with no filter, no Harness offers one.
    pub(crate) fn no_match(filter: &str) -> String {
        match filter.trim() {
            "" => tr("settings-rows-models-no-models").to_owned(),
            filter => tr_with(
                "settings-rows-models-no-match",
                &[("filter", filter.into())],
            ),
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
    pub(crate) fn level(level: ThinkingLevel) -> &'static str {
        match level {
            ThinkingLevel::Low => tr("settings-rows-models-level-low"),
            ThinkingLevel::Medium => tr("settings-rows-models-level-medium"),
            ThinkingLevel::High => tr("settings-rows-models-level-high"),
            ThinkingLevel::Xhigh => tr("settings-rows-models-level-extra-high"),
            ThinkingLevel::Max => tr("settings-rows-models-level-max"),
        }
    }

    /// A stored level's name, as `config.json` writes it.
    pub(crate) fn level_of(word: &str) -> &'static str {
        ThinkingLevel::ALL
            .into_iter()
            .find(|level| level.word() == word)
            .map_or(tr("settings-rows-models-level-unknown"), level)
    }
}

/// Harnesses' words.
pub(crate) mod harnesses {
    use ensemblr_client::{Readiness, VersionFit};
    use ensemblr_lang::Msg;

    use crate::strings::{msg, tr, tr_with};

    /// The program row.
    pub(crate) const PROGRAM: Msg = msg("settings-rows-harnesses-program");
    /// Under it, with no override: true whether or not it was found.
    pub(crate) const FROM_PATH: Msg = msg("settings-rows-harnesses-from-path");
    /// Its button.
    pub(crate) const CHOOSE: Msg = msg("settings-rows-harnesses-choose");
    /// The file picker's button.
    pub(crate) const CHOOSE_PROMPT: Msg = msg("settings-rows-harnesses-choose-prompt");
    /// Back to PATH's.
    pub(crate) const RESET: Msg = msg("settings-rows-harnesses-reset");

    /// Under the program row with an override.
    pub(crate) fn overridden(path: &str) -> String {
        tr_with(
            "settings-rows-harnesses-overridden",
            &[("path", path.into())],
        )
    }

    /// Returns the words of a Harness's `readiness`, in its pill.
    pub(crate) fn readiness(readiness: &Readiness) -> &'static str {
        match readiness {
            Readiness::Ready {
                fit: VersionFit::Older,
                ..
            } => crate::strings::setup::UNTESTED.into(),
            Readiness::Ready { .. } => tr("settings-rows-harnesses-readiness-ready"),
            Readiness::Unprobed => tr("settings-rows-harnesses-readiness-checking"),
            Readiness::NotInstalled => tr("settings-rows-harnesses-readiness-not-installed"),
            Readiness::NotExecutable { .. } => tr("settings-rows-harnesses-readiness-cant-run"),
            Readiness::VersionUnreadable => {
                tr("settings-rows-harnesses-readiness-version-unreadable")
            }
            Readiness::NotSignedIn => tr("settings-rows-harnesses-readiness-not-signed-in"),
            Readiness::NoModels => tr("settings-rows-harnesses-readiness-no-models"),
            Readiness::ProbeTimedOut => tr("settings-rows-harnesses-readiness-didnt-answer"),
            Readiness::ModelsUnreadable => {
                tr("settings-rows-harnesses-readiness-models-unreadable")
            }
        }
    }
}

/// Diagnostics' words.
pub(crate) mod diagnostics {
    use ensemblr_lang::Msg;

    use crate::strings::{msg, tr_with};

    /// The checks' section.
    pub(crate) const SETUP: Msg = msg("settings-rows-diagnostics-setup");
    /// Under it, when a Harness is ready.
    pub(crate) const READY: Msg = msg("settings-rows-diagnostics-ready");
    /// Under it, when none is.
    pub(crate) const NOT_READY: Msg = msg("settings-rows-diagnostics-not-ready");
    /// Before the first report.
    pub(crate) const CHECKING: Msg = msg("settings-rows-diagnostics-checking");
    /// The daemon's section.
    pub(crate) const DAEMON: Msg = msg("settings-rows-diagnostics-daemon");
    /// Its version.
    pub(crate) const DAEMON_VERSION: Msg = msg("settings-rows-diagnostics-daemon-version");
    /// A fact not known yet.
    pub(crate) const UNKNOWN: Msg = msg("settings-rows-diagnostics-unknown");
    /// `config.json`'s place.
    pub(crate) const CONFIG_FILE: Msg = msg("settings-rows-diagnostics-config-file");
    /// The root.
    pub(crate) const ROOT: Msg = msg("settings-rows-diagnostics-root");
    /// The protocol, in developer mode.
    pub(crate) const PROTOCOL: Msg = msg("settings-rows-diagnostics-protocol");
    /// Copy diagnostics bundle.
    pub(crate) const COPY_BUNDLE: Msg = msg("settings-rows-diagnostics-copy-bundle");
    /// Compact store, first click.
    pub(crate) const COMPACT: Msg = msg("settings-rows-diagnostics-compact");
    /// Second click.
    pub(crate) const COMPACT_NOW: Msg = msg("settings-rows-diagnostics-compact-now");
    /// The question before compacting.
    pub(crate) const COMPACT_QUESTION: Msg = msg("settings-rows-diagnostics-compact-question");
    /// While it runs.
    pub(crate) const COMPACTING: Msg = msg("settings-rows-diagnostics-compacting");
    /// Beside the second click.
    pub(crate) const COMPACT_CONFIRM: Msg = msg("settings-rows-diagnostics-compact-confirm");
    /// Re-run wizard.
    pub(crate) const RERUN: Msg = msg("settings-rows-diagnostics-rerun");
    /// The wizard never finished.
    pub(crate) const NOT_FINISHED: Msg = msg("settings-rows-diagnostics-not-finished");

    /// The wizard finished at `at`, as `config.json` writes it, worded with
    /// the local day in the system's date format.
    pub(crate) fn finished(at: &str) -> String {
        let day = ensemblr_ui::clock::day_of(at);
        tr_with("settings-rows-diagnostics-finished", &[("day", day.into())])
    }

    /// What Compact store gave back.
    pub(crate) fn reclaimed(bytes: u64) -> String {
        // Shown to one decimal: a store is megabytes, not bytes.
        #[expect(
            clippy::cast_precision_loss,
            reason = "a size shown to one decimal; precision past 2^52 bytes doesn't show"
        )]
        let megabytes = bytes as f64 / 1_048_576.;
        tr_with(
            "settings-rows-diagnostics-reclaimed",
            &[("size", ensemblr_lang::decimal(megabytes, 1).into())],
        )
    }
}

/// The forges' words, in Git and Diagnostics.
pub(crate) mod forges {
    use ensemblr_lang::Msg;

    use crate::strings::{msg, tr_with};

    /// The section's title.
    pub(crate) const FORGES: Msg = msg("settings-rows-forges");
    /// Under it: both are supported, one is enough.
    pub(crate) const LINE: Msg = msg("settings-rows-forges-line");
    /// Before the first report.
    pub(crate) const CHECKING: Msg = msg("settings-rows-forges-checking");
    /// The CLI's version.
    pub(crate) const VERSION: Msg = msg("settings-rows-forges-version");
    /// The executable that ran.
    pub(crate) const PROGRAM: Msg = msg("settings-rows-forges-program");
    /// The CLI's global git protocol.
    pub(crate) const PROTOCOL: Msg = msg("settings-rows-forges-protocol");
    /// The label of a signed-in host's row.
    pub(crate) const ACCOUNT: Msg = msg("settings-rows-forges-account");

    /// What an unused forge says under its head in place of what its missing
    /// CLI breaks: `forge` is its name.
    pub(crate) fn optional(forge: &str) -> String {
        tr_with("settings-rows-forges-optional", &[("forge", forge.into())])
    }

    /// Where a token the CLI keeps itself lives: `cli` is `gh` or `glab`.
    pub(crate) fn token_stored(cli: &str) -> String {
        tr_with("settings-rows-forges-token-stored", &[("cli", cli.into())])
    }

    /// Where a token from the login shell comes from: `variable` is its name.
    pub(crate) fn token_environment(variable: &str) -> String {
        tr_with(
            "settings-rows-forges-token-environment",
            &[("variable", variable.into())],
        )
    }
}

/// Environment's words.
pub(crate) mod environment {
    use ensemblr_lang::Msg;

    use crate::strings::{msg, tr, tr_with};

    /// Under Variables.
    pub(crate) const LINE: Msg = msg("settings-rows-environment-line");
    /// The name field.
    pub(crate) const NAME: Msg = msg("settings-rows-environment-name");
    /// The value field.
    pub(crate) const VALUE: Msg = msg("settings-rows-environment-value");
    /// The button that adds one.
    pub(crate) const ADD: Msg = msg("settings-rows-environment-add");
    /// A row's remove button.
    pub(crate) const REMOVE: Msg = msg("settings-rows-environment-remove");
    /// The question before removing a variable.
    pub(crate) fn remove_question(name: &str) -> String {
        tr_with(
            "settings-rows-environment-remove-question",
            &[("name", name.into())],
        )
    }
    /// What removing one does.
    pub(crate) const REMOVE_LINE: Msg = msg("settings-rows-environment-remove-line");
    /// No variable yet.
    pub(crate) const NONE_YET: Msg = msg("settings-rows-environment-none-yet");
    /// A name that isn't one.
    pub(crate) const BAD_NAME: Msg = msg("settings-rows-environment-bad-name");
    /// A name already in the list.
    pub(crate) const ALREADY_SET: Msg = msg("settings-rows-environment-already-set");
    /// A secret, until phase 14's keyring.
    pub(crate) const SECRET_WAITS: Msg = msg("settings-rows-environment-secret-waits");
    /// A name Ensemblr sets.
    pub(crate) const RESERVED_NAME: Msg = msg("settings-rows-environment-reserved-name");
    /// The disclosure.
    pub(crate) const SHOW_DOCUMENTED: Msg = msg("settings-rows-environment-show-documented");
    /// A documented variable with no value.
    pub(crate) const NOT_SET: Msg = msg("settings-rows-environment-not-set");
    /// A documented secret.
    pub(crate) const SECRET: Msg = msg("settings-rows-environment-secret");
    /// A reserved one.
    pub(crate) const BY_ENSEMBLR: Msg = msg("settings-rows-environment-by-ensemblr");

    /// What a documented variable is for.
    pub(crate) fn purpose(name: &str) -> &'static str {
        match name {
            "PI_CODING_AGENT_DIR" => tr("settings-rows-environment-purpose-pi-coding-agent-dir"),
            "HTTP_PROXY" | "HTTPS_PROXY" => tr("settings-rows-environment-purpose-proxy"),
            "ALL_PROXY" => tr("settings-rows-environment-purpose-all-proxy"),
            "NO_PROXY" => tr("settings-rows-environment-purpose-no-proxy"),
            "DEBUG" => tr("settings-rows-environment-purpose-debug"),
            "CI" => tr("settings-rows-environment-purpose-ci"),
            "ENSEMBLR_WORKSPACE_NAME" => tr("settings-rows-environment-purpose-workspace-name"),
            "ENSEMBLR_WORKSPACE_PATH" => tr("settings-rows-environment-purpose-workspace-path"),
            "ENSEMBLR_ROOT_PATH" => tr("settings-rows-environment-purpose-root-path"),
            "ENSEMBLR_DEFAULT_BRANCH" => tr("settings-rows-environment-purpose-default-branch"),
            "ENSEMBLR_PORT" => tr("settings-rows-environment-purpose-port"),
            _ => tr("settings-rows-environment-purpose-provider-key"),
        }
    }
}

/// The Shortcuts pane's filter.
pub(crate) const FILTER_SHORTCUTS: Msg = msg("settings-rows-filter-shortcuts");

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
    fn the_wizards_day_is_the_systems() {
        let day = chrono::NaiveDate::from_ymd_opt(2026, 9, 27).expect("a day");
        let noon = day
            .and_hms_opt(12, 0, 0)
            .and_then(|noon| noon.and_local_timezone(chrono::Local).single())
            .expect("a local noon");
        let line = super::diagnostics::finished(&noon.to_rfc3339());
        assert!(line.contains(&ensemblr_ui::clock::date(day)), "{line}");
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
