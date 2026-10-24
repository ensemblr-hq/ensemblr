//! Builder B: merging in two steps and the close-out. The preview refreshes
//! and says what blocks the merge and what follows it; the merge recomputes
//! the blockers, runs `gh pr merge --match-head-commit`, and reads the pull
//! request again (a merge queue only enqueues). The close-out runs once
//! per Workspace and pull request however the merge happened: one shared
//! future per `(workspace, number)` here, and `ClosedOut` in the log across
//! restarts and Machines. Its steps: the card to Done, the linked issue
//! through a [`LinkedIssueCloser`], the local Base branch fast-forwarded
//! (`ensemblr_core::review::base_sync`), archive on merge (never for an
//! agent's merge). A step that fails is recorded and the rest go on. Plan
//! §1.9, §2.8.
//!
//! B declares its own submodules here (`merge/*.rs`).
#![expect(
    clippy::unused_async,
    reason = "step 0: Builder B writes these; delete this with the last stub"
)]
#![expect(dead_code, reason = "step 0: delete this when nothing is left unused")]

use std::fmt;
use std::future::{Future, ready};
use std::pin::Pin;
use std::sync::Arc;

use ensemblr_core::WorkspaceId;
use ensemblr_core::review::CommitId;
use ensemblr_core::review::events::CloseOut;
use ensemblr_core::review::merge::{
    IssueCloseOut, LinkedIssue, MergeMethod, MergeOrigin, MergeOutcome, MergePreview,
};
use ensemblr_protocol::Failure;

use crate::config::Config;
use crate::shared::Shared;

/// What completing an issue becomes.
pub(crate) type Closing<'a> = Pin<Box<dyn Future<Output = IssueCloseOut> + Send + 'a>>;

/// The port the close-out completes a linked issue through: GitHub's here,
/// Linear's from phase 14, a counting double in tests.
pub(crate) trait LinkedIssueCloser: Send + Sync + fmt::Debug {
    /// Completes `issue`: `Closed`, `AlreadyDone` for one done or canceled
    /// already (left alone), `Deferred`, or `Failed`.
    fn complete<'a>(&'a self, config: &'a Config, issue: &'a LinkedIssue) -> Closing<'a>;
}

/// `gh issue close <url> --reason completed`.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct GithubIssueCloser;

impl LinkedIssueCloser for GithubIssueCloser {
    fn complete<'a>(&'a self, _config: &'a Config, _issue: &'a LinkedIssue) -> Closing<'a> {
        Box::pin(ready(IssueCloseOut::Failed))
    }
}

/// Linear's, until phase 14 brings it: `Deferred`.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct DeferredLinear;

impl LinkedIssueCloser for DeferredLinear {
    fn complete<'a>(&'a self, _config: &'a Config, _issue: &'a LinkedIssue) -> Closing<'a> {
        Box::pin(ready(IssueCloseOut::Deferred))
    }
}

/// Merges and close-outs in flight, and the ports.
#[derive(Debug)]
pub(crate) struct Merges {
    /// Completes a GitHub issue.
    pub(crate) github: Arc<dyn LinkedIssueCloser>,
    /// Completes any other tracker's issue (Linear's, phase 14).
    pub(crate) linear: Arc<dyn LinkedIssueCloser>,
}

impl Merges {
    /// The production ports.
    pub(crate) fn new() -> Self {
        Self {
            github: Arc::new(GithubIssueCloser),
            linear: Arc::new(DeferredLinear),
        }
    }
}

/// The merge dialog's summary, from a fresh refresh.
pub(crate) async fn preview(
    _shared: &Arc<Shared>,
    _workspace: WorkspaceId,
) -> Result<MergePreview, Failure> {
    Err(Failure::Unsupported)
}

/// Merges `workspace`'s pull request, as `origin`, if its head is still
/// `expected_head`; checks that fail or run block it unless
/// `override_checks` (`--admin`). Merged: closed out, awaited.
pub(crate) async fn merge(
    _shared: &Arc<Shared>,
    _workspace: WorkspaceId,
    _method: MergeMethod,
    _override_checks: bool,
    _expected_head: CommitId,
    _origin: MergeOrigin,
) -> Result<MergeOutcome, Failure> {
    Err(Failure::Unsupported)
}

/// Closes out pull request `number` of `workspace`, merged by `origin`:
/// once, whoever asks; a second caller awaits the first's. What it did,
/// as recorded.
pub(crate) async fn close_out(
    _shared: &Arc<Shared>,
    _workspace: WorkspaceId,
    _number: u64,
    _origin: MergeOrigin,
) -> Option<CloseOut> {
    None
}
