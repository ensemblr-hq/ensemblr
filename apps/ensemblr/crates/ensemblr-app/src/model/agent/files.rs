//! Checkpoints, attachments and linked directories as plain data (phase
//! 11, Builder C): why a prompt's Restore item is off, what a restore does
//! to each file, a chat's linked directories after a change, and the
//! folder a store refused for being outside the Workspace.

use std::path::{Path, PathBuf};

use ensemblr_client::{AttachmentProblem, ClientError, Failure, FileStatus};

/// Why a prompt's "Restore files to before this turn…" is off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Blocked {
    /// A turn runs, or waits for the user, in the Workspace.
    TurnsRunning,
    /// The app isn't connected to its daemon.
    Disconnected,
    /// The checkpoint is gone: only the newest are kept.
    Pruned,
}

/// Why a restore can't start, if it can't: `restore_live` is whether
/// Restore Checkpoint… is live in the window (the command table's rule),
/// `attach_live` whether Attach Folder… is, which only a lost connection
/// turns off where a prompt shows, and `pruned` whether the Workspace's
/// list lacks the checkpoint.
pub(crate) const fn blocked(
    restore_live: bool,
    attach_live: bool,
    pruned: bool,
) -> Option<Blocked> {
    if pruned {
        Some(Blocked::Pruned)
    } else if restore_live {
        None
    } else if attach_live {
        Some(Blocked::TurnsRunning)
    } else {
        Some(Blocked::Disconnected)
    }
}

/// What a restore does to a file that changed as `status` says from the
/// checkpoint to now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Undo {
    /// It is new since: the restore removes it.
    Remove,
    /// It changed since: the restore puts the old text back.
    Revert,
    /// It went since: the restore brings it back.
    BringBack,
}

/// What a restore does to a file `status` describes.
pub(crate) const fn undo(status: &FileStatus) -> Undo {
    match status {
        FileStatus::Added | FileStatus::Untracked => Undo::Remove,
        FileStatus::Deleted => Undo::BringBack,
        FileStatus::Modified | FileStatus::Renamed { .. } => Undo::Revert,
    }
}

/// `current` with `added` after it, each directory once, in order.
pub(crate) fn with_links(
    current: &[PathBuf],
    added: impl IntoIterator<Item = PathBuf>,
) -> Vec<PathBuf> {
    let mut links = current.to_vec();
    for path in added {
        if !links.contains(&path) {
            links.push(path);
        }
    }
    links
}

/// `current` without `gone`.
pub(crate) fn without_link(current: &[PathBuf], gone: &Path) -> Vec<PathBuf> {
    current
        .iter()
        .filter(|path| path.as_path() != gone)
        .cloned()
        .collect()
}

/// `path` as the linked row shows it: under `home` as `~/…`.
pub(crate) fn shown_path(path: &Path, home: Option<&Path>) -> String {
    match home.and_then(|home| path.strip_prefix(home).ok()) {
        Some(rest) if rest.as_os_str().is_empty() => "~".to_owned(),
        Some(rest) => format!("~/{}", rest.display()),
        None => path.display().to_string(),
    }
}

/// The folder the daemon wouldn't attach because it is outside the
/// Workspace: what the composer offers to link instead.
pub(crate) fn outside_folder(error: &ClientError) -> Option<&Path> {
    match error {
        ClientError::Daemon(Failure::Attachment {
            problem: AttachmentProblem::FolderOutsideWorkspace { path },
        }) => Some(path),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use ensemblr_client::{AttachmentProblem, ClientError, Failure, FileStatus};

    use super::{
        Blocked, Undo, blocked, outside_folder, shown_path, undo, with_links, without_link,
    };

    #[test]
    fn a_pruned_checkpoint_says_so_before_a_running_turn() {
        assert_eq!(blocked(true, true, false), None);
        assert_eq!(blocked(false, true, false), Some(Blocked::TurnsRunning));
        assert_eq!(blocked(false, false, false), Some(Blocked::Disconnected));
        assert_eq!(blocked(true, true, true), Some(Blocked::Pruned));
        assert_eq!(blocked(false, true, true), Some(Blocked::Pruned));
    }

    #[test]
    fn a_restore_undoes_what_changed_since_the_checkpoint() {
        assert_eq!(undo(&FileStatus::Added), Undo::Remove);
        assert_eq!(undo(&FileStatus::Untracked), Undo::Remove);
        assert_eq!(undo(&FileStatus::Deleted), Undo::BringBack);
        assert_eq!(undo(&FileStatus::Modified), Undo::Revert);
        assert_eq!(
            undo(&FileStatus::Renamed {
                from: "old.rs".to_owned()
            }),
            Undo::Revert
        );
    }

    #[test]
    fn links_keep_their_order_and_come_once() {
        let a = PathBuf::from("/code/a");
        let b = PathBuf::from("/code/b");
        let linked = with_links(std::slice::from_ref(&a), [b.clone(), a.clone()]);

        assert_eq!(linked, [a.clone(), b.clone()]);
        assert_eq!(without_link(&linked, &a), [b]);
    }

    #[test]
    fn a_path_under_home_shows_with_a_tilde() {
        let home = Path::new("/home/you");

        assert_eq!(
            shown_path(Path::new("/home/you/code/sibling"), Some(home)),
            "~/code/sibling"
        );
        assert_eq!(shown_path(home, Some(home)), "~");
        assert_eq!(shown_path(Path::new("/srv/data"), Some(home)), "/srv/data");
        assert_eq!(shown_path(Path::new("/srv/data"), None), "/srv/data");
    }

    #[test]
    fn only_a_folder_outside_the_workspace_is_offered_to_link() {
        let outside = ClientError::Daemon(Failure::Attachment {
            problem: AttachmentProblem::FolderOutsideWorkspace {
                path: PathBuf::from("/code/sibling"),
            },
        });
        let unreadable = ClientError::Daemon(Failure::Attachment {
            problem: AttachmentProblem::Unreadable {
                path: PathBuf::from("/code/sibling"),
            },
        });

        assert_eq!(outside_folder(&outside), Some(Path::new("/code/sibling")));
        assert_eq!(outside_folder(&unreadable), None);
        assert_eq!(outside_folder(&ClientError::Disconnected), None);
    }
}
