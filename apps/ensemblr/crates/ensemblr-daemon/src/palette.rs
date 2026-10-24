//! The command palette's matches (phase 15 §1.8, §2.5, Builder B):
//! `nucleo-matcher` over Workspaces (name, then branch; the better of the
//! two), Projects and Sessions by name, and one Workspace's files from
//! phase 8's file index (`files::index`), reused rather than asked again.
//! One matcher is
//! reused and nothing is allocated per item; the answer carries ids, scores
//! and positions, as the app has every label.

use std::sync::Arc;

use ensemblr_core::WorkspaceId;
use ensemblr_protocol::{Failure, Response};

use crate::config::Config;
use crate::shared::Shared;

/// The matcher and its buffers, reused between queries (Builder B fills
/// it in).
#[derive(Debug)]
pub(crate) struct Service {}

impl Service {
    /// The service for a daemon run with `config`.
    pub(crate) fn new(config: &Config) -> Self {
        let _ = config;
        Self {}
    }
}

/// The matches for `query`, number `seq` → `PaletteResults`.
///
/// # Errors
///
/// `unknown_workspace` when `workspace` names none.
pub(crate) fn search(
    shared: &Arc<Shared>,
    seq: u32,
    query: &str,
    workspace: Option<WorkspaceId>,
    limit: u16,
) -> Result<Response, Failure> {
    let _ = (shared, seq, query, workspace, limit);
    Err(Failure::Unsupported)
}
