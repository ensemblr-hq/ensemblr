//! Builder C: the review side of the Main window (plan §3.1): the shown
//! Workspace's Changes, Review and Checks feeds (Checks only while its tab
//! shows), the source and the panel's tab, the code surface's documents,
//! the highlight and text caches. C declares its own submodules here
//! (`state/review/*.rs`).
//!
//! Two seams meet phase 8, which builds the chat tabs and the composer in
//! the same wave, and the orchestrator joins them at the wave-3 merge:
//!
//! - Add to chat: a view asks for it by emitting [`ToChat`] from
//!   [`ReviewState`]; phase 8's composer subscribes and stores each item as
//!   an Attachment (phase 8's `StoreAttachment`). Until then nobody
//!   listens, and C's tests assert the event.
//! - Agent actions go to the chat tab in front, else the last visited:
//!   phase 8's tab strip calls [`ReviewState::set_chat_target`]. With none,
//!   `SendAction` opens a new Session.
//!
//! A file or a diff opens as a preview tab: [`ReviewState::open`] emits
//! [`Preview`], and phase 8's tab strip hosts C's code surface for it
//! (phase 12's `open_tab file|diff` asks for the same).
#![expect(dead_code, reason = "step 0: Builder C and phase 8 reach these")]

use ensemblr_client::FileRef;
use ensemblr_core::review::DiffSource;
use ensemblr_core::review::comment::Document;
use ensemblr_core::{RepoPath, SessionId, WorkspaceId};
use gpui::{Context, Entity, EventEmitter};

use crate::state::app::AppState;

/// Something for the chat in front to attach.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ToChat {
    /// Documents the daemon wrote: comment threads, a diff.
    Documents {
        /// The Workspace.
        workspace: WorkspaceId,
        /// The documents, in order.
        documents: Vec<Document>,
    },
    /// Files or folders of the worktree.
    Paths {
        /// The Workspace.
        workspace: WorkspaceId,
        /// The paths, in order.
        paths: Vec<RepoPath>,
    },
}

/// What a preview tab shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Preview {
    /// A file, read-only, perhaps outside the worktree.
    File {
        /// The Workspace.
        workspace: WorkspaceId,
        /// The file.
        file: FileRef,
    },
    /// A changed file's diff.
    Diff {
        /// The Workspace.
        workspace: WorkspaceId,
        /// The source.
        source: DiffSource,
        /// The file.
        path: RepoPath,
    },
    /// A conflicted file, ours against theirs.
    Conflict {
        /// The Workspace.
        workspace: WorkspaceId,
        /// The file.
        path: RepoPath,
    },
}

/// The review side of one Main window.
pub(crate) struct ReviewState {
    app: Entity<AppState>,
    /// The chat agent actions go to.
    chat: Option<SessionId>,
}

impl EventEmitter<ToChat> for ReviewState {}

impl EventEmitter<Preview> for ReviewState {}

impl ReviewState {
    /// The review side for `app`'s selection.
    pub(crate) const fn new(app: Entity<AppState>, _cx: &mut Context<'_, Self>) -> Self {
        Self { app, chat: None }
    }

    /// The chat agent actions go to: phase 8's tab strip sets it.
    pub(crate) fn set_chat_target(
        &mut self,
        session: Option<SessionId>,
        _cx: &mut Context<'_, Self>,
    ) {
        self.chat = session;
    }

    /// Opens `preview` in a preview tab.
    #[expect(
        clippy::unused_self,
        reason = "step 0: Builder C keeps the tab it opened"
    )]
    pub(crate) fn open(&mut self, preview: Preview, cx: &mut Context<'_, Self>) {
        cx.emit(preview);
    }
}
