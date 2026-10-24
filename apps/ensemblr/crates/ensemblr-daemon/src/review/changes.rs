//! Builder A: change lists for the three sources and the six statuses, one
//! cached diff per blob pair extending phase 4's change stats, texts by
//! content, word diffs near the viewport, the file tree, Viewed marks,
//! discard with its token, conflicts, and the change list and patch text
//! phase 12's `ensemblr_get_workspace_diff` reads. Plan §2.2, §2.3 (but the
//! index and ⌘P search, which phase 8 builds), §2.9.
//!
//! A declares its own submodules here (`changes/*.rs`); `crate::stats` is
//! A's too.
#![expect(
    clippy::unused_async,
    reason = "step 0: Builder A writes these; delete this with the last stub"
)]
#![expect(
    dead_code,
    reason = "step 0: Builder B and phase 12 call these; the last to merge deletes this"
)]

use std::sync::Arc;

use ensemblr_core::review::hunks::LineMap;
use ensemblr_core::review::patch::FilePatch;
use ensemblr_core::review::{ContentHash, DiffSource};
use ensemblr_core::{RepoPath, WorkspaceId};
use ensemblr_protocol::{
    ChangeList, ConflictList, Failure, Response, ReviewRequest, ReviewResponse,
};

use crate::config::Config;
use crate::outbox::Subscriber;
use crate::shared::Shared;
use crate::stats::Stats;
use crate::watch::Batch;

/// A text the daemon holds, by its content.
#[derive(Debug, Clone)]
pub(crate) struct Text {
    /// Its content.
    pub(crate) hash: ContentHash,
    /// The text, cut at the display limit.
    pub(crate) text: Arc<str>,
}

/// A whole Workspace's patch, cut on whole files to fit its budget.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PatchText {
    /// The patch.
    pub(crate) text: String,
    /// The files left out, each readable alone with [`file_patch`].
    pub(crate) omitted: Vec<RepoPath>,
}

/// Builder A's state: the diff, text and word caches (byte-bounded LRUs),
/// and what each open Workspace's sources hold.
#[derive(Debug, Default)]
pub(crate) struct Changes {}

impl Changes {
    /// Empty caches.
    pub(crate) fn new(_config: &Config) -> Self {
        Self::default()
    }
}

/// Answers `ListCommits`, `ReadFileDiff`, `ReadWords`, `ReadText`,
/// `SetViewed`, `PreviewDiscard`, `Discard`, `ListDirectory`,
/// `ListConflicts` and `ReadConflict`; anything else is `Unsupported`.
pub(crate) async fn handle(
    _shared: &Arc<Shared>,
    request: ReviewRequest,
) -> Result<Response, Failure> {
    drop(request);
    Err(Failure::Unsupported)
}

/// Opens a change list subscription: follows
/// `Topic::Changes(workspace, source)` and answers `ChangesSubscribed`.
pub(crate) async fn subscribe(
    _shared: &Arc<Shared>,
    _workspace: WorkspaceId,
    _source: DiffSource,
    subscriber: Subscriber,
) -> Result<ReviewResponse, Failure> {
    drop(subscriber);
    Err(Failure::Unsupported)
}

/// `workspace`'s worker saw `batch` and worked out `stats`: puts the change
/// lists its followed sources have now, keeps the caches warm for what is
/// open.
pub(crate) fn observe(
    _shared: &Arc<Shared>,
    _workspace: WorkspaceId,
    _stats: Option<&Stats>,
    _batch: &Batch,
) {
}

/// `path` in the worktree as it is now, converted as git would; `None`
/// when it isn't there or isn't text. Kept in the text cache.
pub(crate) async fn worktree_text(
    _shared: &Arc<Shared>,
    _workspace: WorkspaceId,
    _path: &RepoPath,
) -> Result<Option<Text>, Failure> {
    Err(Failure::Unsupported)
}

/// `path` in the All changes source's base (the old side a comment on a
/// removed line anchors to); `None` when the base hasn't it.
pub(crate) async fn base_text(
    _shared: &Arc<Shared>,
    _workspace: WorkspaceId,
    _path: &RepoPath,
) -> Result<Option<Text>, Failure> {
    Err(Failure::Unsupported)
}

/// The text with content `hash`, if the cache still holds it.
pub(crate) fn cached_text(_shared: &Shared, _hash: ContentHash) -> Option<Arc<str>> {
    None
}

/// The map from the text `old` to the text `new`, if both are known: what
/// relocates a comment across an edit.
pub(crate) async fn line_map(
    _shared: &Arc<Shared>,
    _old: ContentHash,
    _new: ContentHash,
) -> Option<LineMap> {
    None
}

/// `source`'s change list as it is now: phase 12's `stat: true` read.
pub(crate) async fn change_list(
    _shared: &Arc<Shared>,
    _workspace: WorkspaceId,
    _source: DiffSource,
) -> Result<ChangeList, Failure> {
    Err(Failure::Unsupported)
}

/// One file's patch text, cut at a hunk boundary to fit `budget`
/// characters: phase 12's `filePath` read, and "Attach diff to chat".
pub(crate) async fn file_patch(
    _shared: &Arc<Shared>,
    _workspace: WorkspaceId,
    _source: DiffSource,
    _path: &RepoPath,
    _budget: usize,
) -> Result<FilePatch, Failure> {
    Err(Failure::Unsupported)
}

/// Every changed file's patch text, cut on whole files to fit `budget`
/// characters: phase 12's full read.
pub(crate) async fn patch(
    _shared: &Arc<Shared>,
    _workspace: WorkspaceId,
    _source: DiffSource,
    _budget: usize,
) -> Result<PatchText, Failure> {
    Err(Failure::Unsupported)
}

/// The Workspace's conflicts, in progress and against the base.
pub(crate) async fn conflicts(
    _shared: &Arc<Shared>,
    _workspace: WorkspaceId,
) -> Result<ConflictList, Failure> {
    Err(Failure::Unsupported)
}

/// How many files have uncommitted changes: the Checks tab's git status.
pub(crate) async fn uncommitted(
    _shared: &Arc<Shared>,
    _workspace: WorkspaceId,
) -> Result<u32, Failure> {
    Err(Failure::Unsupported)
}
