//! Files to copy (the guide's "Copying files"): a new worktree gets the
//! gitignored files of the Project's checkout that match the patterns of
//! the first layer that declares any, never a tracked file and never one no
//! pattern names. Archiving keeps the same files of the worktree.

use std::path::{Path, PathBuf};

use ensemblr_core::layers;
use ensemblr_protocol::Failure;

use crate::files;
use crate::git::cli;
use crate::settings::LayerData;
use crate::shared::Shared;

/// The legacy list of patterns, which outranks every layer.
const WORKTREE_INCLUDE: &str = ".worktreeinclude";

/// The `.worktreeinclude` in use: the worktree's, else the checkout's.
fn worktree_include(worktree: &Path, root: &Path) -> Option<String> {
    [worktree, root]
        .into_iter()
        .find_map(|dir| files::read_small_text(&dir.join(WORKTREE_INCLUDE), files::SMALL_FILE_MAX))
}

/// The files under `dir` to copy, relative to it, by `layers` and the
/// `.worktreeinclude` of `worktree` or `root`.
pub(super) async fn matching(
    shared: &Shared,
    dir: &Path,
    worktree: &Path,
    root: &Path,
    layers: &LayerData,
) -> Result<Vec<PathBuf>, Failure> {
    let include = worktree_include(worktree, root);
    let (patterns, from) = layers::files_to_copy(include.as_deref(), &layers.layers());
    tracing::debug!(?from, ?patterns, "files to copy");
    cli::ignored_matching(&shared.config, dir, &patterns).await
}

/// Copies the files to copy from the Project's checkout at `root` into the
/// new worktree. Best effort: a file that can't be copied is logged and
/// skipped, and creation goes on.
pub(super) async fn copy_in(shared: &Shared, root: &Path, worktree: &Path, layers: &LayerData) {
    let found = match matching(shared, root, worktree, root, layers).await {
        Ok(found) => found,
        Err(failure) => {
            tracing::warn!(%failure, "couldn't list the files to copy");
            return;
        }
    };
    let (root, worktree) = (root.to_owned(), worktree.to_owned());
    // Best effort: what failed is logged, and the checkout still has it.
    let copied = tokio::task::spawn_blocking(move || {
        let _all = copy_all(&root, &worktree, &found);
    })
    .await;
    if let Err(error) = copied {
        tracing::warn!(%error, "copying the files to copy stopped");
    }
}

/// Copies each of `relative` from `from` to `to`, leaving what is there
/// already alone and never writing through a link `to` holds. Whether
/// every file that wasn't there got copied; each one that didn't is logged.
pub(super) fn copy_all(from: &Path, to: &Path, relative: &[PathBuf]) -> bool {
    let mut all = true;
    for path in relative {
        if to.join(path).symlink_metadata().is_ok() {
            continue;
        }
        if let Err(error) = files::copy_file(&from.join(path), to, path) {
            tracing::warn!(%error, path = %path.display(), "couldn't copy a file");
            all = false;
        }
    }
    all
}
