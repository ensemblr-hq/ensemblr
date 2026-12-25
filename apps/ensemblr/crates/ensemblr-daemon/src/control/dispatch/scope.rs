//! The Workspace a handler acts on. Whether the caller may name it is
//! `ensemblr_control::policy`'s.

use ensemblr_control::args::id;
use ensemblr_control::envelope::Code;
use ensemblr_control::{Envelope, Origin};
use ensemblr_core::{Lifecycle, WorkspaceId};

use crate::shared::Shared;

/// The live Workspace a handler acts on: `named`, or else the caller's own.
///
/// # Errors
///
/// `not-found` for an id that isn't a live Workspace's; `invalid-args`
/// for the Concierge naming none.
pub(crate) fn target(
    shared: &Shared,
    origin: &Origin,
    named: Option<&str>,
) -> Result<WorkspaceId, Envelope> {
    let Some(named) = named else {
        return origin.workspace.ok_or_else(|| {
            Envelope::new(
                Code::InvalidArgs,
                "Name the `workspaceId` to act on: the Concierge has no workspace of its own.",
            )
        });
    };
    let live = id(named).filter(|workspace| {
        shared
            .state
            .records()
            .workspaces
            .get(workspace)
            .is_some_and(|entry| entry.workspace.lifecycle == Lifecycle::Live)
    });
    live.ok_or_else(|| {
        Envelope::new(
            Code::NotFound,
            format!(
                "No open workspace has the id `{named}`. List them with `{}` and use one of \
                 their ids.",
                origin.spelling.tool("list_workspaces")
            ),
        )
    })
}
