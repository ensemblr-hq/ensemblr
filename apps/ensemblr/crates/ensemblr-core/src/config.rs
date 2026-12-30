//! `config.json`, the user's settings, as Ensemblr 0.2 writes it (ADR 0107;
//! `apps/ensemblr/schemas/config.schema.json`).
//!
//! Only the fields this phase uses are modelled. Each one validates on its
//! own and falls back to its own default; everything else is kept as it was
//! in [`Loaded::raw`]. A `schemaVersion` other than 1 is an error and the
//! whole file falls back. Phase 4 never writes the file.
//!
//! Phase 15 names every key the Settings window shows ([`spec`]), resolves
//! each one's value and source ([`resolve`]) and changes the file a key at
//! a time ([`patch`]); the daemon's one writer applies those patches.

use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};

use ensemblr_base::ThinkingLevel;
use serde_json::{Map, Value};

use crate::followup::FollowUp;
use crate::permission::PermissionMode;
use crate::terminal::TerminalConfig;

use crate::diagnostics::{self, Diagnostic, DiagnosticCode, Node, Notes, ValueKind, child};
use crate::settings::Prompts;
use spec::SettingId;

mod agents;
pub mod control;
pub mod copy;
pub mod linear;
mod managed;
pub mod patch;
pub mod policy;
pub mod resolve;
pub mod spec;
mod typed;

/// The file's name, in the config directory.
pub const FILE: &str = "config.json";

/// The fields of `config.json` the daemon uses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserConfig {
    /// `app.git`.
    pub git: AppGit,
    /// `repositoryDefaults`.
    pub repository_defaults: RepoLayer,
    /// `repositoryRules`, in the file's order; a later match overrides an
    /// earlier one, and all of them outrank `repositoryDefaults`.
    pub repository_rules: Vec<RepoRule>,
    /// `app.general.followUpBehavior`.
    pub follow_up: FollowUp,
    /// `app.general.sharedMemory`.
    pub shared_memory: bool,
    /// `app.models.defaultModel`: the model id new Sessions open on.
    pub default_model: Option<String>,
    /// `app.models.defaultThinkingLevel`.
    pub default_thinking: Option<ThinkingLevel>,
    /// `environment`: what every agent Session, run script and terminal
    /// gets, by name.
    pub environment: BTreeMap<String, String>,
    /// `security.permissionMode`, the lowest layer of a Workspace's mode.
    pub permission_mode: Option<PermissionMode>,
    /// The terminal settings, read from `app.appearance` and
    /// `app.experimental` (phase 9).
    pub terminal: TerminalConfig,
    /// `app.models.reviewModel`: the model the Review action opens its
    /// Session on; `None` takes `default_model` (phase 10).
    pub review_model: Option<String>,
    /// `app.models.reviewThinkingLevel`; `None` takes `default_thinking`.
    pub review_thinking: Option<ThinkingLevel>,
    /// `app.models.textGenerationModel`: the model Session titles are made
    /// on; `None` takes `text_generation::default_model` (ADR 0147).
    pub text_generation_model: Option<String>,
    /// `app.models.textGenerationThinkingLevel`; `None` takes the model's
    /// quickest level.
    pub text_generation_thinking: Option<ThinkingLevel>,
    /// `app.models.titleInstructions`: the user's own instructions for
    /// titles, as written; `text_generation::instructions` trims and caps
    /// them.
    pub title_instructions: String,
    /// What the gate, the compute queue and the sleep inhibitor read
    /// (phase 11), from the raw file.
    pub policy: policy::PolicyConfig,
    /// The control layer's guardrails, `app.agentControl` (phase 12), from
    /// the raw file.
    pub control: control::ControlConfig,
    /// `app.linear` (phase 14), from the raw file.
    pub linear: linear::LinearConfig,
    /// How the daemon treats the pictures answers link to (ADR 0132).
    pub media: MediaConfig,
}

impl Default for UserConfig {
    /// What an empty `config.json` gives: every field empty but the shared
    /// memory, which is on.
    fn default() -> Self {
        Self {
            git: AppGit::default(),
            repository_defaults: RepoLayer::default(),
            repository_rules: Vec::default(),
            follow_up: FollowUp::default(),
            shared_memory: true,
            default_model: Option::default(),
            default_thinking: Option::default(),
            environment: BTreeMap::default(),
            permission_mode: Option::default(),
            terminal: TerminalConfig::default(),
            review_model: Option::default(),
            review_thinking: Option::default(),
            text_generation_model: Option::default(),
            text_generation_thinking: Option::default(),
            title_instructions: String::default(),
            policy: policy::PolicyConfig::default(),
            control: control::ControlConfig::default(),
            linear: linear::LinearConfig::default(),
            media: MediaConfig::default(),
        }
    }
}

/// How the daemon treats the pictures answers link to (ADR 0132).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MediaConfig {
    /// `app.appearance.loadImagesFromWeb`: a picture an answer links to
    /// over `https` is fetched without asking. On unless the user turned
    /// it off.
    pub load_images_from_web: bool,
}

impl Default for MediaConfig {
    fn default() -> Self {
        Self {
            load_images_from_web: true,
        }
    }
}

/// `app.git`.
#[derive(Debug, Clone, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "config.json's own switches, a field each"
)]
pub struct AppGit {
    /// `branchPrefixSource`.
    pub branch_prefix_source: BranchPrefixSource,
    /// `branchPrefixCustom`, taken literally.
    pub branch_prefix_custom: String,
    /// `renameWorkspaceOnBranch`: the name follows a branch rename.
    pub rename_workspace_on_branch: bool,
    /// `deleteLocalBranchOnArchive`, the lowest layer of that setting.
    pub delete_local_branch_on_archive: bool,
    /// `archiveAfterMerge`, the lowest layer of that setting (phase 10).
    pub archive_after_merge: bool,
    /// `updateBaseAfterMerge`, the lowest layer of that setting (phase 10).
    pub update_base_after_merge: bool,
    /// `setUpstreamOnPush`, the lowest layer of that setting (phase 10).
    pub set_upstream_on_push: bool,
    /// `coAuthorEnsemblr`: commit prompts ask for Ensemblr's co-author
    /// trailer (phase 10).
    pub co_author_ensemblr: bool,
}

impl Default for AppGit {
    /// The schema's defaults.
    fn default() -> Self {
        Self {
            branch_prefix_source: BranchPrefixSource::default(),
            branch_prefix_custom: String::new(),
            rename_workspace_on_branch: true,
            delete_local_branch_on_archive: false,
            archive_after_merge: false,
            update_base_after_merge: true,
            set_upstream_on_push: true,
            co_author_ensemblr: true,
        }
    }
}

/// Where a new branch's prefix comes from, when the repository sets none.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum BranchPrefixSource {
    /// `github-username`: `<gh login>/`.
    #[default]
    GithubUsername,
    /// `custom`: [`AppGit::branch_prefix_custom`].
    Custom,
    /// `none`.
    None,
}

/// The `repositorySettings` keys the daemon uses, under their camelCase
/// names in the file.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RepoLayer {
    /// `branchFrom`.
    pub branch_from: Option<String>,
    /// `branchPrefix`.
    pub branch_prefix: Option<String>,
    /// `remoteOrigin`.
    pub remote_origin: Option<String>,
    /// `deleteLocalBranchOnArchive`.
    pub delete_local_branch_on_archive: Option<bool>,
    /// `filesToCopy`.
    pub files_to_copy: Option<Vec<String>>,
    /// `scripts.setup`.
    pub setup: Option<String>,
    /// `scripts.archive`.
    pub archive: Option<String>,
    /// `security.permissionMode`.
    pub permission_mode: Option<PermissionMode>,
    /// `environmentVariables`.
    pub environment_variables: Option<BTreeMap<String, String>>,
    /// `claudeExecutablePath`: the `claude` to run instead of `PATH`'s.
    pub claude_executable_path: Option<PathBuf>,
    /// `codexExecutablePath`.
    pub codex_executable_path: Option<PathBuf>,
    /// `piExecutablePath`.
    pub pi_executable_path: Option<PathBuf>,
    /// `archiveAfterMerge` (phase 10).
    pub archive_after_merge: Option<bool>,
    /// `updateBaseAfterMerge` (phase 10).
    pub update_base_after_merge: Option<bool>,
    /// `setUpstreamOnPush` (phase 10).
    pub set_upstream_on_push: Option<bool>,
    /// `showUpstreamIssues` (phase 15's Repo panes).
    pub show_upstream_issues: Option<bool>,
    /// `actionPreferences`: the action prompts, under the committed
    /// `[prompts]` (phase 15 Q8).
    pub action_preferences: Prompts,
}

/// Which repositories a rule applies to.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum RuleMatch {
    /// No `match`, or an empty one: every repository.
    #[default]
    All,
    /// `match.path`: a fragment matched on path-segment boundaries,
    /// ignoring case. `api` matches `/repos/api`, not `/repos/legacy-api`.
    Path(String),
    /// A `match` without a usable `path`: none, with a diagnostic.
    Nothing,
}

/// One of `repositoryRules`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RepoRule {
    /// Which repositories it applies to.
    pub matches: RuleMatch,
    /// What it sets for them.
    pub settings: RepoLayer,
}

impl UserConfig {
    /// Returns the value `key` reads from the last of `repositoryRules` that
    /// applies to the Project at `path` and sets it, `None` when none does.
    pub fn rule_value<'a, T>(
        &'a self,
        path: &Path,
        key: impl Fn(&'a RepoLayer) -> Option<T>,
    ) -> Option<T> {
        self.repository_rules
            .iter()
            .rev()
            .filter(|rule| rule.applies_to(path))
            .find_map(|rule| key(&rule.settings))
    }
}

impl RepoRule {
    /// Whether the rule applies to the repository at `path`.
    #[must_use]
    pub fn applies_to(&self, path: &Path) -> bool {
        match &self.matches {
            RuleMatch::All => true,
            RuleMatch::Nothing => false,
            RuleMatch::Path(fragment) => {
                let wanted: Vec<&str> = fragment.split('/').filter(|s| !s.is_empty()).collect();
                let segments: Vec<String> = path
                    .components()
                    .filter_map(|component| match component {
                        Component::Normal(segment) => Some(segment.to_string_lossy().into_owned()),
                        _ => None,
                    })
                    .collect();
                !wanted.is_empty()
                    && segments.windows(wanted.len()).any(|window| {
                        window
                            .iter()
                            .zip(&wanted)
                            .all(|(segment, wanted)| segment.eq_ignore_ascii_case(wanted))
                    })
            }
        }
    }
}

/// A file read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Loaded {
    /// The fields the daemon uses.
    pub config: UserConfig,
    /// The whole file as it was parsed, unknown keys included.
    pub raw: Value,
    /// One per field that fell back, and per unknown key.
    pub diagnostics: Vec<Diagnostic>,
}

/// The file isn't JSON. The daemon keeps its last good copy, and nothing
/// writes over the file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("config.json doesn't parse at line {line}, column {column}")]
pub struct Unparseable {
    /// The line, from 1.
    pub line: u32,
    /// The column, from 1.
    pub column: u32,
}

/// The config `text` holds.
///
/// # Errors
///
/// [`Unparseable`] when `text` isn't JSON.
pub fn parse(text: &str) -> Result<Loaded, Unparseable> {
    let raw: Value = serde_json::from_str(text).map_err(|error| Unparseable {
        line: diagnostics::position(error.line()),
        column: diagnostics::position(error.column()),
    })?;
    let mut reader = Reader::default();
    let read = reader.root(&raw);
    let resolved = resolve::resolve_raw(&raw);
    let effective = resolve::effective(&raw, &resolved);
    let config = UserConfig {
        terminal: TerminalConfig::from_raw(&effective),
        policy: policy::PolicyConfig::from_raw(&effective),
        control: control::ControlConfig::from_raw(&effective),
        linear: linear::LinearConfig::from_raw(&effective),
        ..typed::with_app(read, &resolved)
    };
    Ok(Loaded {
        config,
        raw,
        diagnostics: reader.notes.0,
    })
}

/// Keys this crate doesn't model, kept in [`Loaded::raw`] as they are.
const ROOT_PASS_THROUGH: [&str; 2] = ["$schema", "ui"];

/// `repositorySettings` keys a file may hold that Ensemblr ignores.
pub const REPOSITORY_PASS_THROUGH: [&str; 10] = [
    "autoRunAfterSetup",
    "runScriptMode",
    "previewUrls",
    "previewUrlTemplate",
    "enterpriseDataPrivacy",
    "spotlightTesting",
    "ampExecutablePath",
    "copilotExecutablePath",
    "geminiExecutablePath",
    "opencodeExecutablePath",
];
/// A layer's `scripts` keys a file may hold that Ensemblr ignores.
pub const SCRIPTS_PASS_THROUGH: [&str; 2] = ["run", "runScripts"];

impl Node for Value {
    fn text(&self) -> Option<&str> {
        self.as_str()
    }

    fn flag(&self) -> Option<bool> {
        self.as_bool()
    }

    fn texts(&self) -> Option<Vec<Option<&str>>> {
        self.as_array()
            .map(|items| items.iter().map(Value::as_str).collect())
    }
}

/// Reads the modelled fields one at a time, noting what fell back.
#[derive(Debug, Default)]
struct Reader {
    notes: Notes,
}

impl Reader {
    fn root(&mut self, raw: &Value) -> UserConfig {
        let Some(root) = raw.as_object() else {
            self.notes.error(
                "$",
                DiagnosticCode::WrongType {
                    expected: ValueKind::Table,
                },
            );
            return UserConfig::default();
        };
        if let Some(found) = root.get("schemaVersion").filter(|found| **found != 1) {
            self.notes.error(
                "$.schemaVersion",
                DiagnosticCode::UnsupportedSchemaVersion {
                    found: found.clone(),
                },
            );
            return UserConfig::default();
        }
        let mut config = UserConfig::default();
        for (key, value) in root {
            let path = child("$", key);
            match key.as_str() {
                "schemaVersion" => {}
                "app" => self.app(&path, value),
                "repositoryDefaults" => config.repository_defaults = self.layer(&path, value),
                "repositoryRules" => config.repository_rules = self.rules(&path, value),
                "environment" => {
                    config.environment = self.environment(&path, value).unwrap_or_default();
                }
                "security" => config.permission_mode = self.security(&path, value),
                "managed" => self.managed(raw),
                key if ROOT_PASS_THROUGH.contains(&key) => {}
                _ => self.notes.unknown(&path),
            }
        }
        config
    }

    /// `app`: each key is a setting, checked against its spec on its own
    /// (phase 15); the typed fields come from the resolved values.
    fn app(&mut self, path: &str, value: &Value) {
        for (group, value) in self.object(path, value).into_iter().flatten() {
            let path = child(path, group);
            if group == "agentControl" {
                control::read(&mut self.notes, &path, value);
                continue;
            }
            if group == "linear" {
                linear::read(&mut self.notes, &path, value);
                continue;
            }
            if !is_app_group(group) {
                self.notes.unknown(&path);
                continue;
            }
            for (key, value) in self.object(&path, value).into_iter().flatten() {
                let path = child(&path, key);
                let full = format!("app.{group}.{key}");
                match SettingId::from_key(&full) {
                    Some(id) => self.setting(&path, id, value),
                    None if spec::RETIRED.contains(&full.as_str()) => {}
                    None => self.notes.unknown(&path),
                }
            }
        }
    }

    /// One setting's value, or its diagnostic.
    fn setting(&mut self, path: &str, id: SettingId, value: &Value) {
        if let Err(code) = patch::validate(id, value) {
            self.notes.warn(path, code);
        }
    }

    /// A `repositorySettings` object.
    fn layer(&mut self, path: &str, value: &Value) -> RepoLayer {
        let mut layer = RepoLayer::default();
        for (key, value) in self.object(path, value).into_iter().flatten() {
            let path = child(path, key);
            if let Some(flag) = flag_of(&mut layer, key) {
                *flag = self.notes.boolean(&path, value);
                continue;
            }
            match key.as_str() {
                "branchFrom" => layer.branch_from = self.nullable_string(&path, value),
                "branchPrefix" => layer.branch_prefix = self.notes.string(&path, value),
                "remoteOrigin" => layer.remote_origin = self.nullable_string(&path, value),
                "filesToCopy" => layer.files_to_copy = self.notes.strings(&path, value),
                "actionPreferences" => layer.action_preferences = self.prompts(&path, value),
                "scripts" => self.scripts(&path, value, &mut layer),
                key if agents::LAYER_KEYS.contains(&key) => {
                    self.agent_layer(&path, key, value, &mut layer);
                }
                key if REPOSITORY_PASS_THROUGH.contains(&key) => {}
                _ => self.notes.unknown(&path),
            }
        }
        layer
    }

    /// A layer's `scripts`: `setup` and `archive`.
    fn scripts(&mut self, path: &str, value: &Value, layer: &mut RepoLayer) {
        for (key, value) in self.object(path, value).into_iter().flatten() {
            let path = child(path, key);
            match key.as_str() {
                "setup" => layer.setup = self.nullable_string(&path, value),
                "archive" => layer.archive = self.nullable_string(&path, value),
                key if SCRIPTS_PASS_THROUGH.contains(&key) => {}
                _ => self.notes.unknown(&path),
            }
        }
    }

    fn rules(&mut self, path: &str, value: &Value) -> Vec<RepoRule> {
        let Some(rules) = value.as_array() else {
            self.notes.wrong_type(path, ValueKind::Array);
            return Vec::new();
        };
        rules
            .iter()
            .enumerate()
            .filter_map(|(index, rule)| self.rule(&diagnostics::item(path, index), rule))
            .collect()
    }

    fn rule(&mut self, path: &str, value: &Value) -> Option<RepoRule> {
        let object = self.object(path, value)?;
        let mut rule = RepoRule::default();
        for (key, value) in object {
            let path = child(path, key);
            match key.as_str() {
                "match" => rule.matches = self.rule_match(&path, value),
                "settings" => rule.settings = self.layer(&path, value),
                _ => self.notes.unknown(&path),
            }
        }
        Some(rule)
    }

    /// `match`: empty applies to every repository, one without a usable
    /// `path` to none.
    fn rule_match(&mut self, path: &str, value: &Value) -> RuleMatch {
        let Some(object) = self.object(path, value) else {
            return RuleMatch::Nothing;
        };
        if object.is_empty() {
            return RuleMatch::All;
        }
        let mut matches = RuleMatch::Nothing;
        for (key, value) in object {
            let path = child(path, key);
            match key.as_str() {
                "path" => match self.notes.string(&path, value) {
                    Some(fragment) if !fragment.trim_matches('/').is_empty() => {
                        matches = RuleMatch::Path(fragment);
                    }
                    Some(_) => self.notes.warn(&path, DiagnosticCode::EmptyValue),
                    None => {}
                },
                _ => self.notes.unknown(&path),
            }
        }
        if matches == RuleMatch::Nothing && !object.contains_key("path") {
            self.notes.warn(
                path,
                DiagnosticCode::MissingRequired {
                    key: "path".to_owned(),
                },
            );
        }
        matches
    }

    fn object<'a>(&mut self, path: &str, value: &'a Value) -> Option<&'a Map<String, Value>> {
        let object = value.as_object();
        if object.is_none() {
            self.notes.wrong_type(path, ValueKind::Table);
        }
        object
    }

    /// A string, or `null` for unset.
    fn nullable_string(&mut self, path: &str, value: &Value) -> Option<String> {
        if value.is_null() {
            None
        } else {
            self.notes.string(path, value)
        }
    }
}

/// The switch of `layer` that `key` names, if it is one.
fn flag_of<'a>(layer: &'a mut RepoLayer, key: &str) -> Option<&'a mut Option<bool>> {
    Some(match key {
        "deleteLocalBranchOnArchive" => &mut layer.delete_local_branch_on_archive,
        "showUpstreamIssues" => &mut layer.show_upstream_issues,
        "archiveAfterMerge" => &mut layer.archive_after_merge,
        "updateBaseAfterMerge" => &mut layer.update_base_after_merge,
        "setUpstreamOnPush" => &mut layer.set_upstream_on_push,
        _ => return None,
    })
}

/// Whether `app.<group>` holds settings: the schema closes every group,
/// so a key in one that no [`SettingId`] names is unknown.
fn is_app_group(group: &str) -> bool {
    SettingId::ALL.iter().any(|id| {
        id.key()
            .strip_prefix("app.")
            .and_then(|key| key.strip_prefix(group))
            .is_some_and(|key| key.starts_with('.'))
    })
}

impl Reader {
    /// `actionPreferences`: each prompt a string, or `null` for none.
    fn prompts(&mut self, path: &str, value: &Value) -> Prompts {
        let mut prompts = Prompts::default();
        for (key, value) in self.object(path, value).into_iter().flatten() {
            let path = child(path, key);
            let slot = match key.as_str() {
                "codeReview" => &mut prompts.code_review,
                "createPr" => &mut prompts.create_pr,
                "fixErrors" => &mut prompts.fix_errors,
                "resolveConflicts" => &mut prompts.resolve_conflicts,
                "branchRename" => &mut prompts.branch_rename,
                "general" => &mut prompts.general,
                _ => {
                    self.notes.unknown(&path);
                    continue;
                }
            };
            *slot = self.nullable_string(&path, value);
        }
        prompts
    }
}

#[cfg(test)]
mod tests;
