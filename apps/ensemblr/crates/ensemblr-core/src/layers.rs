//! Which layer a setting comes from, per key (the guide's chapter 12,
//! "Layering"): the committed `settings.toml`, then the user's personal
//! overrides, then `config.json`'s repository rules and defaults, then the
//! built-in value. A personal value under a committed one is stored but
//! shadowed. `[scripts]` has no personal layer (Ensemblr 0.2 ADR 0041).
//! `[prompts]` is the exception: the user's own text outranks the committed
//! one, for them only ([`prompts`], phase 15 Q8).

pub mod prompts;

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::config::{BranchPrefixSource, RepoLayer, UserConfig};
use crate::forge::ForgeSetting;
use crate::permission::PermissionMode;
use crate::settings::{Prompts, RepoSettings};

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
#[serde(default)]
pub struct PersonalSettings {
    /// Personal files-to-copy patterns.
    pub file_include_globs: Option<Vec<String>>,
    /// A personal branch prefix.
    pub branch_prefix: Option<String>,
    /// A personal `branch_from`.
    pub branch_from: Option<String>,
    /// A personal `delete_local_branch_on_archive`.
    pub delete_local_branch_on_archive: Option<bool>,
    /// A personal `remote_origin` (phase 15).
    pub remote_origin: Option<String>,
    /// A personal `archive_after_merge` (phase 15).
    pub archive_after_merge: Option<bool>,
    /// A personal `update_base_after_merge` (phase 15).
    pub update_base_after_merge: Option<bool>,
    /// A personal `set_upstream_on_push` (phase 15).
    pub set_upstream_on_push: Option<bool>,
    /// A personal `show_upstream_issues` (phase 15).
    pub show_upstream_issues: Option<bool>,
    /// A personal `forge` (phase 27).
    pub forge: Option<ForgeSetting>,
    /// Personal variables for this Project's agents, run scripts and
    /// terminals, over `config.json`'s `environment` (phase 15; phase 9's
    /// layers). Secret values aren't here: phase 14's store keeps them.
    pub environment_variables: Option<BTreeMap<String, String>>,
    /// A personal Permission mode for this Project's Workspaces (phase 15).
    pub permission_mode: Option<PermissionMode>,
    /// The user's own `[prompts]`, each over the committed text (phase 15).
    pub prompts: Prompts,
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
    /// [`PersonalSettings::remote_origin`].
    RemoteOrigin(Option<String>),
    /// [`PersonalSettings::archive_after_merge`].
    ArchiveAfterMerge(Option<bool>),
    /// [`PersonalSettings::update_base_after_merge`].
    UpdateBaseAfterMerge(Option<bool>),
    /// [`PersonalSettings::set_upstream_on_push`].
    SetUpstreamOnPush(Option<bool>),
    /// [`PersonalSettings::show_upstream_issues`].
    ShowUpstreamIssues(Option<bool>),
    /// [`PersonalSettings::forge`].
    Forge(Option<ForgeSetting>),
    /// [`PersonalSettings::environment_variables`].
    EnvironmentVariables(Option<BTreeMap<String, String>>),
    /// [`PersonalSettings::permission_mode`].
    PermissionMode(Option<PermissionMode>),
    /// [`Prompts::code_review`] of [`PersonalSettings::prompts`]: one row
    /// per prompt, so writing one leaves the others.
    PromptCodeReview(Option<String>),
    /// [`Prompts::create_pr`].
    PromptCreatePr(Option<String>),
    /// [`Prompts::fix_errors`].
    PromptFixErrors(Option<String>),
    /// [`Prompts::resolve_conflicts`].
    PromptResolveConflicts(Option<String>),
    /// [`Prompts::branch_rename`].
    PromptBranchRename(Option<String>),
    /// [`Prompts::general`].
    PromptGeneral(Option<String>),
}

impl PersonalSettings {
    /// These settings with `setting` applied.
    #[must_use]
    pub fn with(&self, setting: PersonalSetting) -> Self {
        let mut next = self.clone();
        match setting {
            PersonalSetting::FileIncludeGlobs(value) => next.file_include_globs = value,
            PersonalSetting::BranchPrefix(value) => next.branch_prefix = value,
            PersonalSetting::BranchFrom(value) => next.branch_from = value,
            PersonalSetting::DeleteLocalBranchOnArchive(value) => {
                next.delete_local_branch_on_archive = value;
            }
            PersonalSetting::RemoteOrigin(value) => next.remote_origin = value,
            PersonalSetting::ArchiveAfterMerge(value) => next.archive_after_merge = value,
            PersonalSetting::UpdateBaseAfterMerge(value) => next.update_base_after_merge = value,
            PersonalSetting::SetUpstreamOnPush(value) => next.set_upstream_on_push = value,
            PersonalSetting::ShowUpstreamIssues(value) => next.show_upstream_issues = value,
            PersonalSetting::Forge(value) => next.forge = value,
            PersonalSetting::EnvironmentVariables(value) => next.environment_variables = value,
            PersonalSetting::PermissionMode(value) => next.permission_mode = value,
            PersonalSetting::PromptCodeReview(value) => next.prompts.code_review = value,
            PersonalSetting::PromptCreatePr(value) => next.prompts.create_pr = value,
            PersonalSetting::PromptFixErrors(value) => next.prompts.fix_errors = value,
            PersonalSetting::PromptResolveConflicts(value) => {
                next.prompts.resolve_conflicts = value;
            }
            PersonalSetting::PromptBranchRename(value) => next.prompts.branch_rename = value,
            PersonalSetting::PromptGeneral(value) => next.prompts.general = value,
        }
        next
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

impl Layers<'_> {
    /// Returns what `key` reads from the first of `config.json`'s layers that
    /// sets it, with which one: the last matching rule, then
    /// `repositoryDefaults`.
    pub(crate) fn user<T>(&self, key: impl Fn(&RepoLayer) -> Option<T>) -> Option<(T, Provenance)> {
        self.config
            .rule_value(self.project_path, &key)
            .map(|value| (value, Provenance::UserRule))
            .or_else(|| {
                key(&self.config.repository_defaults).map(|value| (value, Provenance::UserDefault))
            })
    }
}

/// The `git.forge` setting in effect and where it came from: the committed
/// one, then the user's personal one for this Project (a personal value
/// under a committed one is stored but shadowed, as for every other
/// repository setting), then the built-in [`ForgeSetting::Auto`].
#[must_use]
pub fn forge(layers: &Layers<'_>) -> (ForgeSetting, Provenance) {
    layers
        .committed
        .git
        .forge
        .map(|setting| (setting, Provenance::Committed))
        .or_else(|| {
            layers
                .personal
                .forge
                .map(|setting| (setting, Provenance::Personal))
        })
        .unwrap_or((ForgeSetting::Auto, Provenance::BuiltIn))
}

/// Returns the pattern lines of `text`, a `.worktreeinclude`: each without
/// its trailing space, leaving out blank lines and lines that start with `#`.
pub fn include_patterns(text: &str) -> impl Iterator<Item = &str> {
    text.lines()
        .map(str::trim_end)
        .filter(|line| !line.trim_start().is_empty() && !line.starts_with('#'))
}

/// Returns the files-to-copy patterns and where they came from: the first layer
/// of `layers` that declares any, not a union. `worktree_include` is the text
/// of the `.worktreeinclude` in use; one with no pattern lines declares nothing.
/// An empty list anywhere else declares, and copies nothing.
#[must_use]
pub fn files_to_copy(
    worktree_include: Option<&str>,
    layers: &Layers<'_>,
) -> (Vec<String>, Provenance) {
    let included: Vec<String> = worktree_include
        .into_iter()
        .flat_map(include_patterns)
        .map(str::to_owned)
        .collect();
    if !included.is_empty() {
        return (included, Provenance::WorktreeInclude);
    }
    let declared =
        |globs: &Option<Vec<String>>, provenance| globs.clone().map(|globs| (globs, provenance));
    declared(&layers.committed.file_include_globs, Provenance::Committed)
        .or_else(|| declared(&layers.personal.file_include_globs, Provenance::Personal))
        .or_else(|| layers.user(|layer| layer.files_to_copy.clone()))
        .unwrap_or_else(|| {
            let built_in = BUILT_IN_FILES_TO_COPY.iter().map(|glob| (*glob).to_owned());
            (built_in.collect(), Provenance::BuiltIn)
        })
}

/// The prefix of a new branch: `[git] branch_prefix` always wins, then the
/// personal one, then `config.json`'s rules and defaults, then
/// `app.git.branchPrefixSource`, which for `github-username` is
/// `<gh_login>/` (nothing when `gh_login` is `None`).
#[must_use]
pub fn branch_prefix(layers: &Layers<'_>, gh_login: Option<&str>) -> String {
    let app = &layers.config.git;
    layers
        .committed
        .git
        .branch_prefix
        .clone()
        .or_else(|| layers.personal.branch_prefix.clone())
        .or_else(|| {
            layers
                .user(|layer| layer.branch_prefix.clone())
                .map(|(prefix, _)| prefix)
        })
        .unwrap_or_else(|| match app.branch_prefix_source {
            BranchPrefixSource::GithubUsername => gh_login
                .map(|login| format!("{login}/"))
                .unwrap_or_default(),
            BranchPrefixSource::Custom => app.branch_prefix_custom.clone(),
            BranchPrefixSource::None => String::new(),
        })
}

/// `value`, unless it is blank.
fn named(value: Option<&str>) -> Option<String> {
    value
        .filter(|name| !name.trim().is_empty())
        .map(str::to_owned)
}

/// What new Workspaces fork from, if any layer says. A blank value says
/// nothing.
#[must_use]
pub fn branch_from(layers: &Layers<'_>) -> Option<String> {
    named(layers.committed.git.branch_from.as_deref())
        .or_else(|| named(layers.personal.branch_from.as_deref()))
        .or_else(|| {
            layers
                .user(|layer| named(layer.branch_from.as_deref()))
                .map(|(name, _)| name)
        })
}

/// The remote, [`DEFAULT_REMOTE`] unless a layer names another: the
/// committed one, the personal one (phase 15), `config.json`'s. A blank
/// value says nothing.
#[must_use]
pub fn remote(layers: &Layers<'_>) -> String {
    named(layers.committed.git.remote_origin.as_deref())
        .or_else(|| named(layers.personal.remote_origin.as_deref()))
        .or_else(|| {
            layers
                .user(|layer| named(layer.remote_origin.as_deref()))
                .map(|(name, _)| name)
        })
        .unwrap_or_else(|| DEFAULT_REMOTE.to_owned())
}

/// Whether archiving deletes a cut Workspace's local branch.
#[must_use]
pub fn delete_local_branch_on_archive(layers: &Layers<'_>) -> bool {
    layers
        .committed
        .git
        .delete_local_branch_on_archive
        .or(layers.personal.delete_local_branch_on_archive)
        .or_else(|| {
            layers
                .user(|layer| layer.delete_local_branch_on_archive)
                .map(|(delete, _)| delete)
        })
        .unwrap_or(layers.config.git.delete_local_branch_on_archive)
}

/// The setup command: committed, then `config.json`'s rules and defaults.
/// No personal layer. A blank command, which a layer may set to switch a
/// lower one off, runs nothing.
#[must_use]
pub fn setup_command(layers: &Layers<'_>) -> Option<String> {
    command(layers.committed.scripts.setup.clone(), layers, |layer| {
        layer.setup.clone()
    })
}

/// The archive command, layered as [`setup_command`].
#[must_use]
pub fn archive_command(layers: &Layers<'_>) -> Option<String> {
    command(layers.committed.scripts.archive.clone(), layers, |layer| {
        layer.archive.clone()
    })
}

/// `committed`, else the user's layers' `key`, unless it is blank.
fn command(
    committed: Option<String>,
    layers: &Layers<'_>,
    key: impl Fn(&RepoLayer) -> Option<String>,
) -> Option<String> {
    committed
        .or_else(|| layers.user(key).map(|(command, _)| command))
        .filter(|command| !command.trim().is_empty())
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{
        Layers, PersonalSetting, PersonalSettings, Provenance, archive_command, branch_from,
        branch_prefix, delete_local_branch_on_archive, files_to_copy, remote, setup_command,
    };
    use crate::config::{AppGit, BranchPrefixSource, RepoLayer, RepoRule, RuleMatch, UserConfig};
    use crate::settings::{GitSettings, RepoSettings, Scripts};

    const PROJECT: &str = "/root/repos/api";

    fn globs(globs: &[&str]) -> Vec<String> {
        globs.iter().map(|glob| (*glob).to_owned()).collect()
    }

    fn rule(path: &str, settings: RepoLayer) -> RepoRule {
        RepoRule {
            matches: RuleMatch::Path(path.to_owned()),
            settings,
        }
    }

    fn copies(globs: &[&str]) -> RepoLayer {
        RepoLayer {
            files_to_copy: Some(self::globs(globs)),
            ..RepoLayer::default()
        }
    }

    fn layers<'a>(
        committed: &'a RepoSettings,
        personal: &'a PersonalSettings,
        config: &'a UserConfig,
    ) -> Layers<'a> {
        Layers {
            committed,
            personal,
            config,
            project_path: Path::new(PROJECT),
        }
    }

    fn copy(include: Option<&str>, layers: &Layers<'_>) -> (String, Provenance) {
        let (globs, provenance) = files_to_copy(include, layers);
        (globs.join(","), provenance)
    }

    /// Every layer sets files to copy; each step takes away the one above.
    #[test]
    fn files_to_copy_come_from_the_first_layer_that_declares_them() {
        let committed = RepoSettings {
            file_include_globs: Some(globs(&["committed"])),
            ..RepoSettings::default()
        };
        let personal = PersonalSettings {
            file_include_globs: Some(globs(&["personal"])),
            ..PersonalSettings::default()
        };
        let config = UserConfig {
            repository_defaults: copies(&["default"]),
            repository_rules: vec![
                rule("api", copies(&["early rule"])),
                rule("api", copies(&["rule"])),
                rule("web", copies(&["other repository"])),
            ],
            ..UserConfig::default()
        };
        let defaults_only = UserConfig {
            repository_rules: Vec::new(),
            ..config.clone()
        };
        let none = RepoSettings::default();
        let nobody = PersonalSettings::default();
        let empty = UserConfig::default();
        let all = layers(&committed, &personal, &config);

        assert_eq!(
            copy(Some("# a comment\n\n.env.local  \n"), &all),
            (".env.local".to_owned(), Provenance::WorktreeInclude)
        );
        assert_eq!(
            copy(Some("# only a comment\n"), &all),
            ("committed".to_owned(), Provenance::Committed)
        );
        assert_eq!(
            copy(None, &layers(&none, &personal, &config)),
            ("personal".to_owned(), Provenance::Personal)
        );
        assert_eq!(
            copy(None, &layers(&none, &nobody, &config)),
            ("rule".to_owned(), Provenance::UserRule)
        );
        assert_eq!(
            copy(None, &layers(&none, &nobody, &defaults_only)),
            ("default".to_owned(), Provenance::UserDefault)
        );
        assert_eq!(
            copy(None, &layers(&none, &nobody, &empty)),
            (".env*".to_owned(), Provenance::BuiltIn)
        );
    }

    #[test]
    fn an_empty_list_declares_and_copies_nothing() {
        let committed = RepoSettings {
            file_include_globs: Some(Vec::new()),
            ..RepoSettings::default()
        };
        let personal = PersonalSettings {
            file_include_globs: Some(globs(&["shadowed"])),
            ..PersonalSettings::default()
        };

        assert_eq!(
            files_to_copy(None, &layers(&committed, &personal, &UserConfig::default())),
            (Vec::new(), Provenance::Committed)
        );
    }

    #[test]
    fn a_committed_prefix_shadows_a_personal_one() {
        let committed = RepoSettings {
            git: GitSettings {
                branch_prefix: Some("team/".to_owned()),
                ..GitSettings::default()
            },
            ..RepoSettings::default()
        };
        let personal =
            PersonalSettings::default().with(PersonalSetting::BranchPrefix(Some("me/".to_owned())));
        let config = UserConfig::default();
        let none = RepoSettings::default();

        assert_eq!(
            branch_prefix(&layers(&committed, &personal, &config), Some("octocat")),
            "team/"
        );
        assert_eq!(
            branch_prefix(&layers(&none, &personal, &config), Some("octocat")),
            "me/"
        );
    }

    #[test]
    fn without_a_prefix_anywhere_the_app_setting_decides() {
        let none = RepoSettings::default();
        let nobody = PersonalSettings::default();
        let source = |branch_prefix_source| UserConfig {
            git: AppGit {
                branch_prefix_source,
                branch_prefix_custom: "custom-".to_owned(),
                ..AppGit::default()
            },
            ..UserConfig::default()
        };
        let prefix =
            |config: &UserConfig, login| branch_prefix(&layers(&none, &nobody, config), login);
        let ruled = UserConfig {
            repository_rules: vec![rule(
                "api",
                RepoLayer {
                    branch_prefix: Some("api/".to_owned()),
                    ..RepoLayer::default()
                },
            )],
            ..source(BranchPrefixSource::None)
        };
        let github = source(BranchPrefixSource::GithubUsername);

        assert_eq!(prefix(&github, Some("octocat")), "octocat/");
        assert_eq!(prefix(&github, None), "");
        assert_eq!(
            prefix(&source(BranchPrefixSource::Custom), Some("octocat")),
            "custom-"
        );
        assert_eq!(
            prefix(&source(BranchPrefixSource::None), Some("octocat")),
            ""
        );
        assert_eq!(prefix(&ruled, Some("octocat")), "api/");
    }

    #[test]
    fn branch_from_and_remote_skip_blank_values() {
        let committed = RepoSettings {
            git: GitSettings {
                branch_from: Some(" ".to_owned()),
                remote_origin: Some(String::new()),
                ..GitSettings::default()
            },
            ..RepoSettings::default()
        };
        let personal = PersonalSettings {
            branch_from: Some("develop".to_owned()),
            ..PersonalSettings::default()
        };
        let config = UserConfig {
            repository_defaults: RepoLayer {
                remote_origin: Some("upstream".to_owned()),
                ..RepoLayer::default()
            },
            ..UserConfig::default()
        };
        let none = RepoSettings::default();
        let empty = UserConfig::default();

        assert_eq!(
            branch_from(&layers(&committed, &personal, &config)).as_deref(),
            Some("develop")
        );
        assert_eq!(remote(&layers(&committed, &personal, &config)), "upstream");
        assert_eq!(remote(&layers(&none, &personal, &empty)), "origin");
    }

    #[test]
    fn deleting_the_branch_on_archive_falls_through_every_layer() {
        let none = RepoSettings::default();
        let nobody = PersonalSettings::default();
        let app = UserConfig {
            git: AppGit {
                delete_local_branch_on_archive: true,
                ..AppGit::default()
            },
            ..UserConfig::default()
        };
        let personal = PersonalSettings {
            delete_local_branch_on_archive: Some(false),
            ..PersonalSettings::default()
        };
        let committed = RepoSettings {
            git: GitSettings {
                delete_local_branch_on_archive: Some(true),
                ..GitSettings::default()
            },
            ..RepoSettings::default()
        };
        let empty = UserConfig::default();

        assert!(!delete_local_branch_on_archive(&layers(
            &none, &nobody, &empty
        )));
        assert!(delete_local_branch_on_archive(&layers(
            &none, &nobody, &app
        )));
        assert!(!delete_local_branch_on_archive(&layers(
            &none, &personal, &app
        )));
        assert!(delete_local_branch_on_archive(&layers(
            &committed, &personal, &app
        )));
    }

    #[test]
    fn the_setup_command_has_no_personal_layer_and_a_blank_one_switches_it_off() {
        let config = UserConfig {
            repository_defaults: RepoLayer {
                setup: Some("bun ci".to_owned()),
                archive: Some("bun run clean".to_owned()),
                ..RepoLayer::default()
            },
            ..UserConfig::default()
        };
        let committed = |setup: &str| RepoSettings {
            scripts: Scripts {
                setup: Some(setup.to_owned()),
                ..Scripts::default()
            },
            ..RepoSettings::default()
        };
        let nobody = PersonalSettings::default();
        let none = RepoSettings::default();
        let just = committed("just setup");
        let blank = committed("");

        assert_eq!(
            setup_command(&layers(&none, &nobody, &config)).as_deref(),
            Some("bun ci")
        );
        assert_eq!(
            setup_command(&layers(&just, &nobody, &config)).as_deref(),
            Some("just setup")
        );
        assert_eq!(setup_command(&layers(&blank, &nobody, &config)), None);
        assert_eq!(
            archive_command(&layers(&just, &nobody, &config)).as_deref(),
            Some("bun run clean")
        );
    }
}
