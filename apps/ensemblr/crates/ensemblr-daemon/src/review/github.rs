//! Builder B: the pull request through `gh`. The monitor keeps each
//! Workspace's snapshot (view, checks, threads, deployment) on one
//! coalesced deadline queue for the whole daemon, refreshed at once by the
//! local signals (a push seen as the remote-tracking ref moving, a pull
//! request command in a tool call or a terminal line, the Checks tab
//! opening, the window regaining focus, our own actions) and otherwise only
//! while a tier says so (`ensemblr_core::review::pr::tier`). It links the
//! pull request and records its state changes, puts the pill on the hub
//! (`Hub::put_pr`) and the Checks tab on its feed, and starts the
//! close-out when it sees a merge. Push, the action prompts and the compare
//! link live here too; merging is `merge`'s. Plan §2.6, §2.7.
//!
//! B declares its own submodules here (`github/*.rs`).
#![expect(
    clippy::unused_async,
    reason = "step 0: Builder B writes these; delete this with the last stub"
)]
#![expect(dead_code, reason = "step 0: delete this when nothing is left unused")]

use std::sync::Arc;

use ensemblr_core::WorkspaceId;
use ensemblr_core::timeline::EntryKind;
use ensemblr_protocol::{Failure, Response, ReviewRequest, ReviewResponse};

use crate::config::Config;
use crate::outbox::Subscriber;
use crate::shared::Shared;
use crate::watch::Batch;

/// Builder B's PR monitor: the snapshots, the deadline queue and its one
/// timer, the backoff after failures.
#[derive(Debug, Default)]
pub(crate) struct Monitor {}

impl Monitor {
    /// Nothing scheduled.
    pub(crate) fn new(_config: &Config) -> Self {
        Self::default()
    }
}

/// Answers `RefreshPullRequest`, `AppFocused`, `Push`, `SendAction`,
/// `CompareUrl`, `MarkReady`, `PreviewMerge` and `MergePullRequest` (the
/// last two through `merge`); anything else is `Unsupported`.
pub(crate) async fn handle(
    _shared: &Arc<Shared>,
    request: ReviewRequest,
) -> Result<Response, Failure> {
    drop(request);
    Err(Failure::Unsupported)
}

/// Opens a checks subscription: follows `Topic::Checks(workspace)`,
/// refreshes a snapshot older than 15 s, and answers `ChecksSubscribed`.
pub(crate) async fn subscribe(
    _shared: &Arc<Shared>,
    _workspace: WorkspaceId,
    subscriber: Subscriber,
) -> Result<ReviewResponse, Failure> {
    drop(subscriber);
    Err(Failure::Unsupported)
}

/// The daemon started: read the stored snapshots, put each live
/// Workspace's pill on the hub, and schedule each by its tier.
pub(crate) fn started(_shared: &Arc<Shared>) {}

/// The daemon is stopping: the timer stops.
pub(crate) fn stopping(_shared: &Shared) {}

/// `workspace`'s worker saw `batch`: when its branch's remote-tracking ref
/// moved (a push from anywhere), refresh, and keep retrying at +10 s, +30 s
/// and +60 s while no pull request shows.
pub(crate) fn observe(_shared: &Arc<Shared>, _workspace: WorkspaceId, _batch: &Batch) {}

/// Refresh `workspace` now (deduplicated within 2 s).
pub(crate) fn poke(_shared: &Arc<Shared>, _workspace: WorkspaceId) {}

/// A Session of `workspace` made a tool call (`entry` is an
/// `EntryKind::ToolCall`): a shell command that runs
/// `gh pr create|merge|ready|edit|close` pokes it.
pub(crate) fn tool_call_seen(_shared: &Arc<Shared>, _workspace: WorkspaceId, _entry: &EntryKind) {}

/// A command line of `workspace`'s (a terminal's): one that runs
/// `gh pr create|merge|ready|edit|close` pokes it.
pub(crate) fn command_seen(_shared: &Arc<Shared>, _workspace: WorkspaceId, _line: &str) {}
