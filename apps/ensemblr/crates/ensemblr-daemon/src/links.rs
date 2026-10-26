//! Linked directories (phase 11, Builder C; GLOSSARY; Ensemblr 0.2 ADR
//! 0047 §6): a per-chat read grant, kept in the local table
//! `session_links` (the store's `LOCAL_V8`; paths are per Machine, Q14),
//! at most `ensemblr_core::links::MAX_LINKS`, each checked by
//! `ensemblr_core::links::checked` and on disk (absolute, there, a
//! directory, not `/`, not in the worktree).
//!
//! Claude Code gets them as `--add-dir` (`SpawnSettings::
//! additional_directories`, through [`for_launch`]); Codex and Pi only by
//! the preamble's block. A change applies before the next send: a running
//! turn isn't interrupted (`pending`), and when the running Claude Code's
//! set differs, [`settle`] stops its actor so the send resumes the
//! conversation with the new set.

use std::path::PathBuf;
use std::sync::Arc;

use ensemblr_core::{SessionId, WorkspaceId};
use ensemblr_protocol::{Failure, Response};

use crate::shared::Shared;

/// The set each running Harness was started with, by Session.
#[derive(Debug, Default)]
pub(crate) struct Links {}

/// `SetLinkedDirectories` → `Agent(Linked)`.
#[expect(clippy::unused_async, reason = "phase 11 step 0: Builder C implements")]
pub(crate) async fn set(
    shared: &Arc<Shared>,
    session: SessionId,
    dirs: Vec<PathBuf>,
) -> Result<Response, Failure> {
    let _ = (shared, session, dirs);
    Err(Failure::Unsupported)
}

/// `ListLinkedRecents` → `Agent(Recents)`.
pub(crate) fn recents(shared: &Shared) -> Result<Response, Failure> {
    let _ = shared;
    Err(Failure::Unsupported)
}

/// A new Session of `workspace` opens with `dirs` (`NewSession.linked`),
/// checked and recorded before its Harness starts.
///
/// # Errors
///
/// `agent` `linked_directory_invalid` or `too_many_linked_directories`.
#[expect(
    clippy::unnecessary_wraps,
    reason = "phase 11 step 0: Builder C checks the directories"
)]
pub(crate) fn opened(
    shared: &Shared,
    session: SessionId,
    workspace: WorkspaceId,
    dirs: &[PathBuf],
) -> Result<(), Failure> {
    let _ = (shared, session, workspace, dirs);
    // shortcut: step 0 records none; Builder C checks and keeps them.
    Ok(())
}

/// `session`'s linked directories now, in order.
pub(crate) fn dirs(shared: &Shared, session: SessionId) -> Vec<PathBuf> {
    let _ = (shared, session);
    Vec::new()
}

/// What `session`'s Harness starts with, remembered as the set it runs
/// with.
pub(crate) fn for_launch(shared: &Shared, session: SessionId) -> Vec<PathBuf> {
    dirs(shared, session)
}

/// Before a message is delivered: when no turn runs and the running
/// Harness's set differs from `session`'s, stops its actor, so the send
/// starts it again, resumed, with the new set.
///
/// # Errors
///
/// What stopping the actor answered.
#[expect(clippy::unused_async, reason = "phase 11 step 0: Builder C implements")]
pub(crate) async fn settle(shared: &Arc<Shared>, session: SessionId) -> Result<(), Failure> {
    let _ = (shared, session);
    Ok(())
}
