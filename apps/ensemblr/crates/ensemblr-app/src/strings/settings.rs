//! Phase 15's command labels, pane names, and what its failure and notice
//! codes say (ADR 0115): one arm per code. Step 0 wrote them; each Builder
//! may reword the arms of its own codes.

use std::path::Path;

use ensemblr_client::settings::{IoKind, PublishProblem, SettingsFailure, SettingsNotice};
use ensemblr_core::product::Product;
use ensemblr_core::root::RootProblem;
use ensemblr_core::setup::SettingsPane;

use crate::command::settings::{SettingsCommand, ThemeChoice};

/// What each phase 15 command is called in the menus and the palette.
pub(crate) const fn label(command: SettingsCommand) -> &'static str {
    match command {
        SettingsCommand::OpenSettings => "Settings…",
        SettingsCommand::CloseSettings => "Close Settings",
        SettingsCommand::OpenSettingsPane(pane) => pane_name(pane),
        SettingsCommand::OpenRepoSettings => "Repository Settings…",
        SettingsCommand::ShowPalette => "Command Palette…",
        SettingsCommand::RunSetupWizard => "Setup Wizard…",
        SettingsCommand::RecheckSetup => "Check Setup Again",
        SettingsCommand::CopyDiagnosticsBundle => "Copy Diagnostics Bundle",
        SettingsCommand::OpenConfigFile => "Open config.json",
        SettingsCommand::SetTheme(theme) => theme_name(theme),
        SettingsCommand::OpenInPrimary => "Open in Editor",
        SettingsCommand::OpenInMenu => "Open in…",
        SettingsCommand::OpenInTarget(_) => "Open In",
        SettingsCommand::CopyWorkspacePath => "Copy Path",
        SettingsCommand::OpenGithubProject => "Open GitHub Project…",
        SettingsCommand::QuickStartProject => "Quick Start…",
    }
}

/// View's submenu of Settings panes (phase 15, Builder B).
pub(crate) const SETTINGS_SUBMENU: &str = "Settings";

/// View's submenu of themes (phase 15, Builder B).
pub(crate) const APPEARANCE_SUBMENU: &str = "Appearance";

/// A Settings pane's name, in the nav and after "Settings:" in the
/// palette.
pub(crate) const fn pane_name(pane: SettingsPane) -> &'static str {
    match pane {
        SettingsPane::About => "About",
        SettingsPane::General => "General",
        SettingsPane::Models => "Models",
        SettingsPane::Harnesses => "Harnesses",
        // "Variables", so the panes of environment variables don't read as
        // the Environments pane of Machines (phase 19).
        SettingsPane::Environment | SettingsPane::RepoEnvironment => "Variables",
        SettingsPane::Git | SettingsPane::RepoGit => "Git",
        SettingsPane::Appearance => "Appearance",
        SettingsPane::Integrations => "Integrations",
        SettingsPane::Environments => crate::strings::environments::PANE,
        SettingsPane::Diagnostics => "Diagnostics",
        SettingsPane::Shortcuts => "Shortcuts",
        SettingsPane::Experimental => "Experimental",
        SettingsPane::RepoSecrets => "Secrets",
        SettingsPane::RepoScripts => "Scripts",
        SettingsPane::RepoSettingsFile => "Settings file",
        SettingsPane::RepoActions => "Actions",
        SettingsPane::RepoSecurity => "Security",
    }
}

/// A theme's name.
pub(crate) const fn theme_name(theme: ThemeChoice) -> &'static str {
    match theme {
        ThemeChoice::System => "Match System",
        ThemeChoice::Light => "Light",
        ThemeChoice::Dark => "Dark",
    }
}

/// What a phase 15 refusal says, in a toast or under the row it is about.
pub(crate) fn failure(failure: &SettingsFailure) -> String {
    match failure {
        SettingsFailure::SettingLocked { .. } => {
            "This setting is managed for you, so it can't be changed here.".to_owned()
        }
        SettingsFailure::InvalidSetting { .. } => {
            "That value doesn't work for this setting, so it kept its old one.".to_owned()
        }
        SettingsFailure::SettingNotWritable { .. } => {
            "Agents can't change this setting. You can, in Settings.".to_owned()
        }
        SettingsFailure::ConfigChangedOnDisk => {
            "config.json kept changing while Ensemblr saved it, so nothing was saved. Try again."
                .to_owned()
        }
        SettingsFailure::WriteFailed { path, kind } => write_failed(path, *kind),
        SettingsFailure::RootRefused { problem } => root_problem(*problem),
        SettingsFailure::RootFromEnvironment => {
            let variable = Product::built().channel.spec().environment.root;
            format!("{variable} sets the root folder, so it can't be changed here.")
        }
        SettingsFailure::UnknownOpenTarget { .. } => {
            "That app isn't there anymore. Refresh the list and pick another.".to_owned()
        }
        SettingsFailure::LaunchFailed { status } => status.map_or_else(
            || "The app didn't start.".to_owned(),
            |status| format!("The app didn't start: it exited with status {status}."),
        ),
        SettingsFailure::PreviewStale => {
            "The settings changed after the preview. Preview the merge again.".to_owned()
        }
        SettingsFailure::MergeConflicted { count } => format!(
            "The merge has {count} {}, so neither file changed. Resolve {} by hand.",
            if *count == 1 { "conflict" } else { "conflicts" },
            if *count == 1 { "it" } else { "them" },
        ),
        SettingsFailure::RootSettingsStagedOrConflicted => {
            "The Project's settings.toml has staged or conflicted changes, so it wasn't restored."
                .to_owned()
        }
        SettingsFailure::PublishFailed { .. } => {
            "GitHub didn't create the repository, so nothing was created.".to_owned()
        }
    }
}

/// Why a file wasn't written.
fn write_failed(path: &Path, kind: IoKind) -> String {
    let path = path.display();
    match kind {
        IoKind::PermissionDenied => format!("Ensemblr isn't allowed to write {path}."),
        IoKind::NoSpace => format!("The disk is full, so {path} wasn't written."),
        IoKind::ReadOnly => format!("{path} is on a read-only disk."),
        IoKind::Other => format!("Ensemblr couldn't write {path}. Its log says why."),
    }
}

/// Why a folder can't be the root.
pub(crate) fn root_problem(problem: RootProblem) -> String {
    match problem {
        RootProblem::Relative => "Choose the folder by its full path.".to_owned(),
        RootProblem::NotADirectory => "That's a file, not a folder.".to_owned(),
        RootProblem::NotWritable => "Ensemblr can't write to that folder.".to_owned(),
        RootProblem::UnmanagedContent { entries } => format!(
            "That folder already holds {entries} other {}. Choose an empty folder, or one \
             Ensemblr used before.",
            if entries == 1 { "item" } else { "items" }
        ),
        RootProblem::Forbidden => {
            "That folder belongs to Ensemblr 0.2 or Concierge. Choose another one.".to_owned()
        }
    }
}

/// What a phase 15 notice says.
pub(crate) fn notice(notice: &SettingsNotice) -> String {
    match notice {
        SettingsNotice::PublishSkipped { reason } => {
            let why = match reason {
                PublishProblem::GhMissing => "gh isn't installed",
                PublishProblem::GhSignedOut => "gh isn't signed in",
                PublishProblem::OwnerRefused => "that owner doesn't take new repositories",
                PublishProblem::Failed => "GitHub refused to create it",
            };
            format!("The Project stays on this computer for now: {why}.")
        }
        SettingsNotice::UnregisteredClonesFound { count: 1 } => {
            "One repository in the new root's repos folder isn't a Project yet. Use Open \
             Project… to add it."
                .to_owned()
        }
        SettingsNotice::UnregisteredClonesFound { count } => format!(
            "{count} repositories in the new root's repos folder aren't Projects yet. Use Open \
             Project… to add them."
        ),
    }
}
