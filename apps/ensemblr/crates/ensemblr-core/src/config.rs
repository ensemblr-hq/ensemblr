//! `config.json`, the user's settings, as Ensemblr 0.2 writes it (ADR 0107;
//! `apps/ensemblr/schemas/config.schema.json`).
//!
//! Only the fields this phase uses are modelled. Each one validates on its
//! own and falls back to its own default; everything else is kept as it was
//! in [`Loaded::raw`]. A `schemaVersion` other than 1 is an error and the
//! whole file falls back. Phase 4 never writes the file.

use std::path::Path;

use serde_json::Value;

use crate::diagnostics::Diagnostic;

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
}

/// `app.git`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppGit {
    /// `branchPrefixSource`.
    pub branch_prefix_source: BranchPrefixSource,
    /// `branchPrefixCustom`, taken literally.
    pub branch_prefix_custom: String,
    /// `renameWorkspaceOnBranch`: the name follows a branch rename.
    pub rename_workspace_on_branch: bool,
    /// `deleteLocalBranchOnArchive`, the lowest layer of that setting.
    pub delete_local_branch_on_archive: bool,
}

impl Default for AppGit {
    /// The schema's defaults.
    fn default() -> Self {
        Self {
            branch_prefix_source: BranchPrefixSource::default(),
            branch_prefix_custom: String::new(),
            rename_workspace_on_branch: true,
            delete_local_branch_on_archive: false,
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
    #[expect(clippy::unimplemented, reason = "step 0 stub; Builder A implements it")]
    pub fn applies_to(&self, path: &Path) -> bool {
        let _ = path;
        unimplemented!()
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
#[expect(clippy::unimplemented, reason = "step 0 stub; Builder A implements it")]
pub fn parse(text: &str) -> Result<Loaded, Unparseable> {
    let _ = text;
    unimplemented!()
}
