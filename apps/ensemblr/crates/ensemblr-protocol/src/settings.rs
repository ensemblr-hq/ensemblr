//! Phase 15's wire (TSC-327): `config.json` and its one writer, the root
//! directory, the setup checks and the first-run wizard, the diagnostics
//! bundle, the command palette's matches, Open in, new Projects, and a
//! Project's settings across its layers with the three-way merge.
//!
//! Each enum here sits behind one variant of the shared one
//! (`Request::Settings` and so on), marked `#[serde(untagged)]`, so the
//! JSON is as flat as if its variants were the shared enum's own: a
//! `patch_config` request is `{"type":"patch_config",…}`. Their tags are
//! distinct from every other variant's, which the round-trip tests hold.

mod config;
mod open_in;
mod palette;
mod projects;
mod repo;

use std::path::PathBuf;

use ensemblr_core::config::patch::ConfigChange;
use ensemblr_core::config::spec::SettingId;
use ensemblr_core::forge::Forge;
use ensemblr_core::paths::Places;
use ensemblr_core::root::{RootInfo, RootProblem, RootVerdict};
use ensemblr_core::setup::{CheckId, FixKind, Program, SetupReport, Way};
use ensemblr_core::{DiagnosticCode, ProjectId, RepoPath, WorkspaceId};
use serde::{Deserialize, Serialize};

pub use config::{AppFacts, ConfigDiagnostic, ConfigSnapshot, FileState};
pub use open_in::{LaunchEnv, OpenTarget, RemoteFolder};
pub use palette::{FilesIndex, Hit, MatchedOn, PaletteResults};
pub use projects::{
    CloneLine, ForgeOwner, ForgeOwnerKind, ForgeRepoInfo, ForgeTarget, ForgeVisibility, GhOwner,
    GhRepo, OwnerBlock, OwnerKind,
};
pub use repo::{
    DiffLine, DiffLineKind, LayerValue, MergePreview, MergeToken, RepoFile, RepoKey, RepoKeyView,
    RepoSettingsView,
};

use crate::info::ProjectInfo;
use crate::notice::Notice;

/// Phase 15's requests. The comment on each names its
/// [`SettingsResponse`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SettingsRequest {
    /// Follow `config.json`: every setting's value and source, its
    /// diagnostics and the root → `ConfigSubscribed`, then
    /// `config_changed` updates.
    SubscribeConfig,
    /// Change settings, all or none, through the daemon's one writer →
    /// `ConfigPatched`.
    PatchConfig {
        /// The changes.
        changes: Vec<ConfigChange>,
    },
    /// The first-run wizard is done: `app.onboarding.completedAt` becomes
    /// now, by the daemon's clock → `Done`.
    FinishOnboarding,
    /// Whether a folder can be the root → `RootVerdict`.
    CheckRoot {
        /// The folder.
        path: PathBuf,
    },
    /// Make a folder the root: new clones and Workspaces go there; nothing
    /// moves and nothing is deleted → `RootChanged`.
    SetRoot {
        /// The folder.
        path: PathBuf,
    },
    /// Follow the setup checks → `SetupSubscribed`, then `setup_changed`
    /// updates as each one moves.
    SubscribeSetup,
    /// Run checks again, all of them or `only` these → `Done`; the results
    /// come on the subscription.
    RecheckSetup {
        /// The checks; `None` for all.
        only: Option<Vec<CheckId>>,
    },
    /// Start an Install or a Sign-in of `program` on this Machine, the way
    /// the user picked → `Done`; how it goes comes on the setup
    /// subscription as a run in the report (ADR 0199). One runs at a time
    /// for a program: a second is refused as `invalid_request`.
    StartFix {
        /// What it is for.
        program: Program,
        /// Install or Sign-in.
        kind: FixKind,
        /// Which way.
        way: Way,
    },
    /// Stop `program`'s run, or clear the failure one left → `Done`.
    StopFix {
        /// Whose run.
        program: Program,
    },
    /// Build the diagnostics bundle, redacted, and save it → `Bundle`.
    DiagnosticsBundle {
        /// What the app knows of itself.
        app: AppFacts,
    },
    /// Reclaim the store's free pages → `Compacted`.
    CompactStore,
    /// Match the palette's query over Workspaces, Projects, Sessions and
    /// one Workspace's files → `PaletteResults`.
    PaletteSearch {
        /// The query's number; the app drops an answer to an older one.
        seq: u32,
        /// What the user typed.
        query: String,
        /// The Workspace whose files to match, if any.
        workspace: Option<WorkspaceId>,
        /// The most hits per group.
        limit: u16,
    },
    /// The editors, terminals and file managers Open in offers →
    /// `OpenTargets`.
    ListOpenTargets {
        /// Look for them again rather than answer from the cache.
        rescan: bool,
    },
    /// Open a Workspace's folder, or a file or folder inside it, in a
    /// target, which becomes the primary → `Done`.
    OpenIn {
        /// The Workspace.
        workspace: WorkspaceId,
        /// What inside it to open; `None` for its folder.
        path: Option<RepoPath>,
        /// The target's id.
        target: String,
        /// The app's display, for the launched program.
        launch: LaunchEnv,
    },
    /// Start `target` on this Machine with `remote`, a folder on another
    /// Machine, through the editor's own SSH mode → `Done` (ADR 0193). The
    /// app sends it to its own Environment, which finds and launches
    /// editors.
    OpenRemote {
        /// The target's id.
        target: String,
        /// The folder.
        remote: RemoteFolder,
        /// The app's display, for the launched program.
        launch: LaunchEnv,
    },
    /// The user and the organizations `gh` can create a repository under →
    /// `GhOwners`.
    ListGhOwners,
    /// Repositories to open, the user's or one owner's → `GhRepositories`.
    ListGhRepositories {
        /// The owner; `None` for the signed-in user.
        owner: Option<String>,
    },
    /// The user and the groups `glab` can create a project under on `host`
    /// → `ForgeOwners`.
    ListForgeOwners {
        /// Which forge.
        forge: Forge,
        /// Its host.
        host: String,
    },
    /// Projects to open on `host`, the user's or one owner's →
    /// `ForgeRepositories`.
    ListForgeRepositories {
        /// Which forge.
        forge: Forge,
        /// Its host.
        host: String,
        /// The owner's path; `None` for the signed-in user.
        owner: Option<String>,
    },
    /// Quick start: a new local repository with one empty commit, published
    /// privately to a forge where its CLI can → `ProjectCreated`.
    CreateProject {
        /// Its name.
        name: String,
        /// The folder it goes in; `None` for `<root>/repos/`.
        parent: Option<PathBuf>,
        /// The owner's path on the forge; `None` publishes nowhere.
        owner: Option<String>,
        /// Which forge and host `owner` is on; GitHub when `None`, as before
        /// phase 27.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        forge: Option<ForgeTarget>,
    },
    /// An owner's avatar on a forge, fetched once and kept in the daemon's
    /// cache → `GhAvatar` (the answer is the same for both forges). GitLab's
    /// group avatars come through `glab`; a user's, without credentials.
    ForgeAvatar {
        /// Which forge.
        forge: Forge,
        /// Its host.
        host: String,
        /// The owner's path.
        owner: String,
    },
    /// A Project's avatar on a forge: its own picture, else its namespace's
    /// (a group's or a user's). GitLab's come through the signed-in `glab`,
    /// so a private Project's shows too; on GitHub it is the owner's, the
    /// path's first segment → `GhAvatar`.
    ForgeProjectAvatar {
        /// Which forge.
        forge: Forge,
        /// Its host.
        host: String,
        /// The Project's path, every namespace segment included.
        path: String,
    },
    /// A GitHub user's or organization's avatar, fetched once and kept in
    /// the daemon's cache → `GhAvatar`.
    GhAvatar {
        /// The login.
        owner: String,
    },
    /// A Project's settings, each key's value in every layer →
    /// `RepoSettings`.
    ReadRepoSettings {
        /// The Project.
        project: ProjectId,
        /// The live Workspace whose `.ensemblr/settings.toml` to read; `None`
        /// for the Project's checkout's.
        workspace: Option<WorkspaceId>,
    },
    /// What publishing the root checkout's stranded settings edits onto a
    /// Workspace would change → `SettingsMergePreview`.
    PreviewSettingsMerge {
        /// The Project.
        project: ProjectId,
        /// The live Workspace that would take them.
        workspace: WorkspaceId,
    },
    /// Publish a previewed merge onto its Workspace → `SettingsPublished`.
    PublishSettingsMerge {
        /// The preview's token.
        token: MergeToken,
    },
    /// Put the root checkout's `settings.toml` back to its committed text,
    /// confirmed on its own → `SettingsRestored`.
    RestoreRootSettings {
        /// The Project.
        project: ProjectId,
    },
}

/// Phase 15's answers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SettingsResponse {
    /// A config subscription opened, with everything as it is now.
    ConfigSubscribed {
        /// The config.
        snapshot: Box<ConfigSnapshot>,
    },
    /// A patch was written.
    ConfigPatched {
        /// The config's revision with it.
        revision: u64,
    },
    /// Whether a folder can be the root.
    RootVerdict {
        /// The verdict.
        verdict: RootVerdict,
    },
    /// The root changed.
    RootChanged {
        /// The root now.
        root: RootInfo,
        /// Every place, with it.
        places: Places,
        /// What went differently.
        notices: Vec<Notice>,
    },
    /// A setup subscription opened, with every check as it is now.
    SetupSubscribed {
        /// The checks.
        report: SetupReport,
    },
    /// The diagnostics bundle.
    Bundle {
        /// Its text, redacted.
        text: String,
        /// Where it was saved.
        saved: PathBuf,
    },
    /// The store was compacted.
    Compacted {
        /// Its size before, in bytes.
        before: u64,
        /// And after.
        after: u64,
    },
    /// The palette's matches.
    PaletteResults {
        /// The matches.
        results: PaletteResults,
    },
    /// The Open in targets.
    OpenTargets {
        /// The targets, editors first.
        targets: Vec<OpenTarget>,
        /// The primary's id: the last one used.
        primary: Option<String>,
    },
    /// The owners a repository can be created under.
    GhOwners {
        /// The user, then their organizations.
        owners: Vec<GhOwner>,
        /// The owner used last.
        last: Option<String>,
    },
    /// The namespaces a project can be created under on a forge.
    ForgeOwners {
        /// The user, then their groups.
        owners: Vec<ForgeOwner>,
        /// The owner used last.
        #[serde(default)]
        last: Option<String>,
    },
    /// Projects to open on a forge.
    ForgeRepositories {
        /// The projects, most recently updated first.
        repositories: Vec<ForgeRepoInfo>,
    },
    /// Repositories to open.
    GhRepositories {
        /// The repositories, most recently updated first.
        repositories: Vec<GhRepo>,
    },
    /// An owner's avatar.
    GhAvatar {
        /// The image on this computer; `None` when it couldn't be had.
        path: Option<PathBuf>,
    },
    /// A Project was created.
    ProjectCreated {
        /// The Project.
        project: ProjectInfo,
        /// What went differently: publishing skipped, say.
        notices: Vec<Notice>,
    },
    /// A Project's settings.
    RepoSettings {
        /// The settings.
        view: Box<RepoSettingsView>,
    },
    /// A settings merge's preview.
    SettingsMergePreview {
        /// The preview.
        preview: MergePreview,
    },
    /// A merge was published onto its Workspace.
    SettingsPublished {
        /// The copy of the Workspace's file from before.
        snapshot: PathBuf,
    },
    /// The root checkout's file was restored.
    SettingsRestored {
        /// The copy of its file from before.
        snapshot: PathBuf,
    },
}

/// Phase 15's subscription updates.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SettingsUpdate {
    /// `config.json` or the root changed. Config subscriptions get it.
    ConfigChanged {
        /// The config as it is now.
        snapshot: Box<ConfigSnapshot>,
    },
    /// A setup check moved. Setup subscriptions get it, coalesced.
    SetupChanged {
        /// Every check as it is now.
        report: SetupReport,
    },
    /// A line of a running `CloneProject`'s log, under that request's own
    /// id, before its answer.
    CloneProgress {
        /// The line.
        line: CloneLine,
    },
}

/// The kind of I/O error a write met, as a code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IoKind {
    /// Permission denied.
    PermissionDenied,
    /// The disk is full.
    NoSpace,
    /// The file system is read-only.
    ReadOnly,
    /// Something else; the daemon's log says what.
    Other,
}

/// Why a phase 15 request failed: a code (ADR 0115). `Display` is the
/// English fallback for logs and the CLI.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(tag = "code", rename_all = "snake_case")]
pub enum SettingsFailure {
    /// `managed.locked` locks the setting.
    #[error("{} is locked by a managed setting", id.key())]
    SettingLocked {
        /// The setting.
        id: SettingId,
    },
    /// The value isn't one the setting takes.
    #[error("{}: {problem}", id.key())]
    InvalidSetting {
        /// The setting.
        id: SettingId,
        /// What is wrong; boxed, as it may hold any JSON value and every
        /// `Outcome` would pay for it.
        problem: Box<DiagnosticCode>,
    },
    /// Who asked may not change the setting (phase 12's agents).
    #[error("{} can't be changed by an agent", id.key())]
    SettingNotWritable {
        /// The setting.
        id: SettingId,
    },
    /// `config.json` changed on disk twice while the patch was written; it
    /// wasn't.
    #[error("config.json kept changing; nothing was written")]
    ConfigChangedOnDisk,
    /// A file couldn't be written.
    #[error("couldn't write {} ({kind:?})", path.display())]
    WriteFailed {
        /// The file.
        path: PathBuf,
        /// Why.
        kind: IoKind,
    },
    /// The folder can't be the root.
    #[error("that folder can't be the root ({problem:?})")]
    RootRefused {
        /// Why.
        problem: RootProblem,
    },
    /// `ENSEMBLR_ROOT` or `ENSEMBLR_DIRS` sets the root.
    #[error("the environment sets the root")]
    RootFromEnvironment,
    /// No Open in target has this id.
    #[error("no Open in target {id}")]
    UnknownOpenTarget {
        /// The id.
        id: String,
    },
    /// The target didn't start.
    #[error("the program didn't start (status {status:?})")]
    LaunchFailed {
        /// Its exit status, if it exited.
        status: Option<i32>,
    },
    /// Something the preview was made from changed since.
    #[error("the settings changed since the preview; preview again")]
    PreviewStale,
    /// The merge has conflicts; both files are as they were.
    #[error("the merge has {count} conflicts; both files are unchanged")]
    MergeConflicted {
        /// How many.
        count: u32,
    },
    /// The root checkout's `settings.toml` is staged or conflicted, so it
    /// wasn't restored.
    #[error("the root checkout's settings.toml is staged or conflicted")]
    RootSettingsStagedOrConflicted,
    /// Creating the repository on the owner's forge failed; nothing was created.
    #[error("creating the repository on {forge:?} failed (status {status:?})")]
    PublishFailed {
        /// The CLI's exit status, if it exited.
        status: Option<i32>,
        /// The forge of the owner it was created under.
        forge: Forge,
    },
}

/// Why a new Project wasn't published to GitHub. The local repository is
/// there either way.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PublishProblem {
    /// `gh` isn't installed.
    GhMissing,
    /// `gh` isn't signed in.
    GhSignedOut,
    /// `glab` isn't installed.
    GlabMissing,
    /// `glab` isn't signed in to the host.
    GlabSignedOut,
    /// The owner can't take a new repository.
    OwnerRefused,
    /// `gh repo create` failed otherwise.
    Failed,
    /// `glab` couldn't create the project or push to it.
    GlabFailed,
}

/// What went differently in a phase 15 request, without failing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(tag = "code", rename_all = "snake_case")]
pub enum SettingsNotice {
    /// The new Project stayed local.
    #[error("the project wasn't published to GitHub ({reason:?})")]
    PublishSkipped {
        /// Why.
        reason: PublishProblem,
    },
    /// The new root's `repos/` holds clones no Project names; they are
    /// listed, never adopted.
    #[error("{count} clones under the new root aren't Projects yet")]
    UnregisteredClonesFound {
        /// How many.
        count: u32,
    },
}
