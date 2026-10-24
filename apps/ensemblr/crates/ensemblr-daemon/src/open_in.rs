//! Open in (phase 15 §1.12, §2.5, Builder B; Ensemblr 0.2 ADR 0028): on
//! Linux, the `.desktop` files under `$XDG_DATA_HOME` and `$XDG_DATA_DIRS`
//! (NixOS's profiles included), classified by `ensemblr_core::desktop_entry`,
//! their icons found in the theme, then `hicolor`, then `pixmaps`, cached
//! in memory until a rescan; launched detached under `setsid` with the
//! app's `LaunchEnv`, `Terminal=true` ones through the primary terminal.
//! The primary is the target used last, in the local table under
//! `open_in.primary`. macOS lists none until phase 18. Platform code goes in
//! `open_in/linux.rs` and `open_in/macos.rs`, declared here.

use std::sync::Arc;

use ensemblr_core::WorkspaceId;
use ensemblr_protocol::settings::LaunchEnv;
use ensemblr_protocol::{Failure, Response};

use crate::config::Config;
use crate::shared::Shared;

/// The targets found, cached (Builder B fills it in).
#[derive(Debug)]
pub(crate) struct Service {}

impl Service {
    /// The service for a daemon run with `config`; it looks for nothing
    /// yet.
    pub(crate) fn new(config: &Config) -> Self {
        let _ = config;
        Self {}
    }
}

/// The targets, found again with `rescan` → `OpenTargets`.
///
/// # Errors
///
/// None yet.
#[expect(
    clippy::unused_async,
    reason = "phase 15 step 0: Builder B reads the desktop files off the runtime's workers"
)]
pub(crate) async fn list(shared: &Arc<Shared>, rescan: bool) -> Result<Response, Failure> {
    let _ = (shared, rescan);
    Err(Failure::Unsupported)
}

/// Opens `workspace`'s folder in `target`, which becomes the primary →
/// `Done`.
///
/// # Errors
///
/// `unknown_workspace`, `unknown_open_target`, `launch_failed`.
#[expect(
    clippy::unused_async,
    reason = "phase 15 step 0: Builder B launches the target"
)]
pub(crate) async fn open(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    target: &str,
    launch: LaunchEnv,
) -> Result<Response, Failure> {
    let _ = (shared, workspace, target, launch);
    Err(Failure::Unsupported)
}
