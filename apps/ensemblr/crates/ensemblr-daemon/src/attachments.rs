//! The attachment store (phase 8, Builder C; `apps/ensemblr/GLOSSARY.md`
//! Attachment): what the composer attaches, stored by content in the
//! Workspace's worktree the moment it is attached, or referenced where it
//! is.
//!
//! - A file or folder of the Workspace is referenced: its path, checked to
//!   stay inside the worktree once resolved (a symbolic link out of it is
//!   outside), relative to it.
//! - A file from outside is copied up to
//!   [`ensemblr_core::attachment::COPY_MAX`] and referenced by its
//!   absolute path above that; one the app wrote for this
//!   (`remove_after`) is always copied, up to
//!   [`ensemblr_core::attachment::STORE_MAX`], then removed.
//! - Text is stored, up to `STORE_MAX`, under the name it came with.
//!
//! A payload is named after its first bytes
//! ([`ensemblr_core::attachment::file_name`]) and stored at
//! `<worktree>/.context/attachments/<sha256>/<name>`
//! ([`ensemblr_core::attachment::stored_path`]): written to a temporary
//! file in that directory, then hard-linked into place, so no reader sees
//! half a file and two writers of the same payload converge. Equal bytes
//! under an equal name are stored once. `.context/` is git-ignored
//! (phase 4). Phases 9 and 10 store a terminal selection, a diff and
//! review threads through [`store`] too.

use std::sync::Arc;

use ensemblr_core::WorkspaceId;
use ensemblr_core::attachment::Attachment;
use ensemblr_protocol::{AttachmentSource, Failure};

use crate::shared::Shared;

/// Stores or references `source` for `workspace`'s composer, off the
/// async runtime's threads.
///
/// # Errors
///
/// `unknown_workspace`; `no_live_workspace` for an archived one;
/// `attachment` (`unreadable`, `too_large`); `invalid_request` for a
/// Workspace path that leaves the worktree or a name that isn't one path
/// component.
#[expect(
    clippy::unimplemented,
    reason = "phase 8 step 0: Builder C stores attachments"
)]
pub(crate) async fn store(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    source: AttachmentSource,
) -> Result<Attachment, Failure> {
    let _ = (shared, workspace, source);
    unimplemented!("phase 8, Builder C")
}
