//! A Workspace's `.context/` folder: what keeps it out of git. Phase 19's
//! Move sends its files whole and puts each through
//! [`super::files::place_inside`].

use std::fs;
use std::io;
use std::path::Path;

use ensemblr_host::files::private_directory;

use super::PREFIX;
use super::files;

/// The folder, in a worktree.
const FOLDER: &str = ".context";

/// What keeps the folder out of git, which every Machine writes itself.
const IGNORE: &str = ".gitignore";

/// Keeps `.context/` out of git in `worktree`: a `.gitignore` inside it
/// that ignores everything, as a new Workspace has.
pub(super) fn ignore(worktree: &Path) -> io::Result<()> {
    let folder = worktree.join(FOLDER);
    private_directory(&folder)?;
    let ignore = folder.join(IGNORE);
    if fs::symlink_metadata(&ignore).is_err() {
        files::write_whole(&ignore, b"*\n", PREFIX)?;
    }
    Ok(())
}
