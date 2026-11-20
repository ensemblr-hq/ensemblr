//! Each worktree's login-shell `PATH`, asked once per daemon run: the
//! user's login shell started in the worktree, so `.nvmrc`, `mise.toml`
//! and the like count, through `ensemblr_harness::login_path`.

use std::collections::HashMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::sync::OnceCell;

use crate::shared::Shared;
use crate::state::lock;

/// How long a login shell gets to say its `PATH`.
const LIMIT: Duration = Duration::from_secs(3);

/// The `PATH`s found, by worktree. A miss (the shell wouldn't say, or was
/// too slow) is not kept, so the next terminal asks again.
#[derive(Debug, Default)]
pub(super) struct LoginPaths {
    found: Mutex<HashMap<PathBuf, Arc<OnceCell<Option<OsString>>>>>,
}

impl LoginPaths {
    /// `worktree`'s `PATH` as `shell` sets it up, asked until one is found
    /// and then remembered; callers that come meanwhile share the attempt,
    /// a miss included.
    pub(super) async fn get(&self, shell: &Path, worktree: &Path) -> Option<OsString> {
        let cell = Arc::clone(lock(&self.found).entry(worktree.to_owned()).or_default());
        let path = cell
            .get_or_init(|| async {
                let path = ensemblr_harness::login_path(shell, worktree, LIMIT).await;
                if path.is_none() {
                    tracing::warn!(
                        worktree = %worktree.display(),
                        "the login shell gave no PATH; the worktree's terminals get the daemon's"
                    );
                }
                path
            })
            .await
            .clone();
        if path.is_none() {
            // Not kept: a later start asks again, unless another took its
            // place meanwhile.
            let mut found = lock(&self.found);
            if found
                .get(worktree)
                .is_some_and(|kept| Arc::ptr_eq(kept, &cell))
            {
                found.remove(worktree);
            }
        }
        path
    }

    /// Drops `worktree`'s answer once its Workspace is archived or deleted,
    /// so the map doesn't keep every worktree the daemon ever opened.
    pub(super) fn forget(&self, worktree: &Path) {
        lock(&self.found).remove(worktree);
    }
}

/// `worktree`'s login-shell `PATH`, unless this daemon runs none of the
/// user's own startup files.
pub(super) async fn get(shared: &Shared, worktree: &Path) -> Option<OsString> {
    let terminals = &shared.terminals;
    if !terminals.capture {
        return None;
    }
    terminals.paths.get(&terminals.login_shell, worktree).await
}
