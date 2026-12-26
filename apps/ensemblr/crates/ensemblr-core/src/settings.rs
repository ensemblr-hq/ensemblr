//! `.ensemblr/settings.toml`, the settings a repository commits, read from
//! the active worktree and written as Ensemblr 0.2 writes it (ADR 0107;
//! the guide's chapter 12; `apps/ensemblr/schemas/settings.schema.json`).
//!
//! [`parse`] never fails: a key with a problem gets a [`Diagnostic`] and is
//! skipped, and a file that doesn't parse falls back to defaults with an
//! error. Each writer changes only what it names (`[scripts]`, `[infisical]`,
//! or issue pickup's blocks and scope lists), keeps every other byte, the
//! `#:schema` line and comments included, and refuses a file that doesn't
//! parse.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::automation::AutomationName;
use crate::automation::declaration::Automation;
use crate::automation::pickup::PickupSettings;
use crate::diagnostics::{Diagnostic, DiagnosticCode};
use crate::forge::ForgeSetting;
use crate::integrations::LinkTracker;

mod edit;
pub use edit::icon_name;
mod parse;
mod pickup;
mod splice;

pub use parse::EXECUTABLE_PATHS;

/// Where the file is, relative to a worktree.
pub const FILE: &str = ".ensemblr/settings.toml";

/// The first line of a file the writer creates.
pub const SCHEMA_LINE: &str = "#:schema https://www.ensemblr.dev/schemas/settings.schema.json";

/// A repository's committed settings, with aliases resolved to their
/// canonical keys. `None` means the file doesn't set the key; the layers
/// below it decide ([`crate::layers`]). Keys the schema declares but
/// nothing reads yet are validated and not kept.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RepoSettings {
    /// `file_include_globs`: which gitignored files a new worktree gets.
    /// An empty list declares too, and copies nothing.
    pub file_include_globs: Option<Vec<String>>,
    /// `[environment_variables]`, for the repository's agents, run scripts
    /// and terminals.
    pub environment_variables: Option<BTreeMap<String, String>>,
    pub git: GitSettings,
    pub scripts: Scripts,
    /// `[infisical]`, when both of its required keys are there.
    pub infisical: Option<Infisical>,
    /// `[linear] teams` (phase 14).
    pub linear_teams: Option<Vec<String>>,
    /// `[linear] projects`: the names or ids of the Linear projects whose
    /// issues belong here, in `linear.teams` alone when that names any
    /// (ADR 0278).
    #[serde(default)]
    pub linear_projects: Option<Vec<String>>,
    /// `[kaneo] projects`, empty meaning every reachable project.
    #[serde(default)]
    pub kaneo_projects: Vec<crate::integrations::KaneoProjectClaim>,
    pub prompts: Prompts,
    /// `[automations.<name>]`: what the daemon does on an interval once the
    /// user turns it on (ADR 0250, 0275).
    pub automations: BTreeMap<AutomationName, Automation>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GitSettings {
    /// `branch_from`: what new Workspaces fork from.
    pub branch_from: Option<String>,
    /// `branch_prefix`, or its alias `branchPrefix`.
    pub branch_prefix: Option<String>,
    /// `remote_origin`; `origin` when unset.
    pub remote_origin: Option<String>,
    /// `delete_local_branch_on_archive`; false when unset.
    pub delete_local_branch_on_archive: Option<bool>,
    /// `archive_after_merge` (phase 10).
    pub archive_after_merge: Option<bool>,
    /// `update_base_after_merge` (phase 10).
    pub update_base_after_merge: Option<bool>,
    /// `set_upstream_on_push` (phase 10).
    pub set_upstream_on_push: Option<bool>,
    /// `show_upstream_issues` (phase 14).
    pub show_upstream_issues: Option<bool>,
    /// `forge` (phase 27): which forge the repository is on, when its host
    /// doesn't say.
    pub forge: Option<ForgeSetting>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Scripts {
    /// `setup`: runs when a Workspace opens, unless its fingerprint is
    /// unchanged.
    pub setup: Option<String>,
    /// `archive`: runs before a Workspace is archived.
    pub archive: Option<String>,
    /// The run scripts, in the file's order. A legacy `run = "…"` string is
    /// one script named `run`, the default, when no `[scripts.run.<name>]`
    /// table exists.
    pub run: Vec<RunScript>,
    pub run_mode: Option<RunMode>,
    /// `auto_run_after_setup` (phase 9).
    pub auto_run_after_setup: Option<bool>,
}

impl Scripts {
    /// The default run script: the one marked `default`, else the first.
    #[must_use]
    pub fn default_script(&self) -> Option<&RunScript> {
        self.run
            .iter()
            .find(|script| script.default)
            .or_else(|| self.run.first())
    }
}

/// One `[scripts.run.<name>]`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunScript {
    /// Its name, the table's key.
    pub name: String,
    /// `command`, never empty.
    pub command: String,
    /// `icon`; `play` when unset or not one of the 57.
    pub icon: RunIcon,
    /// `default`: at most one script has it.
    pub default: bool,
    /// `available_in`; `None` means available everywhere. Declared without
    /// `local`, the script isn't available on this Machine.
    pub available_in: Option<Vec<String>>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunMode {
    /// Run scripts run side by side.
    #[default]
    Concurrent,
    /// Starting one stops the one running.
    Nonconcurrent,
}

/// A run script's icon: one of the schema's 57 names.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RunIcon {
    Activity,
    BadgeCheck,
    Blocks,
    BookOpen,
    Box,
    Bug,
    Calculator,
    Cloud,
    Code,
    Cog,
    Component,
    Container,
    Cpu,
    Database,
    Download,
    Eye,
    FileCode,
    Flame,
    FlaskConical,
    Folder,
    Gauge,
    GitBranch,
    GitMerge,
    GitPullRequest,
    Globe,
    Hammer,
    HardDrive,
    Key,
    Layers,
    LayoutDashboard,
    ListChecks,
    Lock,
    Microscope,
    Monitor,
    Network,
    Package,
    Paintbrush,
    Palette,
    #[default]
    Play,
    Plug,
    RefreshCw,
    Repeat,
    Rocket,
    Search,
    Send,
    Server,
    Settings,
    ShieldCheck,
    Smartphone,
    Sparkles,
    Terminal,
    TestTube,
    Timer,
    TrendingUp,
    Upload,
    Wrench,
    Zap,
}

impl RunIcon {
    /// Every icon, in the schema's order.
    pub const ALL: [Self; 57] = [
        Self::Activity,
        Self::BadgeCheck,
        Self::Blocks,
        Self::BookOpen,
        Self::Box,
        Self::Bug,
        Self::Calculator,
        Self::Cloud,
        Self::Code,
        Self::Cog,
        Self::Component,
        Self::Container,
        Self::Cpu,
        Self::Database,
        Self::Download,
        Self::Eye,
        Self::FileCode,
        Self::Flame,
        Self::FlaskConical,
        Self::Folder,
        Self::Gauge,
        Self::GitBranch,
        Self::GitMerge,
        Self::GitPullRequest,
        Self::Globe,
        Self::Hammer,
        Self::HardDrive,
        Self::Key,
        Self::Layers,
        Self::LayoutDashboard,
        Self::ListChecks,
        Self::Lock,
        Self::Microscope,
        Self::Monitor,
        Self::Network,
        Self::Package,
        Self::Paintbrush,
        Self::Palette,
        Self::Play,
        Self::Plug,
        Self::RefreshCw,
        Self::Repeat,
        Self::Rocket,
        Self::Search,
        Self::Send,
        Self::Server,
        Self::Settings,
        Self::ShieldCheck,
        Self::Smartphone,
        Self::Sparkles,
        Self::Terminal,
        Self::TestTube,
        Self::Timer,
        Self::TrendingUp,
        Self::Upload,
        Self::Wrench,
        Self::Zap,
    ];
}

/// `[infisical]`: where a Workspace's run scripts and terminals get their
/// secrets.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Infisical {
    /// `project_id`, required.
    pub project_id: String,
    /// `environment`, required.
    pub environment: String,
    /// `path`; `/` when unset.
    pub path: Option<String>,
    /// `recursive`; false when unset.
    pub recursive: Option<bool>,
    pub site_url: Option<String>,
    /// `project_name`, for display.
    pub project_name: Option<String>,
}

/// `[prompts]`, each under its canonical key whichever alias the file used.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Prompts {
    /// `code_review` (`review`, `codeReview`).
    pub code_review: Option<String>,
    /// `create_pr` (`createPr`).
    pub create_pr: Option<String>,
    /// `fix_errors` (`fix_check_errors`, `fixCheckErrors`, `fixErrors`).
    pub fix_errors: Option<String>,
    /// `resolve_conflicts` (`resolveConflicts`).
    pub resolve_conflicts: Option<String>,
    /// `branch_rename` (`branch_naming`, `branchNaming`, `branchRename`).
    pub branch_rename: Option<String>,
    pub general: Option<String>,
}

/// A file read, and what was wrong with it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Parsed {
    /// What it sets.
    pub settings: RepoSettings,
    /// One per offending key, in the file's order.
    pub diagnostics: Vec<Diagnostic>,
}

impl Parsed {
    /// Where the problem is that keeps a list of what the file links for
    /// `tracker` from being read, the first of them: the list, an entry of it,
    /// the table it is in, or `$` for a file that doesn't parse. `None` when
    /// every list was read or left out.
    ///
    /// # Remarks
    ///
    /// Linear's two lists narrow each other, so one alone would take issues the
    /// file leaves out. Whoever acts on them asks this first.
    #[must_use]
    pub fn unread_links(&self, tracker: LinkTracker) -> Option<&str> {
        let (table, lists): (_, &[&str]) = match tracker {
            LinkTracker::Linear => ("$.linear", &["$.linear.teams", "$.linear.projects"]),
            LinkTracker::Kaneo => ("$.kaneo", &["$.kaneo.projects"]),
        };
        let is_of = |path: &str, list: &str| {
            path.strip_prefix(list)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with('['))
        };
        self.diagnostics
            .iter()
            .filter(|found| {
                matches!(found.code, DiagnosticCode::Unparseable { .. })
                    || found.path == table
                    || lists.iter().any(|list| is_of(&found.path, list))
            })
            .map(|found| found.path.as_str())
            .next()
    }
}

/// The settings `text` holds.
#[must_use]
pub fn parse(text: &str) -> Parsed {
    parse::parse(text)
}

/// Why a writer refused.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum EditRefused {
    /// The file doesn't parse, so its bytes are left alone.
    #[error("the file doesn't parse at line {line}, column {column}")]
    Unparseable {
        /// The line, from 1.
        line: u32,
        /// The column, from 1.
        column: u32,
    },
    /// A new pickup's name is held by a command or by a block with a problem.
    #[error("another block is named `{name}`")]
    NameTaken {
        /// The name.
        name: String,
    },
    /// The change would lose something written under `key`: a value the
    /// parser didn't read, a note set apart from the entry that goes, or a
    /// note between an entry and its comma.
    #[error("`{key}` can't be changed without losing what is written there")]
    Unwritable {
        /// The table or key, as the file names it.
        key: String,
    },
}

/// `original` with `[scripts]` replaced by `scripts`, every other byte
/// kept. Only fields that differ from their defaults are written, unless
/// the file already spells the same value out; a blank setup or archive
/// command removes its key. A value that didn't change keeps its bytes, so
/// writing back what [`parse`] read changes nothing. Existing run scripts
/// stay where they are and new ones follow the last of them. `None` starts
/// a new file with [`SCHEMA_LINE`].
///
/// # Errors
///
/// [`EditRefused::Unparseable`] when `original` doesn't parse.
pub fn edit_scripts(original: Option<&str>, scripts: &Scripts) -> Result<String, EditRefused> {
    edit::scripts(original, scripts)
}

/// `original` with `[infisical]` replaced by `infisical`, or removed for
/// `None`, every other byte kept, keys this crate doesn't model inside the
/// block included. `None` starts a new file with [`SCHEMA_LINE`].
///
/// # Errors
///
/// [`EditRefused::Unparseable`] when `original` doesn't parse.
pub fn edit_infisical(
    original: Option<&str>,
    infisical: Option<&Infisical>,
) -> Result<String, EditRefused> {
    edit::infisical(original, infisical)
}

/// `original` with its issue pickup blocks and its three scope lists made to
/// say `next`, every other byte kept, CRLF line endings included when every
/// line has them. A key whose value doesn't change keeps its bytes, one that
/// does keeps its comments. A block the parser read as a pickup and `next`
/// leaves out is removed with its comments, those with no blank line between
/// them and its header or keys; a command and a block with a problem are
/// never touched. An empty list removes its whole key and the comments in
/// it, unless a note stands on its own lines below the last entry: the array
/// is then rebuilt, empty, around that note. A limit set back to the default
/// keeps its key when a comment is about it. `None` starts a new file with
/// [`SCHEMA_LINE`].
///
/// # Errors
///
/// [`EditRefused::Unparseable`] when `original` doesn't parse,
/// [`EditRefused::NameTaken`] when a new pickup's name is already a block,
/// and [`EditRefused::Unwritable`] when the change would lose something the
/// parser didn't read, a note that no entry takes with it or a note between an
/// entry and its comma.
pub fn edit_pickup(original: Option<&str>, next: &PickupSettings) -> Result<String, EditRefused> {
    pickup::write(original, next)
}
