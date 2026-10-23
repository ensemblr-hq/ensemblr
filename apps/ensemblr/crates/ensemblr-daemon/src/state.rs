//! What the lifecycle keeps: the store, the Projects and Workspaces folded
//! from it, a git-write lock per Project and an operation lock per
//! Workspace (phase 4, Builder C).

use crate::config::Config;
use crate::shared::StartError;

/// The lifecycle's state.
#[derive(Debug)]
pub(crate) struct State {}

impl State {
    /// Opens the store under `config`'s data directory and folds it.
    #[expect(
        clippy::unnecessary_wraps,
        reason = "step 0 stub; Builder C implements it"
    )]
    pub(crate) fn open(config: &Config) -> Result<Self, StartError> {
        let _ = config;
        Ok(Self {})
    }
}
