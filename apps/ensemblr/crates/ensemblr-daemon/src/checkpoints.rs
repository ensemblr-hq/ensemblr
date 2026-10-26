//! Checkpoints (phase 11, Builder C; GLOSSARY; Ensemblr 0.2 ADR 0012): one
//! private ref per turn, `refs/ensemblr/checkpoints/<workspace>/<turn>`
//! (`ensemblr_core::checkpoint`), taken as each turn starts through a
//! temporary index copied from the user's (which is never written), with
//! untracked files and without ignored ones or `.context/`, committed
//! with `--no-gpg-sign` and Ensemblr's own identity, the ref created with
//! `core.hooksPath=/dev/null`. Builder C's plumbing lives under this
//! module; it adds nothing to `git::cli`, whose `git`, `snapshot`,
//! `update_ref` and `delete_ref` it may call.
//!
//! A restore is refused while any of the Workspace's turns runs; it takes a
//! backup checkpoint first, then writes the checkpoint's files back as
//! unstaged changes, untracked ones included, leaving the index and HEAD
//! alone and every Harness's own files untouched. Pruning keeps the
//! newest 200 per Workspace once it passes 220, and never touches a
//! Workspace id the daemon doesn't know (Ensemblr 0.2's refs share the
//! clone, ADR 0106, 0107).

use std::path::Path;
use std::sync::Arc;

use ensemblr_core::checkpoint::{CheckpointProblem, TurnId};
use ensemblr_core::{SessionId, WorkspaceId};
use ensemblr_protocol::{Failure, Response};

use crate::shared::Shared;

/// What restores left for the Sessions' next turns to say.
#[derive(Debug, Default)]
pub(crate) struct Checkpoints {}

/// Records `workspace`'s files as `session`'s turn `turn` starts, within
/// `ensemblr_core::checkpoint::CAPTURE_LIMIT_MS`; prunes after, off the
/// turn's path. The checkpoint taken, `turn`, or `None` when none was.
///
/// # Errors
///
/// The [`CheckpointProblem`]: the turn goes ahead with a
/// `checkpoint_failed` notice.
#[expect(clippy::unused_async, reason = "phase 11 step 0: Builder C implements")]
pub(crate) async fn capture(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    session: SessionId,
    turn: TurnId,
) -> Result<Option<TurnId>, CheckpointProblem> {
    let _ = (shared, workspace, session, turn);
    // shortcut: step 0 takes none, so no turn waits and no notice shows.
    Ok(None)
}

/// `ListCheckpoints` → `Agent(Checkpoints)`.
#[expect(clippy::unused_async, reason = "phase 11 step 0: Builder C implements")]
pub(crate) async fn list(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    session: Option<SessionId>,
) -> Result<Response, Failure> {
    let _ = (shared, workspace, session);
    Err(Failure::Unsupported)
}

/// `PreviewCheckpoint` → `Agent(Preview)`.
#[expect(clippy::unused_async, reason = "phase 11 step 0: Builder C implements")]
pub(crate) async fn preview(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    turn: TurnId,
) -> Result<Response, Failure> {
    let _ = (shared, workspace, turn);
    Err(Failure::Unsupported)
}

/// `RestoreCheckpoint` → `Agent(Restored)`: the backup first, then the
/// files, a `checkpoint_restored` notice in each Session of the Workspace,
/// and a note for each one's next turn; with `branch`, a Session branch at
/// the prompt through `BranchSession`'s path.
#[expect(clippy::unused_async, reason = "phase 11 step 0: Builder C implements")]
pub(crate) async fn restore(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    turn: TurnId,
    branch: bool,
) -> Result<Response, Failure> {
    let _ = (shared, workspace, turn, branch);
    Err(Failure::Unsupported)
}

/// `workspace` is deleted for good: its checkpoint refs in the checkout at
/// `repo` go (archiving keeps them).
#[expect(clippy::unused_async, reason = "phase 11 step 0: Builder C implements")]
pub(crate) async fn forget(shared: &Arc<Shared>, repo: &Path, workspace: WorkspaceId) {
    let _ = (shared, repo, workspace);
}

/// The turn number `session`'s files were last restored to before, once:
/// its next turn's preamble says so.
#[expect(dead_code, reason = "phase 11 step 0: Builder B's preamble reads it")]
pub(crate) fn take_restored(shared: &Shared, session: SessionId) -> Option<u32> {
    let _ = (shared, session);
    None
}
