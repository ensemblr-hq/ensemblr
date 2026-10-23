//! Which layer a setting comes from, per key (the guide's chapter 12,
//! "Layering"): the committed `settings.toml`, then the user's personal
//! overrides, then `config.json`'s repository rules and defaults, then the
//! built-in value. A personal value under a committed one is stored but
//! shadowed. `[scripts]` has no personal layer (Ensemblr 0.2 ADR 0041).

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::config::UserConfig;
use crate::settings::RepoSettings;

/// The patterns a new worktree copies when no layer declares any.
pub const BUILT_IN_FILES_TO_COPY: &[&str] = &[".env*"];

/// The remote when no layer names one.
pub const DEFAULT_REMOTE: &str = "origin";

/// Where a value came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Provenance {
    /// The Project's `.worktreeinclude`, which outranks everything for the
    /// files to copy.
    WorktreeInclude,
    /// The committed `.ensemblr/settings.toml`.
    Committed,
    /// The user's personal override for this Project.
    Personal,
    /// A matching `config.json` repository rule.
    UserRule,
    /// `config.json`'s `repositoryDefaults` or `app.git`.
    UserDefault,
    /// The built-in value.
    BuiltIn,
}

/// The user's personal overrides for one Project, kept in this Machine's
/// local store, never synced (ADR 0113).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PersonalSettings {
    /// Personal files-to-copy patterns.
    pub file_include_globs: Option<Vec<String>>,
    /// A personal branch prefix.
    pub branch_prefix: Option<String>,
    /// A personal `branch_from`.
    pub branch_from: Option<String>,
    /// A personal `delete_local_branch_on_archive`.
    pub delete_local_branch_on_archive: Option<bool>,
}

/// One personal override, set to a value or cleared with `None`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "key", content = "value", rename_all = "snake_case")]
pub enum PersonalSetting {
    /// [`PersonalSettings::file_include_globs`].
    FileIncludeGlobs(Option<Vec<String>>),
    /// [`PersonalSettings::branch_prefix`].
    BranchPrefix(Option<String>),
    /// [`PersonalSettings::branch_from`].
    BranchFrom(Option<String>),
    /// [`PersonalSettings::delete_local_branch_on_archive`].
    DeleteLocalBranchOnArchive(Option<bool>),
}

impl PersonalSettings {
    /// These settings with `setting` applied.
    #[must_use]
    pub fn with(&self, setting: PersonalSetting) -> Self {
        match setting {
            PersonalSetting::FileIncludeGlobs(value) => Self {
                file_include_globs: value,
                ..self.clone()
            },
            PersonalSetting::BranchPrefix(value) => Self {
                branch_prefix: value,
                ..self.clone()
            },
            PersonalSetting::BranchFrom(value) => Self {
                branch_from: value,
                ..self.clone()
            },
            PersonalSetting::DeleteLocalBranchOnArchive(value) => Self {
                delete_local_branch_on_archive: value,
                ..self.clone()
            },
        }
    }
}

/// Every layer for one Project's worktree.
#[derive(Debug, Clone, Copy)]
pub struct Layers<'a> {
    /// The worktree's committed `settings.toml`.
    pub committed: &'a RepoSettings,
    /// The user's overrides for the Project.
    pub personal: &'a PersonalSettings,
    /// `config.json`.
    pub config: &'a UserConfig,
    /// The Project's path, which `config.json`'s rules match against.
    pub project_path: &'a Path,
}

/// The files-to-copy patterns and where they came from: the first layer
/// that declares any, not a union. `worktree_include` is the text of the
/// `.worktreeinclude` in use; one with no pattern lines declares nothing.
#[must_use]
#[expect(clippy::unimplemented, reason = "step 0 stub; Builder A implements it")]
pub fn files_to_copy(
    worktree_include: Option<&str>,
    layers: &Layers<'_>,
) -> (Vec<String>, Provenance) {
    let _ = (worktree_include, layers);
    unimplemented!()
}

/// The prefix of a new branch: `[git] branch_prefix` always wins, then the
/// personal one, then `config.json`'s rules and defaults, then
/// `app.git.branchPrefixSource`, which for `github-username` is
/// `<gh_login>/` (nothing when `gh_login` is `None`).
#[must_use]
#[expect(clippy::unimplemented, reason = "step 0 stub; Builder A implements it")]
pub fn branch_prefix(layers: &Layers<'_>, gh_login: Option<&str>) -> String {
    let _ = (layers, gh_login);
    unimplemented!()
}

/// What new Workspaces fork from, if any layer says.
#[must_use]
#[expect(clippy::unimplemented, reason = "step 0 stub; Builder A implements it")]
pub fn branch_from(layers: &Layers<'_>) -> Option<String> {
    let _ = layers;
    unimplemented!()
}

/// The remote, [`DEFAULT_REMOTE`] unless a layer names another.
#[must_use]
#[expect(clippy::unimplemented, reason = "step 0 stub; Builder A implements it")]
pub fn remote(layers: &Layers<'_>) -> String {
    let _ = layers;
    unimplemented!()
}

/// Whether archiving deletes a cut Workspace's local branch.
#[must_use]
#[expect(clippy::unimplemented, reason = "step 0 stub; Builder A implements it")]
pub fn delete_local_branch_on_archive(layers: &Layers<'_>) -> bool {
    let _ = layers;
    unimplemented!()
}

/// The setup command: committed, then `config.json`'s rules and defaults.
/// No personal layer.
#[must_use]
#[expect(clippy::unimplemented, reason = "step 0 stub; Builder A implements it")]
pub fn setup_command(layers: &Layers<'_>) -> Option<String> {
    let _ = layers;
    unimplemented!()
}

/// The archive command, layered as [`setup_command`].
#[must_use]
#[expect(clippy::unimplemented, reason = "step 0 stub; Builder A implements it")]
pub fn archive_command(layers: &Layers<'_>) -> Option<String> {
    let _ = layers;
    unimplemented!()
}
