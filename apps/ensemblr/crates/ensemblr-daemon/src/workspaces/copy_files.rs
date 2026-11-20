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

/// Where under `.context/` Restore puts a kept file whose path the restored
/// branch now holds with other bytes.
const SET_ASIDE: &str = "kept-at-archive";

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

/// Copies the files an archive kept back into `to`, as [`copy_all`] does,
/// except that one whose path the restored branch now holds with other
/// bytes goes to `.context/kept-at-archive/<path>` rather than being
/// dropped: the archive's copy is the only one, and the next archive keeps
/// `.context/`. Whether every file landed somewhere.
// shortcut: a set-aside file is only logged, no Notice; add one if users miss it.
pub(super) fn copy_back_all(from: &Path, to: &Path, relative: &[PathBuf]) -> bool {
    let mut all = true;
    for path in relative {
        let source = from.join(path);
        let target = match to.join(path).symlink_metadata() {
            Err(_) => path.clone(),
            Ok(_) if same_bytes(&source, &to.join(path)) => continue,
            Ok(_) => Path::new(".context").join(SET_ASIDE).join(path),
        };
        match files::copy_file(&source, to, &target) {
            Err(error) => {
                tracing::warn!(%error, path = %path.display(), "couldn't copy a kept file back");
                all = false;
            }
            Ok(()) if target != *path => {
                tracing::warn!(path = %path.display(), aside = %target.display(), "the branch holds this path now; the kept file was set aside");
            }
            Ok(()) => {}
        }
    }
    all
}

/// Whether the regular files `one` and `two` hold the same bytes; a link,
/// a pipe or anything unreadable isn't.
fn same_bytes(one: &Path, two: &Path) -> bool {
    let len = |path: &Path| {
        Some(
            path.symlink_metadata()
                .ok()
                .filter(std::fs::Metadata::is_file)?
                .len(),
        )
    };
    let (Some(len), Some(other)) = (len(one), len(two)) else {
        return false;
    };
    let read = |path: &Path| crate::context_files::read_capped(path, len).ok();
    len == other && matches!((read(one), read(two)), (Some(a), Some(b)) if a == b)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};

    use super::copy_back_all;

    #[test]
    fn a_kept_file_the_branch_now_tracks_is_set_aside_not_dropped() {
        let temp = tempfile::tempdir().unwrap();
        let (kept, worktree) = (temp.path().join("kept"), temp.path().join("worktree"));
        fs::create_dir_all(&kept).unwrap();
        fs::create_dir_all(&worktree).unwrap();
        for (name, saved, there) in [
            ("local.env", "SECRET=1", Some("placeholder")),
            ("same.env", "A=1", Some("A=1")),
            ("new.env", "B=2", None),
        ] {
            fs::write(kept.join(name), saved).unwrap();
            if let Some(there) = there {
                fs::write(worktree.join(name), there).unwrap();
            }
        }
        let names = ["local.env", "same.env", "new.env"].map(PathBuf::from);

        assert!(copy_back_all(&kept, &worktree, &names));

        let read = |path: &str| fs::read_to_string(worktree.join(path)).unwrap();
        assert_eq!(read("local.env"), "placeholder");
        assert_eq!(read(".context/kept-at-archive/local.env"), "SECRET=1");
        assert_eq!(read("new.env"), "B=2");
        assert!(!Path::new(&worktree.join(".context/kept-at-archive/same.env")).exists());
    }
}
