//! Where a package's files go on the target, and putting one there without
//! following a link (ADR 0194): `.context/` into the new worktree, and each
//! Harness's transcripts where that Harness looks for them.

use std::fs::{self, File, OpenOptions};
use std::io;
use std::os::unix::fs::OpenOptionsExt as _;
use std::path::{Component, Path, PathBuf};

use ensemblr_core::session::HarnessId;

use crate::config::Homes;

/// Where Codex, Pi and Muse Code keep their sessions, below their homes.
const SESSIONS: &str = "sessions";

/// What the name of a file being written starts with, until it is renamed.
const TEMPORARY: &str = ".ensemblr-move.";

/// Where `harness` keeps what the package calls `relative`, for its
/// conversation `id` in a worktree at `worktree`, and the outermost
/// directory in which a link is refused. `None` for the fake, which keeps
/// nothing.
///
/// `relative` is what follows `<session>/` in the package's name, as the
/// source made it:
///
/// - Claude Code: relative to its projects entry, so `<id>.jsonl` or
///   `<id>/…`, nothing else (`None`); the entry is named after the
///   *target's* worktree.
/// - Codex: the rollout's file name. Where it goes is Codex's own business:
///   the rollout of that thread that is here, else its date directory from
///   the thread's id.
/// - Pi: relative to the Session's directory.
/// - Muse Code: relative to `sessions/`, as its driver accepts it.
///
/// Only this conversation's files are accepted: a Claude entry may also hold
/// earlier conversations from the same worktree.
pub(super) fn destination(
    homes: &Homes,
    harness: HarnessId,
    id: ensemblr_base::SessionId,
    worktree: &Path,
    relative: &str,
) -> Option<(PathBuf, PathBuf)> {
    match harness {
        HarnessId::ClaudeCode => {
            let own = relative == format!("{id}.jsonl")
                || relative
                    .strip_prefix(&id.to_string())
                    .is_some_and(|rest| rest.starts_with('/'));
            let entry = ensemblr_sandbox::claude_projects_entry(&homes.home, worktree);
            own.then(|| (entry.join(relative), entry))
        }
        HarnessId::Codex => {
            let sessions = ensemblr_codex::sessions_directory(&homes.codex);
            Some((ensemblr_codex::rollout_path(&sessions, id), sessions))
        }
        HarnessId::Pi => {
            let directory = ensemblr_pi::session_directory(&homes.pi, id);
            Some((directory.join(relative), homes.pi.join(SESSIONS)))
        }
        HarnessId::Muse => {
            let dest = ensemblr_muse::restored_file(&homes.muse, id, Path::new(relative))?;
            Some((dest, homes.muse.clone()))
        }
        HarnessId::Fake => None,
    }
}

fn refused(what: &str, path: &Path) -> io::Error {
    io::Error::new(
        io::ErrorKind::PermissionDenied,
        format!("{what}: {}", path.display()),
    )
}

/// Makes each directory of `dest`'s parent below `root`, refusing a link or
/// a file where a directory belongs. `root` itself may be a link: Nix keeps
/// `~/.claude` as one.
pub(super) fn directories(root: &Path, dest: &Path) -> io::Result<PathBuf> {
    let parent = dest
        .parent()
        .and_then(|parent| parent.strip_prefix(root).ok())
        .ok_or_else(|| refused("outside its place", dest))?;
    fs::create_dir_all(root)?;
    let mut current = root.to_owned();
    for part in parent.components() {
        let Component::Normal(part) = part else {
            return Err(refused("not a plain path", dest));
        };
        current.push(part);
        match fs::symlink_metadata(&current) {
            Ok(found) if found.is_dir() => {}
            Ok(_) => return Err(refused("a link or a file where a folder belongs", &current)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => fs::create_dir(&current)?,
            Err(error) => return Err(error),
        }
    }
    Ok(current)
}

/// Writes `dest`, which must be inside `root`, with what `body` puts in it,
/// replacing a file that is there, never a link or a folder: the bytes go to
/// a temporary file beside it, which is renamed over it. The mode is the
/// package's, without anything but the owner's and the group's and others'
/// permission bits, and the owner can always read and write it.
///
/// # Errors
///
/// The disk's, and a refusal for a path that isn't plainly inside `root`.
pub(super) fn place_at<E: From<io::Error>>(
    root: &Path,
    dest: &Path,
    mode: u32,
    body: impl FnOnce(&mut File) -> Result<(), E>,
) -> Result<(), E> {
    let parent = directories(root, dest)?;
    match fs::symlink_metadata(dest) {
        Ok(found) if found.is_file() => {}
        Ok(_) => return Err(refused("a link or a folder where a file belongs", dest).into()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error.into()),
    }
    let temporary = parent.join(format!("{TEMPORARY}{}", uuid::Uuid::now_v7().simple()));
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode((mode & 0o777) | 0o600)
        .open(&temporary)?;
    let written = body(&mut file);
    drop(file);
    if let Err(error) = written {
        let _gone = fs::remove_file(&temporary);
        return Err(error);
    }
    fs::rename(&temporary, dest).inspect_err(|_| {
        let _gone = fs::remove_file(&temporary);
    })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::io::Write as _;
    use std::os::unix::fs::symlink;

    use super::*;

    fn put(root: &Path, relative: &str, body: &[u8]) -> io::Result<()> {
        place_at(root, &root.join(relative), 0o644, |file| {
            file.write_all(body)
        })
    }

    #[test]
    fn a_file_is_placed_with_its_folders_and_replaces_one_that_was_there() {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path().join("root");
        put(&root, "a/b/c.txt", b"one").unwrap();
        put(&root, "a/b/c.txt", b"two").unwrap();
        assert_eq!(fs::read(root.join("a/b/c.txt")).unwrap(), b"two");
        let left: Vec<_> = fs::read_dir(root.join("a/b")).unwrap().collect();
        assert_eq!(left.len(), 1, "no temporary file is left");
    }

    #[test]
    fn a_link_where_a_folder_or_the_file_belongs_is_refused() {
        let directory = tempfile::tempdir().unwrap();
        let (root, outside) = (
            directory.path().join("root"),
            directory.path().join("outside"),
        );
        fs::create_dir_all(&root).unwrap();
        fs::create_dir_all(&outside).unwrap();
        symlink(&outside, root.join("link")).unwrap();
        assert!(put(&root, "link/stolen.txt", b"x").is_err());
        assert!(!outside.join("stolen.txt").exists());

        fs::write(outside.join("target.txt"), "keep").unwrap();
        symlink(outside.join("target.txt"), root.join("file.txt")).unwrap();
        assert!(put(&root, "file.txt", b"x").is_err());
        assert_eq!(fs::read(outside.join("target.txt")).unwrap(), b"keep");
    }

    #[test]
    fn a_path_outside_the_root_is_refused_and_a_linked_root_is_followed() {
        let directory = tempfile::tempdir().unwrap();
        let real = directory.path().join("real");
        fs::create_dir_all(&real).unwrap();
        let root = directory.path().join("root-link");
        symlink(&real, &root).unwrap();
        put(&root, "x/y.txt", b"fine").unwrap();
        assert_eq!(fs::read(real.join("x/y.txt")).unwrap(), b"fine");
        let outside = directory.path().join("elsewhere.txt");
        let result = place_at(&root, &outside, 0o644, |file| file.write_all(b"no"));
        assert!(result.is_err());
        assert!(!outside.exists());
    }

    #[test]
    fn each_harness_finds_its_transcript_where_it_looks() {
        let directory = tempfile::tempdir().unwrap();
        let homes = Homes {
            home: directory.path().join("home"),
            codex: directory.path().join("codex"),
            pi: directory.path().join("pi"),
            muse: directory.path().join("muse"),
        };
        let id = ensemblr_base::SessionId::from_uuid(uuid::Uuid::now_v7());
        let worktree = directory.path().join("worktree");
        fs::create_dir_all(&worktree).unwrap();

        let (claude, root) = destination(
            &homes,
            HarnessId::ClaudeCode,
            id,
            &worktree,
            &format!("{id}.jsonl"),
        )
        .unwrap();
        assert_eq!(claude, root.join(format!("{id}.jsonl")));
        assert!(root.starts_with(homes.home.join(".claude/projects")));
        let own = |relative: &str| {
            destination(&homes, HarnessId::ClaudeCode, id, &worktree, relative).is_some()
        };
        assert!(own(&format!("{id}/subagents/a.jsonl")));
        let other = ensemblr_base::SessionId::from_uuid(uuid::Uuid::now_v7());
        assert!(
            !own(&format!("{other}.jsonl")),
            "another conversation's transcript"
        );
        assert!(!own(&format!("{id}x.jsonl")) && !own(&format!("{id}")));

        let (codex, root) =
            destination(&homes, HarnessId::Codex, id, &worktree, "rollout-x.jsonl").unwrap();
        assert!(codex.starts_with(&root) && root == homes.codex.join("sessions"));
        assert!(codex.to_string_lossy().ends_with(&format!("-{id}.jsonl")));

        let (pi, _) = destination(&homes, HarnessId::Pi, id, &worktree, "a.jsonl").unwrap();
        assert_eq!(
            pi,
            ensemblr_pi::session_directory(&homes.pi, id).join("a.jsonl")
        );

        assert!(destination(&homes, HarnessId::Fake, id, &worktree, "x").is_none());
    }

    /// Verifies restoring a Muse log places it under the destination private data folder.
    #[test]
    fn a_muse_log_goes_back_under_the_private_data_folder() {
        let directory = tempfile::tempdir().unwrap();
        let homes = Homes {
            home: directory.path().join("home"),
            codex: directory.path().join("codex"),
            pi: directory.path().join("pi"),
            muse: directory.path().join("muse"),
        };
        let id = ensemblr_base::SessionId::from_uuid(uuid::Uuid::now_v7());
        let name = format!("2026/12/31/{id}/session.jsonl");

        assert_eq!(
            destination(&homes, HarnessId::Muse, id, directory.path(), &name),
            Some((
                homes.muse.join("muse/sessions").join(&name),
                homes.muse.clone()
            ))
        );
    }
}
