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

mod agents;
pub mod patch;
pub mod resolve;
pub mod spec;

/// The file's name, in the config directory.
pub const FILE: &str = "config.json";

/// The fields of `config.json` the daemon uses.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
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
    let mut config = reader.root(&raw);
    config.terminal = TerminalConfig::from_raw(&raw);
    Ok(Loaded {
        config,
        raw,
        diagnostics: reader.notes.0,
    })
}

/// Keys this crate doesn't model, kept in [`Loaded::raw`] as they are.
const ROOT_PASS_THROUGH: [&str; 3] = ["$schema", "managed", "ui"];
const APP_PASS_THROUGH: [&str; 7] = [
    "appearance",
    "computeQueue",
    "concierge",
    "dictation",
    "experimental",
    "onboarding",
    "providers",
];
const REPOSITORY_PASS_THROUGH: [&str; 12] = [
    "autoRunAfterSetup",
    "showUpstreamIssues",
    "runScriptMode",
    "previewUrls",
    "previewUrlTemplate",
    "enterpriseDataPrivacy",
    "spotlightTesting",
    "ampExecutablePath",
    "copilotExecutablePath",
    "geminiExecutablePath",
    "opencodeExecutablePath",
    "actionPreferences",
];
const SCRIPTS_PASS_THROUGH: [&str; 2] = ["run", "runScripts"];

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
                "app" => self.app(&path, value, &mut config),
                "repositoryDefaults" => config.repository_defaults = self.layer(&path, value),
                "repositoryRules" => config.repository_rules = self.rules(&path, value),
                "environment" => {
                    config.environment = self.environment(&path, value).unwrap_or_default();
                }
                "security" => config.permission_mode = self.security(&path, value),
                key if ROOT_PASS_THROUGH.contains(&key) => {}
                _ => self.notes.unknown(&path),
            }
        }
        config
    }

    /// `app`, of which `git`, `general` and `models` are modelled.
    fn app(&mut self, path: &str, value: &Value, config: &mut UserConfig) {
        for (key, value) in self.object(path, value).into_iter().flatten() {
            let path = child(path, key);
            match key.as_str() {
                "git" => config.git = self.app_git(&path, value),
                "general" => self.general(&path, value, config),
                "models" => self.models(&path, value, config),
                key if APP_PASS_THROUGH.contains(&key) => {}
                _ => self.notes.unknown(&path),
            }
        }
    }

    fn app_git(&mut self, path: &str, value: &Value) -> AppGit {
        let defaults = AppGit::default();
        let mut git = AppGit::default();
        for (key, value) in self.object(path, value).into_iter().flatten() {
            let path = child(path, key);
            match key.as_str() {
                "branchPrefixSource" => {
                    git.branch_prefix_source = self
                        .prefix_source(&path, value)
                        .unwrap_or(defaults.branch_prefix_source);
                }
                "branchPrefixCustom" => {
                    git.branch_prefix_custom = self.notes.string(&path, value).unwrap_or_default();
                }
                "renameWorkspaceOnBranch" => {
                    git.rename_workspace_on_branch = self
                        .notes
                        .boolean(&path, value)
                        .unwrap_or(defaults.rename_workspace_on_branch);
                }
                "deleteLocalBranchOnArchive" => {
                    git.delete_local_branch_on_archive = self
                        .notes
                        .boolean(&path, value)
                        .unwrap_or(defaults.delete_local_branch_on_archive);
                }
                key => self.review_git(&path, key, value, &mut git),
            }
        }
        git
    }

    /// `app.git`'s phase 10 switches; anything else is unknown.
    fn review_git(&mut self, path: &str, key: &str, value: &Value, git: &mut AppGit) {
        let defaults = AppGit::default();
        let (field, default) = match key {
            "archiveAfterMerge" => (&mut git.archive_after_merge, defaults.archive_after_merge),
            "updateBaseAfterMerge" => (
                &mut git.update_base_after_merge,
                defaults.update_base_after_merge,
            ),
            "setUpstreamOnPush" => (&mut git.set_upstream_on_push, defaults.set_upstream_on_push),
            "coAuthorEnsemblr" => (&mut git.co_author_ensemblr, defaults.co_author_ensemblr),
            _ => {
                self.notes.unknown(path);
                return;
            }
        };
        *field = self.notes.boolean(path, value).unwrap_or(default);
    }

    fn prefix_source(&mut self, path: &str, value: &Value) -> Option<BranchPrefixSource> {
        let source = match self.notes.string(path, value)?.as_str() {
            "github-username" => BranchPrefixSource::GithubUsername,
            "custom" => BranchPrefixSource::Custom,
            "none" => BranchPrefixSource::None,
            _ => {
                self.notes.warn(path, DiagnosticCode::InvalidValue);
                return None;
            }
        };
        Some(source)
    }

    /// A `repositorySettings` object.
    fn layer(&mut self, path: &str, value: &Value) -> RepoLayer {
        let mut layer = RepoLayer::default();
        for (key, value) in self.object(path, value).into_iter().flatten() {
            let path = child(path, key);
            match key.as_str() {
                "branchFrom" => layer.branch_from = self.nullable_string(&path, value),
                "branchPrefix" => layer.branch_prefix = self.notes.string(&path, value),
                "remoteOrigin" => layer.remote_origin = self.nullable_string(&path, value),
                "deleteLocalBranchOnArchive" => {
                    layer.delete_local_branch_on_archive = self.notes.boolean(&path, value);
                }
                "filesToCopy" => layer.files_to_copy = self.notes.strings(&path, value),
                "scripts" => {
                    for (key, value) in self.object(&path, value).into_iter().flatten() {
                        let path = child(&path, key);
                        match key.as_str() {
                            "setup" => layer.setup = self.nullable_string(&path, value),
                            "archive" => layer.archive = self.nullable_string(&path, value),
                            key if SCRIPTS_PASS_THROUGH.contains(&key) => {}
                            _ => self.notes.unknown(&path),
                        }
                    }
                }
                key if agents::LAYER_KEYS.contains(&key) => {
                    self.agent_layer(&path, key, value, &mut layer);
                }
                "archiveAfterMerge" => layer.archive_after_merge = self.notes.boolean(&path, value),
                "updateBaseAfterMerge" => {
                    layer.update_base_after_merge = self.notes.boolean(&path, value);
                }
                "setUpstreamOnPush" => {
                    layer.set_upstream_on_push = self.notes.boolean(&path, value);
                }
                key if REPOSITORY_PASS_THROUGH.contains(&key) => {}
                _ => self.notes.unknown(&path),
            }
        }
        layer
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

#[cfg(test)]
mod tests {
    use std::path::Path;

    use serde_json::json;

    use super::{AppGit, BranchPrefixSource, RepoLayer, RepoRule, RuleMatch, Unparseable, parse};
    use crate::{Diagnostic, DiagnosticCode, Severity, ValueKind};

    fn warning(path: &str, code: DiagnosticCode) -> Diagnostic {
        Diagnostic {
            severity: Severity::Warning,
            path: path.to_owned(),
            code,
        }
    }

    #[test]
    fn an_empty_object_is_every_default() {
        let loaded = parse("{}").unwrap();

        assert_eq!(loaded.config, super::UserConfig::default());
        assert_eq!(loaded.diagnostics, []);
    }

    #[test]
    fn the_modelled_fields_are_read() {
        let loaded = parse(
            r#"{
                "$schema": "https://www.ensemblr.dev/schemas/config.schema.json",
                "schemaVersion": 1,
                "app": { "git": {
                    "branchPrefixSource": "custom",
                    "branchPrefixCustom": "feat/",
                    "renameWorkspaceOnBranch": false,
                    "deleteLocalBranchOnArchive": true
                } },
                "repositoryDefaults": {
                    "branchFrom": "develop", "remoteOrigin": null,
                    "filesToCopy": [".env", ".npmrc"],
                    "scripts": { "setup": "bun ci", "archive": null }
                },
                "repositoryRules": [
                    { "match": { "path": "api" }, "settings": { "branchPrefix": "api/" } },
                    { "settings": { "deleteLocalBranchOnArchive": true } }
                ]
            }"#,
        )
        .unwrap();

        assert_eq!(loaded.diagnostics, []);
        assert_eq!(
            loaded.config.git,
            AppGit {
                branch_prefix_source: BranchPrefixSource::Custom,
                branch_prefix_custom: "feat/".to_owned(),
                rename_workspace_on_branch: false,
                delete_local_branch_on_archive: true,
                ..AppGit::default()
            }
        );
        assert_eq!(
            loaded.config.repository_defaults,
            RepoLayer {
                branch_from: Some("develop".to_owned()),
                files_to_copy: Some(vec![".env".to_owned(), ".npmrc".to_owned()]),
                setup: Some("bun ci".to_owned()),
                ..RepoLayer::default()
            }
        );
        assert_eq!(
            loaded.config.repository_rules,
            [
                RepoRule {
                    matches: RuleMatch::Path("api".to_owned()),
                    settings: RepoLayer {
                        branch_prefix: Some("api/".to_owned()),
                        ..RepoLayer::default()
                    },
                },
                RepoRule {
                    matches: RuleMatch::All,
                    settings: RepoLayer {
                        delete_local_branch_on_archive: Some(true),
                        ..RepoLayer::default()
                    },
                },
            ]
        );
    }

    #[test]
    fn phase_10s_switches_and_review_model_are_read() {
        let loaded = parse(
            r#"{
                "app": {
                    "git": {
                        "archiveAfterMerge": true, "updateBaseAfterMerge": false,
                        "setUpstreamOnPush": false, "coAuthorEnsemblr": false
                    },
                    "models": { "reviewModel": "claude-opus-4-1", "reviewThinkingLevel": "high" }
                },
                "repositoryDefaults": {
                    "archiveAfterMerge": false, "updateBaseAfterMerge": true,
                    "setUpstreamOnPush": true
                }
            }"#,
        )
        .unwrap();

        assert_eq!(loaded.diagnostics, []);
        let git = &loaded.config.git;
        assert!(git.archive_after_merge);
        assert!(!git.update_base_after_merge);
        assert!(!git.set_upstream_on_push);
        assert!(!git.co_author_ensemblr);
        assert_eq!(
            loaded.config.review_model.as_deref(),
            Some("claude-opus-4-1")
        );
        assert_eq!(
            loaded.config.review_thinking,
            Some(ensemblr_base::ThinkingLevel::High)
        );
        let layer = &loaded.config.repository_defaults;
        assert_eq!(layer.archive_after_merge, Some(false));
        assert_eq!(layer.update_base_after_merge, Some(true));
        assert_eq!(layer.set_upstream_on_push, Some(true));

        let wrong = parse(r#"{ "app": { "git": { "coAuthorEnsemblr": "yes" } } }"#).unwrap();
        assert!(
            wrong.config.git.co_author_ensemblr,
            "falls back to the default"
        );
        assert_eq!(wrong.diagnostics.len(), 1);
    }

    #[test]
    fn one_bad_field_falls_back_alone() {
        let loaded = parse(
            r#"{ "app": { "git": {
                "branchPrefixSource": "gitlab-username",
                "branchPrefixCustom": "feat/",
                "renameWorkspaceOnBranch": "yes"
            } } }"#,
        )
        .unwrap();

        assert_eq!(
            loaded.config.git,
            AppGit {
                branch_prefix_custom: "feat/".to_owned(),
                ..AppGit::default()
            }
        );
        assert_eq!(
            loaded.diagnostics,
            [
                warning("$.app.git.branchPrefixSource", DiagnosticCode::InvalidValue),
                warning(
                    "$.app.git.renameWorkspaceOnBranch",
                    DiagnosticCode::WrongType {
                        expected: ValueKind::Boolean
                    }
                ),
            ]
        );
    }

    #[test]
    fn a_list_with_a_bad_item_falls_back_whole() {
        let loaded = parse(r#"{ "repositoryDefaults": { "filesToCopy": [".env", 3] } }"#).unwrap();

        assert_eq!(loaded.config.repository_defaults.files_to_copy, None);
        assert_eq!(
            loaded.diagnostics,
            [warning(
                "$.repositoryDefaults.filesToCopy[1]",
                DiagnosticCode::WrongType {
                    expected: ValueKind::String
                }
            )]
        );
    }

    #[test]
    fn an_unknown_key_is_diagnosed_and_kept() {
        let loaded =
            parse(r#"{ "theme": "dark", "app": { "git": { "signCommits": true } } }"#).unwrap();
        // Key order is the file's or sorted, whether or not another crate in
        // the build turns on serde_json's `preserve_order`.
        let mut diagnostics = loaded.diagnostics.clone();
        diagnostics.sort_by(|a, b| a.path.cmp(&b.path));

        assert_eq!(
            diagnostics,
            [
                warning("$.app.git.signCommits", DiagnosticCode::UnknownKey),
                warning("$.theme", DiagnosticCode::UnknownKey),
            ]
        );
        assert_eq!(loaded.raw["theme"], json!("dark"));
        assert_eq!(loaded.raw["app"]["git"]["signCommits"], json!(true));
    }

    #[test]
    fn what_isnt_modelled_passes_through_undiagnosed() {
        let loaded = parse(
            r#"{ "ui": { "anything": 1 }, "app": { "appearance": { "x": 2 }, "git": { "coAuthorEnsemblr": false } } }"#,
        )
        .unwrap();

        assert_eq!(loaded.diagnostics, []);
        assert_eq!(loaded.raw["ui"]["anything"], json!(1));
    }

    #[test]
    fn another_schema_version_falls_back_whole() {
        let loaded =
            parse(r#"{ "schemaVersion": 2, "app": { "git": { "branchPrefixSource": "none" } } }"#)
                .unwrap();

        assert_eq!(loaded.config, super::UserConfig::default());
        assert_eq!(
            loaded.diagnostics,
            [Diagnostic {
                severity: Severity::Error,
                path: "$.schemaVersion".to_owned(),
                code: DiagnosticCode::UnsupportedSchemaVersion { found: json!(2) },
            }]
        );
        assert_eq!(loaded.raw["schemaVersion"], json!(2));
    }

    #[test]
    fn text_that_isnt_json_is_unparseable_with_its_position() {
        assert_eq!(
            parse("{\n  \"app\": }"),
            Err(Unparseable {
                line: 2,
                column: 10
            })
        );
    }

    #[test]
    fn a_match_without_a_usable_path_matches_nothing() {
        let loaded = parse(
            r#"{ "repositoryRules": [ { "match": { "path": "" } }, { "match": { "other": 1 } }, { "match": {} } ] }"#,
        )
        .unwrap();
        let matches: Vec<&RuleMatch> = loaded
            .config
            .repository_rules
            .iter()
            .map(|rule| &rule.matches)
            .collect();

        assert_eq!(
            matches,
            [&RuleMatch::Nothing, &RuleMatch::Nothing, &RuleMatch::All]
        );
        assert_eq!(loaded.diagnostics.len(), 3, "{:?}", loaded.diagnostics);
    }

    #[test]
    fn a_rule_path_matches_on_segment_boundaries_ignoring_case() {
        let rule = |path: &str| RepoRule {
            matches: RuleMatch::Path(path.to_owned()),
            settings: RepoLayer::default(),
        };

        assert!(rule("api").applies_to(Path::new("/repos/api")));
        assert!(rule("API").applies_to(Path::new("/repos/api/")));
        assert!(rule("octocat/api").applies_to(Path::new("/home/u/octocat/api")));
        assert!(!rule("api").applies_to(Path::new("/repos/legacy-api")));
        assert!(!rule("octocat/api").applies_to(Path::new("/octocat/x/api")));
        assert!(RepoRule::default().applies_to(Path::new("/anything")));
        assert!(
            !RepoRule {
                matches: RuleMatch::Nothing,
                ..RepoRule::default()
            }
            .applies_to(Path::new("/anything"))
        );
    }
}
