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

/// The `.worktreeinclude` in use for the worktree at `worktree`: its own,
/// else that of the checkout at `root`.
pub(crate) fn worktree_include(worktree: &Path, root: &Path) -> Option<String> {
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
    copy_in_where(shared, root, worktree, layers, false).await;
}

/// [`copy_in`] for a Child worktree, whose `.context/` is a link to the
/// root's: a file under `.context/` is left out, so a cut never writes into
/// the root's scratch folder.
pub(super) async fn copy_in_child(
    shared: &Shared,
    root: &Path,
    worktree: &Path,
    layers: &LayerData,
) {
    copy_in_where(shared, root, worktree, layers, true).await;
}

/// [`copy_in`], leaving out what is under `.context/` when `skip_context`.
async fn copy_in_where(
    shared: &Shared,
    root: &Path,
    worktree: &Path,
    layers: &LayerData,
    skip_context: bool,
) {
    let mut found = match matching(shared, root, worktree, root, layers).await {
        Ok(found) => found,
        Err(failure) => {
            tracing::warn!(%failure, "couldn't list the files to copy");
            return;
        }
    };
    if skip_context {
        found.retain(|path| !path.starts_with(".context"));
    }
    let (root, worktree) = (root.to_owned(), worktree.to_owned());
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
    ignore_staged(to);
    let mut all = true;
    for path in relative {
        if to.join(path).symlink_metadata().is_ok() {
            continue;
        }
        if let Err(error) = files::copy_file(&from.join(path), to, path, None) {
            tracing::warn!(%error, path = %path.display(), "couldn't copy a file");
            all = false;
        }
    }
    all
}

/// Keeps what a crash midway through a copy into the worktree at `to` leaves
/// behind, which can hold part of a secret, out of git. A failure is logged:
/// the copy goes on.
fn ignore_staged(to: &Path) {
    let line = format!("{}*", ensemblr_host::replace::STAGED_PREFIX);
    if let Err(error) = super::exclude(to, &line) {
        tracing::warn!(%error, "couldn't have git ignore a half-copied file");
    }
}

/// Copies the files an archive kept back into `to`, as [`copy_all`] does,
/// except that one the restored branch's tree keeps from its own path (it
/// holds that path with other bytes, or a file or a link where a folder of
/// the path was) is set aside under `.context/` rather than dropped: the
/// archive's copy is the only one, and the next archive keeps `.context/`.
/// The archive is removed later, so what lands is synced to the disk. Whether
/// every file landed somewhere and was synced.
// shortcut: a set-aside file is only logged, no Notice; add one if users miss it.
pub(super) fn copy_back_all(from: &Path, to: &Path, relative: &[PathBuf]) -> bool {
    ignore_staged(to);
    let mut unsynced = files::Unsynced::default();
    let mut all = true;
    for path in relative {
        match land(&from.join(path), to, path, &mut unsynced) {
            Err(error) => {
                tracing::warn!(%error, path = %path.display(), "couldn't copy a kept file back");
                all = false;
            }
            Ok(place) if place != *path => {
                tracing::warn!(path = %path.display(), aside = %place.display(), "the branch holds this path now; the kept file was set aside");
            }
            Ok(_) => {}
        }
    }
    if let Err(error) = unsynced.sync() {
        tracing::warn!(%error, "couldn't sync the kept files");
        all = false;
    }
    all
}

/// How many set-aside folders a kept file may try before Restore gives up.
const SET_ASIDE_TRIES: usize = 16;

/// Copies the kept file `source` to the first place under `to` that is
/// free or holds it already: `path`, then
/// `.context/kept-at-archive/<path>`, `.context/kept-at-archive-2/<path>`
/// and on, so an earlier restore's set-aside is never written over. Where
/// it landed. The folder of a file already there is noted in `unsynced` too:
/// the copy that wrote it may have failed to flush it.
///
/// What is there counts only inside the worktree, not behind a link where a
/// folder of the place was, which the copy refuses too. A place is taken when
/// it holds something else, or a folder of it is a file.
fn land(
    source: &Path,
    to: &Path,
    path: &Path,
    unsynced: &mut files::Unsynced,
) -> std::io::Result<PathBuf> {
    let set_aside = (1..=SET_ASIDE_TRIES).map(|n| {
        let folder = match n {
            1 => SET_ASIDE.to_owned(),
            n => format!("{SET_ASIDE}-{n}"),
        };
        Path::new(".context").join(folder).join(path)
    });
    let mut last = std::io::Error::other("every place to set the kept file aside is taken");
    for place in std::iter::once(path.to_owned()).chain(set_aside) {
        let there = to.join(&place);
        match there.symlink_metadata() {
            Ok(_) if folders_are_real(to, &place) && same_entry(source, &there) => {
                if let Some(folder) = there.parent() {
                    unsynced.note(to, &std::fs::canonicalize(folder)?);
                }
                return Ok(place);
            }
            Ok(_) => continue,
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => continue,
            Err(_) => {}
        }
        match files::copy_file(source, to, &place, Some(unsynced)) {
            Ok(()) => return Ok(place),
            Err(error) => last = error,
        }
    }
    Err(last)
}

/// Whether every folder of `place` under `to` is a real folder: no link,
/// no `..`.
fn folders_are_real(to: &Path, place: &Path) -> bool {
    let mut dir = to.to_owned();
    place
        .parent()
        .into_iter()
        .flat_map(Path::components)
        .all(|part| {
            dir.push(part);
            matches!(part, std::path::Component::Normal(_))
                && dir
                    .symlink_metadata()
                    .is_ok_and(|metadata| metadata.is_dir())
        })
}

/// Whether `one` and `two` are one kept entry twice: links to the same
/// target, or regular files with the same bytes.
fn same_entry(one: &Path, two: &Path) -> bool {
    match (std::fs::read_link(one), std::fs::read_link(two)) {
        (Ok(first), Ok(second)) => first.as_os_str() == second.as_os_str(),
        (Err(_), Err(_)) => same_bytes(one, two),
        _ => false,
    }
}

/// Whether the regular files `one` and `two` hold the same bytes, read a
/// piece at a time; a link, a pipe or anything unreadable isn't.
fn same_bytes(one: &Path, two: &Path) -> bool {
    use std::io::Read as _;
    const PIECE: usize = 64 * 1024;
    let open = |path: &Path| {
        let file = crate::context_files::open_plain(path).ok()?;
        let len = file.metadata().ok()?.len();
        Some((file, len))
    };
    let (Some((mut first, len)), Some((mut second, other))) = (open(one), open(two)) else {
        return false;
    };
    if len != other {
        return false;
    }
    let (mut ours, mut theirs) = (vec![0; PIECE], vec![0; PIECE]);
    loop {
        match first.read(&mut ours) {
            Ok(0) => return true,
            Ok(read) => {
                let (Some(mine), Some(there)) = (ours.get(..read), theirs.get_mut(..read)) else {
                    return false;
                };
                if second.read_exact(there).is_err() || mine != &*there {
                    return false;
                }
            }
            Err(_) => return false,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};

    use super::copy_back_all;
    use crate::files::publish;
    use crate::git::read::tests::git;

    #[test]
    fn a_retry_after_a_copy_stopped_halfway_lands_the_file_at_its_own_path() {
        /// Reads its bytes and then fails, as a full disk stops a copy.
        struct Stops(&'static [u8]);
        impl std::io::Read for Stops {
            /// Reads what is left into `buffer`; fails once nothing is, and
            /// returns how many bytes it read.
            fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
                match self.0.read(buffer)? {
                    0 => Err(std::io::ErrorKind::StorageFull.into()),
                    read => Ok(read),
                }
            }
        }
        let temp = tempfile::tempdir().unwrap();
        let (kept, worktree) = (temp.path().join("kept"), temp.path().join("worktree"));
        for dir in [&kept, &worktree] {
            fs::create_dir_all(dir).unwrap();
        }
        fs::write(kept.join(".env"), "SECRET=1").unwrap();
        let permissions = fs::metadata(kept.join(".env")).unwrap().permissions();

        let stopped = publish(
            &mut Stops(b"SEC"),
            &worktree.join(".env"),
            permissions,
            false,
        );
        assert!(stopped.is_err());
        assert!(copy_back_all(&kept, &worktree, &[PathBuf::from(".env")]));

        let names: Vec<_> = fs::read_dir(&worktree)
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert_eq!(names, [std::ffi::OsString::from(".env")]);
        let landed = fs::read_to_string(worktree.join(".env")).unwrap();
        assert_eq!(landed, "SECRET=1");
    }

    #[test]
    fn a_kept_link_is_the_same_on_a_repeat() {
        let temp = tempfile::tempdir().unwrap();
        let (kept, worktree) = (temp.path().join("kept"), temp.path().join("worktree"));
        for dir in [&kept, &worktree] {
            fs::create_dir_all(dir).unwrap();
        }
        for name in ["taken", "same"] {
            std::os::unix::fs::symlink("target", kept.join(name)).unwrap();
        }
        fs::write(worktree.join("taken"), "the branch's").unwrap();
        std::os::unix::fs::symlink("target", worktree.join("same")).unwrap();
        let names = ["taken", "same"].map(PathBuf::from);

        for _ in 0..2 {
            assert!(copy_back_all(&kept, &worktree, &names));
        }

        let aside = worktree.join(".context/kept-at-archive");
        assert_eq!(
            fs::read_link(aside.join("taken")).unwrap(),
            Path::new("target")
        );
        assert!(!aside.join("same").is_symlink());
        assert!(!worktree.join(".context/kept-at-archive-2").exists());
    }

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

    #[test]
    fn a_kept_file_never_overwrites_an_earlier_set_aside_or_fails_under_a_file() {
        let temp = tempfile::tempdir().unwrap();
        let (kept, worktree) = (temp.path().join("kept"), temp.path().join("worktree"));
        let outside = temp.path().join("outside");
        for dir in [
            &kept.join("config"),
            &kept.join("linked"),
            &worktree,
            &outside,
        ] {
            fs::create_dir_all(dir).unwrap();
        }
        // An earlier restore set `local.env` aside; the branch holds it again.
        fs::write(kept.join("local.env"), "SECOND=2").unwrap();
        fs::write(worktree.join("local.env"), "placeholder").unwrap();
        fs::create_dir_all(worktree.join(".context/kept-at-archive")).unwrap();
        fs::write(
            worktree.join(".context/kept-at-archive/local.env"),
            "FIRST=1",
        )
        .unwrap();
        // The branch made `config` a file and `linked` a link to a folder.
        fs::write(kept.join("config/local.env"), "C=1").unwrap();
        fs::write(worktree.join("config"), "now a file").unwrap();
        fs::write(kept.join("linked/x.env"), "L=1").unwrap();
        std::os::unix::fs::symlink(&outside, worktree.join("linked")).unwrap();
        // `alias` links to a folder holding the kept bytes: not kept there.
        fs::create_dir_all(kept.join("alias")).unwrap();
        fs::write(kept.join("alias/y.env"), "Y=1").unwrap();
        fs::write(outside.join("y.env"), "Y=1").unwrap();
        std::os::unix::fs::symlink(&outside, worktree.join("alias")).unwrap();
        // Same length, a different last byte past the first piece.
        let big = vec![b'a'; 64 * 1024 + 1];
        let mut other = big.clone();
        other[64 * 1024] = b'b';
        fs::write(kept.join("big.bin"), &big).unwrap();
        fs::write(worktree.join("big.bin"), &other).unwrap();
        let names = [
            "local.env",
            "config/local.env",
            "linked/x.env",
            "alias/y.env",
            "big.bin",
        ]
        .map(PathBuf::from);

        assert!(copy_back_all(&kept, &worktree, &names));

        let read = |path: &str| fs::read(worktree.join(path)).unwrap();
        assert_eq!(read(".context/kept-at-archive/local.env"), b"FIRST=1");
        assert_eq!(read(".context/kept-at-archive-2/local.env"), b"SECOND=2");
        assert_eq!(read(".context/kept-at-archive/config/local.env"), b"C=1");
        assert_eq!(read(".context/kept-at-archive/linked/x.env"), b"L=1");
        assert!(
            !outside.join("x.env").exists(),
            "nothing went through the link"
        );
        assert_eq!(read(".context/kept-at-archive/alias/y.env"), b"Y=1");
        assert_eq!(read(".context/kept-at-archive/big.bin"), big);
    }

    #[test]
    fn a_link_that_differs_by_a_trailing_slash_is_set_aside() {
        let temp = tempfile::tempdir().unwrap();
        let (kept, worktree) = (temp.path().join("kept"), temp.path().join("worktree"));
        for dir in [&kept, &worktree] {
            fs::create_dir_all(dir).unwrap();
        }
        std::os::unix::fs::symlink("config/", kept.join("linked")).unwrap();
        std::os::unix::fs::symlink("config", worktree.join("linked")).unwrap();

        assert!(copy_back_all(&kept, &worktree, &[PathBuf::from("linked")]));

        let aside = fs::read_link(worktree.join(".context/kept-at-archive/linked")).unwrap();
        assert_eq!(aside.as_os_str(), "config/");
    }

    #[test]
    fn a_half_copied_file_a_crash_leaves_is_ignored_by_git() {
        let temp = tempfile::tempdir().unwrap();
        let (kept, worktree) = (temp.path().join("kept"), temp.path().join("worktree"));
        for dir in [&kept, &worktree] {
            fs::create_dir_all(dir).unwrap();
        }
        git(&worktree, &["init", "--quiet"]);
        fs::write(kept.join(".env"), "SECRET=1").unwrap();
        let names = [PathBuf::from(".env")];

        assert!(super::copy_all(&kept, &worktree, &names));
        assert!(copy_back_all(&kept, &worktree, &names));

        fs::create_dir_all(worktree.join("sub")).unwrap();
        fs::write(worktree.join("sub/.replacing.0123"), "SECRET=1").unwrap();
        git(
            &worktree,
            &["check-ignore", "--quiet", "sub/.replacing.0123"],
        );
        let exclude = fs::read_to_string(worktree.join(".git/info/exclude")).unwrap();
        assert_eq!(exclude.matches(".replacing.").count(), 1);
    }

    #[test]
    fn an_exclude_that_is_not_utf_8_gains_the_line_once_on_its_own_line() {
        let temp = tempfile::tempdir().unwrap();
        git(temp.path(), &["init", "--quiet"]);
        let exclude = temp.path().join(".git/info/exclude");
        fs::write(&exclude, b"caf\xe9").unwrap();

        super::ignore_staged(temp.path());
        super::ignore_staged(temp.path());

        assert_eq!(fs::read(&exclude).unwrap(), b"caf\xe9\n.replacing.*\n");
    }

    #[test]
    fn a_retry_still_flushes_the_folder_of_a_file_already_there() {
        use std::os::unix::fs::PermissionsExt as _;
        let temp = tempfile::tempdir().unwrap();
        let (kept, worktree) = (temp.path().join("kept"), temp.path().join("worktree"));
        for dir in [&kept, &worktree] {
            fs::create_dir_all(dir.join("config")).unwrap();
            fs::write(dir.join("config/local.env"), "A=1").unwrap();
        }
        let folder = worktree.join("config");
        let mode = |mode| fs::set_permissions(&folder, fs::Permissions::from_mode(mode)).unwrap();
        mode(0o300);

        let flushed = copy_back_all(&kept, &worktree, &[PathBuf::from("config/local.env")]);
        mode(0o700);

        assert!(!flushed, "a folder that can't be opened can't be flushed");
    }
}
