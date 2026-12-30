//! Phase 15's command labels, pane names, and what its failure and notice
//! codes say (ADR 0115): one arm per code. Step 0 wrote them; each Builder
//! may reword the arms of its own codes.

use std::path::Path;

use ensemblr_client::settings::{IoKind, PublishProblem, SettingsFailure, SettingsNotice};
use ensemblr_core::forge::Forge;
use ensemblr_core::product::Product;
use ensemblr_core::root::RootProblem;
use ensemblr_core::setup::SettingsPane;

use crate::command::settings::{SettingsCommand, ThemeChoice};

use ensemblr_lang::Msg;

use crate::strings::forge::forge_arg;
use crate::strings::{msg, tr, tr_with};

/// What each phase 15 command is called in the menus and the palette.
pub(crate) fn label(command: SettingsCommand) -> &'static str {
    match command {
        SettingsCommand::OpenSettings => tr("settings-command-open-settings"),
        SettingsCommand::CloseSettings => tr("settings-command-close-settings"),
        SettingsCommand::OpenSettingsPane(pane) => pane_name(pane),
        SettingsCommand::OpenRepoSettings => tr("settings-command-open-repo-settings"),
        SettingsCommand::OpenRepoAutomations => tr("settings-command-open-repo-automations"),
        SettingsCommand::ShowPalette => tr("settings-command-show-palette"),
        SettingsCommand::RunSetupWizard => tr("settings-command-run-setup-wizard"),
        SettingsCommand::RecheckSetup => tr("settings-command-recheck-setup"),
        SettingsCommand::CopyDiagnosticsBundle => tr("settings-command-copy-diagnostics"),
        SettingsCommand::OpenConfigFile => tr("settings-command-open-config-file"),
        SettingsCommand::SetTheme(theme) => theme_name(theme),
        SettingsCommand::OpenInPrimary => tr("settings-command-open-in-primary"),
        SettingsCommand::OpenInMenu => tr("settings-command-open-in-menu"),
        SettingsCommand::OpenInTarget(_) => tr("settings-command-open-in-target"),
        SettingsCommand::CopyWorkspacePath => tr("settings-command-copy-path"),
        SettingsCommand::OpenHostedProject => tr("settings-command-open-hosted-project"),
        SettingsCommand::QuickStartProject => tr("settings-command-quick-start"),
    }
}

/// View's submenu of Settings panes (phase 15, Builder B).
pub(crate) const SETTINGS_SUBMENU: Msg = msg("settings-submenu-settings");
/// The app menu's item for the Integrations pane.
pub(crate) const INTEGRATIONS_MENU: Msg = msg("settings-pane-integrations-menu");

/// View's submenu of themes (phase 15, Builder B).
pub(crate) const APPEARANCE_SUBMENU: Msg = msg("settings-submenu-appearance");

/// A Settings pane's name, in the nav and after "Settings:" in the
/// palette.
pub(crate) fn pane_name(pane: SettingsPane) -> &'static str {
    match pane {
        SettingsPane::About => tr("settings-pane-about"),
        SettingsPane::General => tr("settings-pane-general"),
        SettingsPane::Models => tr("settings-pane-models"),
        SettingsPane::Harnesses => tr("settings-pane-harnesses"),
        SettingsPane::Memory | SettingsPane::RepoMemory => tr("settings-pane-memory"),
        SettingsPane::Environment
        | SettingsPane::RepoEnvironment
        | SettingsPane::Git
        | SettingsPane::RepoGit
        | SettingsPane::Automations
        | SettingsPane::RepoAutomations => shared_pane_name(pane),
        SettingsPane::Appearance => tr("settings-pane-appearance"),
        SettingsPane::Integrations => tr("settings-pane-integrations"),
        SettingsPane::Environments => tr("settings-pane-environments"),
        SettingsPane::Diagnostics => tr("settings-pane-diagnostics"),
        SettingsPane::Shortcuts => tr("settings-pane-shortcuts"),
        SettingsPane::Experimental => tr("settings-pane-experimental"),
        SettingsPane::RepoSecrets => tr("settings-pane-secrets"),
        SettingsPane::RepoIssues => tr("settings-pane-issues"),
        SettingsPane::RepoScripts => tr("settings-pane-scripts"),
        SettingsPane::RepoSettingsFile => tr("settings-pane-settings-file"),
        SettingsPane::RepoActions => tr("settings-pane-actions"),
        SettingsPane::RepoSecurity => tr("settings-pane-security"),
    }
}

/// Returns the name of a `pane` offered under both You and Repository.
fn shared_pane_name(pane: SettingsPane) -> &'static str {
    match pane {
        SettingsPane::Environment | SettingsPane::RepoEnvironment => tr("settings-pane-variables"),
        SettingsPane::Git | SettingsPane::RepoGit => tr("settings-pane-git"),
        _ => tr("automations-title"),
    }
}

/// A theme's name.
pub(crate) fn theme_name(theme: ThemeChoice) -> &'static str {
    match theme {
        ThemeChoice::System => tr("settings-theme-system"),
        ThemeChoice::Light => tr("settings-theme-light"),
        ThemeChoice::Dark => tr("settings-theme-dark"),
    }
}

/// What a phase 15 refusal says, in a toast or under the row it is about.
pub(crate) fn failure(failure: &SettingsFailure) -> String {
    match failure {
        SettingsFailure::SettingLocked { .. } => tr("settings-failure-locked").to_owned(),
        SettingsFailure::InvalidSetting { .. } => tr("settings-failure-invalid").to_owned(),
        SettingsFailure::SettingNotWritable { .. } => {
            tr("settings-failure-not-writable").to_owned()
        }
        SettingsFailure::ConfigChangedOnDisk => tr("settings-failure-config-changed").to_owned(),
        SettingsFailure::WriteFailed { path, kind } => write_failed(path, *kind),
        SettingsFailure::RootRefused { problem } => root_problem(*problem),
        SettingsFailure::RootFromEnvironment => {
            let variable = Product::built().channel.spec().environment.root;
            tr_with(
                "settings-failure-root-from-environment",
                &[("variable", variable.into())],
            )
        }
        SettingsFailure::UnknownOpenTarget { .. } => {
            tr("settings-failure-unknown-open-target").to_owned()
        }
        SettingsFailure::LaunchFailed { status } => status.map_or_else(
            || tr("settings-failure-launch-failed").to_owned(),
            |status| {
                tr_with(
                    "settings-failure-launch-exited",
                    &[("status", status.into())],
                )
            },
        ),
        SettingsFailure::PreviewStale => tr("settings-failure-preview-stale").to_owned(),
        SettingsFailure::MergeConflicted { count } => tr_with(
            "settings-failure-merge-conflicted",
            &[("count", (*count).into())],
        ),
        SettingsFailure::RootSettingsStagedOrConflicted => {
            tr("settings-failure-root-settings-staged").to_owned()
        }
        SettingsFailure::PublishFailed { forge, .. } => tr_with(
            "settings-failure-publish-failed",
            &[forge_arg(Some(*forge))],
        ),
    }
}

/// Why a file wasn't written.
fn write_failed(path: &Path, kind: IoKind) -> String {
    let path = path.display().to_string();
    let args = [("path", path.into())];
    match kind {
        IoKind::PermissionDenied => tr_with("settings-write-permission-denied", &args),
        IoKind::NoSpace => tr_with("settings-write-no-space", &args),
        IoKind::ReadOnly => tr_with("settings-write-read-only", &args),
        IoKind::Other => tr_with("settings-write-other", &args),
    }
}

/// Why a folder can't be the root.
pub(crate) fn root_problem(problem: RootProblem) -> String {
    match problem {
        RootProblem::Relative => tr("settings-root-relative").to_owned(),
        RootProblem::NotADirectory => tr("settings-root-not-a-directory").to_owned(),
        RootProblem::NotWritable => tr("settings-root-not-writable").to_owned(),
        RootProblem::UnmanagedContent { entries } => tr_with(
            "settings-root-unmanaged-content",
            &[("entries", entries.into())],
        ),
        RootProblem::Forbidden => tr("settings-root-forbidden").to_owned(),
    }
}

/// What a phase 15 notice says.
pub(crate) fn notice(notice: &SettingsNotice) -> String {
    match notice {
        SettingsNotice::PublishSkipped { reason } => match reason {
            PublishProblem::GhMissing => tr("settings-notice-publish-gh-missing").to_owned(),
            PublishProblem::GlabMissing => tr("settings-notice-publish-glab-missing").to_owned(),
            PublishProblem::GhSignedOut => tr("settings-notice-publish-gh-signed-out").to_owned(),
            PublishProblem::GlabSignedOut => {
                tr("settings-notice-publish-glab-signed-out").to_owned()
            }
            PublishProblem::OwnerRefused => tr("settings-notice-publish-owner-refused").to_owned(),
            PublishProblem::Failed => tr_with(
                "settings-notice-publish-failed",
                &[forge_arg(Some(Forge::Github))],
            ),
            PublishProblem::GlabFailed => tr_with(
                "settings-notice-publish-failed",
                &[forge_arg(Some(Forge::Gitlab))],
            ),
        },
        SettingsNotice::UnregisteredClonesFound { count } => tr_with(
            "settings-notice-unregistered-clones",
            &[("count", (*count).into())],
        ),
    }
}

/// Open repository's title.
pub(crate) const OPEN_TITLE: Msg = msg("settings-open-title");
/// The label above its address field.
pub(crate) const OPEN_ADDRESS: Msg = msg("settings-open-address");
/// Its address field's placeholder.
pub(crate) const OPEN_FILTER: Msg = msg("settings-open-filter");
/// The label above its list.
pub(crate) const OPEN_RECENT: Msg = msg("settings-open-recent");
/// What its list says while the forges answer.
pub(crate) const OPEN_LOADING: Msg = msg("settings-open-loading");
/// What its list says when nothing matches.
pub(crate) const OPEN_NO_RESULTS: Msg = msg("settings-open-no-results");
/// The pill of an internal project.
pub(crate) const GITLAB_INTERNAL: Msg = msg("settings-gitlab-internal");
/// What its list says when no forge is signed in.
pub(crate) const OPEN_SIGNED_OUT: Msg = msg("settings-open-signed-out");
/// Quick start: the label above the owner select.
pub(crate) const QUICK_START_OWNER: Msg = msg("settings-quick-start-owner");
/// Quick start's only owner choice when no forge is signed in.
pub(crate) const QUICK_START_THIS_COMPUTER: Msg = msg("settings-quick-start-this-computer");
/// Quick start's note under it.
pub(crate) const QUICK_START_LOCAL_ONLY: Msg = msg("settings-quick-start-local-only");

/// Quick start's owner select while `forge` is asked for its owners.
pub(crate) fn quick_start_loading(forge: Option<Forge>) -> String {
    tr_with("settings-quick-start-loading", &[forge_arg(forge)])
}

/// What a forge's mark stands for: `forge` on `host`.
pub(crate) fn forge_mark(forge: Option<Forge>, host: &str) -> String {
    tr_with(
        "settings-forge-mark",
        &[forge_arg(forge), ("host", host.into())],
    )
}

/// A GitLab namespace the user owns, in the owner menu.
pub(crate) fn gitlab_you(path: &str) -> String {
    tr_with("settings-quick-start-gitlab-you", &[("path", path.into())])
}

#[cfg(test)]
mod publish_failure_tests {
    use super::*;

    #[test]
    fn a_publish_failure_names_the_forge_of_the_owner() {
        let skipped = |reason| notice(&SettingsNotice::PublishSkipped { reason });
        assert!(skipped(PublishProblem::Failed).contains("GitHub"));
        assert!(skipped(PublishProblem::GlabFailed).contains("GitLab"));
        let failed = |forge| {
            failure(&SettingsFailure::PublishFailed {
                status: None,
                forge,
            })
        };
        assert!(failed(Forge::Github).contains("GitHub"));
        let gitlab = failed(Forge::Gitlab);
        assert!(gitlab.contains("GitLab") && !gitlab.contains("GitHub"));
    }
}
