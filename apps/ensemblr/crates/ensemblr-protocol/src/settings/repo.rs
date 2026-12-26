//! A Project's settings across their layers, for the Repo panes (phase 15
//! §1.10), and the three-way merge that publishes the root checkout's
//! stranded edits onto a Workspace (§2.6; Ensemblr 0.2 ADR 0070).
//!
//! Only Builder A both sends and reads these, so A may add fields here
//! (with `#[serde(default)]`); renaming or removing one needs the lead.

use std::path::PathBuf;

use ensemblr_core::integrations::{IssueLink, LinkTracker};
use ensemblr_core::layers::Provenance;
use ensemblr_core::layers::prompts::PromptKey;
use ensemblr_core::settings::{Infisical, Scripts};
use ensemblr_core::{Diagnostic, ProjectId, WorkspaceId};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// A key the Repo panes show.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(tag = "key", content = "prompt", rename_all = "snake_case")]
pub enum RepoKey {
    /// `git.forge`, committed before personal, with Auto as the default.
    Forge,
    /// `branch_from`.
    BranchFrom,
    /// `branch_prefix`.
    BranchPrefix,
    /// `remote_origin`.
    RemoteOrigin,
    /// `delete_local_branch_on_archive`.
    DeleteLocalBranchOnArchive,
    /// `archive_after_merge`.
    ArchiveAfterMerge,
    /// `update_base_after_merge`.
    UpdateBaseAfterMerge,
    /// `set_upstream_on_push`.
    SetUpstreamOnPush,
    /// `show_upstream_issues`.
    ShowUpstreamIssues,
    /// The files a new worktree copies.
    FilesToCopy,
    /// `[scripts] setup`.
    SetupScript,
    /// `[scripts] archive`.
    ArchiveScript,
    /// `[scripts] run_mode`.
    RunMode,
    /// `[scripts] auto_run_after_setup`.
    AutoRunAfterSetup,
    /// The Project's variables.
    EnvironmentVariables,
    /// The Project's Permission mode.
    PermissionMode,
    /// One of `[prompts]`.
    Prompt(PromptKey),
}

/// One layer's value of a key.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LayerValue {
    /// The layer.
    pub provenance: Provenance,
    /// Its value, as JSON.
    pub value: Value,
}

/// One key: the value in effect and every layer that sets it, highest
/// first. A Personal value under a committed one is stored but shadowed;
/// for a prompt, the Personal one wins.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RepoKeyView {
    /// Which.
    pub key: RepoKey,
    /// The value in effect; `None` for the built-in default.
    pub effective: Option<LayerValue>,
    /// Every layer that sets it, highest first.
    pub layers: Vec<LayerValue>,
}

/// Where a `.ensemblr/settings.toml` stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum RepoFile {
    /// There is none.
    Missing,
    /// It parsed.
    Parsed,
    /// It doesn't parse; nothing writes to it.
    Unparseable {
        /// The line, from 1.
        line: u32,
        /// The column, from 1.
        column: u32,
    },
}

/// One tracker's Issue links of a Project (ADR 0276).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrackerLinks {
    /// What the user picked; `None` with no pick, when `file` is in effect.
    /// An empty pick takes every issue.
    pub picked: Option<Vec<IssueLink>>,
    /// What the checkout's `settings.toml` names, by key or id and without
    /// names.
    pub file: Vec<IssueLink>,
    /// There is a pick, but the daemon can't read it, so `picked` is `None`,
    /// no list is in effect and none can be set over it.
    #[serde(default)]
    pub unreadable: bool,
}

/// The list a change of a Project's Issue links was made from, so that a
/// change made from an older one, or from another repository's, is refused.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeenLinks {
    /// [`IssueLinksView::origin`] as it was read.
    pub origin: Option<String>,
    /// The tracker's links as they were read.
    pub links: TrackerLinks,
}

/// A Project's Issue links, read from its checkout whichever file the rest
/// of the view came from.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct IssueLinksView {
    /// The checkout's normalised `origin`, which its picks are filed under and
    /// shared by; `None` for a repository with no usable one.
    pub origin: Option<String>,
    /// Linear's.
    pub linear: TrackerLinks,
    /// Kaneo's.
    pub kaneo: TrackerLinks,
}

impl IssueLinksView {
    /// The links for `tracker`.
    #[must_use]
    pub const fn of(&self, tracker: LinkTracker) -> &TrackerLinks {
        match tracker {
            LinkTracker::Linear => &self.linear,
            LinkTracker::Kaneo => &self.kaneo,
        }
    }

    /// What a change of the links for `tracker` made from this view names as
    /// the list it was made from.
    #[must_use]
    pub fn seen(&self, tracker: LinkTracker) -> SeenLinks {
        SeenLinks {
            origin: self.origin.clone(),
            links: self.of(tracker).clone(),
        }
    }
}

/// A Project's settings, read from one Workspace's file or its checkout's.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RepoSettingsView {
    /// The Project.
    pub project: ProjectId,
    /// The Workspace whose file was read; `None` for the checkout's.
    pub workspace: Option<WorkspaceId>,
    /// The file read.
    pub path: PathBuf,
    /// Where it stands.
    pub file: RepoFile,
    /// Every key the panes show.
    pub keys: Vec<RepoKeyView>,
    /// `[scripts]`, as committed there.
    pub scripts: Scripts,
    /// `[infisical]`, as committed there.
    pub infisical: Option<Infisical>,
    /// Which Linear and Kaneo issues belong to the Project.
    #[serde(default)]
    pub issue_links: IssueLinksView,
    /// The file's problems, one per key.
    pub diagnostics: Vec<Diagnostic>,
    /// The root checkout's file differs from its `HEAD`: edits stranded
    /// there, which the Settings file pane can publish.
    pub stranded: bool,
}

/// Names one preview; publishing refuses it once anything it was made from
/// changed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct MergeToken(pub String);

/// The kind of a line in a merge's diff.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiffLineKind {
    /// Unchanged.
    Context,
    /// Added.
    Added,
    /// Removed.
    Removed,
}

/// One line of a merge's diff against the Workspace's file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiffLine {
    /// Its kind.
    pub kind: DiffLineKind,
    /// Its text, without the newline.
    pub text: String,
}

/// What publishing would do.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum MergePreview {
    /// The root checkout has no stranded edits.
    NothingToMerge,
    /// It merges cleanly into this.
    Clean {
        /// What publishing takes.
        token: MergeToken,
        /// The Workspace's file, changed.
        diff: Vec<DiffLine>,
    },
    /// It conflicts; the user resolves it by hand.
    Conflicted {
        /// How many conflicts.
        count: u32,
    },
}
