//! Moving a file or folder to the user's trash instead of unlinking it
//! (ADR 0051): the XDG trash on Linux, the Trash on macOS.
//!
//! Only renames: a symlink goes to the trash as the link, never as what it
//! points to, and a folder goes whole. On Linux a path on the home trash's
//! file system goes to the home trash with a `.trashinfo` file a file
//! manager can restore it from; one on another file system goes to that
//! file system's `$topdir/.Trash/$uid` or `$topdir/.Trash-$uid`, as the
//! [Trash specification] says.
//!
//! On macOS the home trash is Finder's, `~/.Trash`, and a path on another
//! volume isn't moved.
//!
//! [Trash specification]: https://specifications.freedesktop.org/trash-spec/latest/

use std::fs::{self, OpenOptions};
use std::io::{self, Write as _};
use std::os::unix::fs::{MetadataExt as _, OpenOptionsExt as _};
use std::path::{Path, PathBuf};

use ensemblr_host::files::private_directory;

/// How many names the trash tries for one file before it gives up.
const MAX_NAMES: u32 = 10_000;

/// Moves `path` to the trash whose home trash is `home_trash`, and returns
/// where it went.
///
/// # Errors
///
/// When `path` isn't there, has no file name, or can't be moved; nothing
/// is left half done.
pub(crate) fn move_to_trash(path: &Path, home_trash: &Path) -> io::Result<PathBuf> {
    let metadata = fs::symlink_metadata(path)?;
    let name = path
        .file_name()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "it has no file name"))?;
    let trash = platform::trash_for(path, &metadata, home_trash)?;
    trash.prepare()?;
    let reserved = trash.reserve(name, &platform::origin(path, &trash))?;
    match fs::rename(path, &reserved.file) {
        Ok(()) => Ok(reserved.file),
        Err(error) => {
            reserved.release();
            Err(error)
        }
    }
}

/// Fails unless each of `folders` that is there is a folder, not a link, that
/// belongs to the user. A Task or another user who made a trash folder, or
/// made it a link, would decide where what is trashed goes.
///
/// # Errors
///
/// [`io::Error`] naming the first folder that isn't the user's.
fn refuse_foreign<'a>(folders: impl IntoIterator<Item = &'a Path>) -> io::Result<()> {
    let uid = rustix::process::getuid().as_raw();
    for folder in folders {
        if let Ok(metadata) = fs::symlink_metadata(folder)
            && (!metadata.is_dir() || metadata.uid() != uid)
        {
            return Err(io::Error::other(format!(
                "the trash at {} isn't yours",
                folder.display()
            )));
        }
    }
    Ok(())
}

/// One trash folder: its files and, where the platform keeps them, the
/// records of where each came from.
#[derive(Debug)]
struct Trash {
    files: PathBuf,
    info: Option<PathBuf>,
    /// The folder a record's path is relative to, or `None` for an absolute
    /// one.
    #[cfg(target_os = "linux")]
    top: Option<PathBuf>,
}

/// A name taken in the trash: where the file goes and its record.
struct Reserved {
    file: PathBuf,
    record: Option<PathBuf>,
}

impl Reserved {
    /// Gives the name back after the move failed.
    fn release(self) {
        if let Some(record) = self.record {
            let _gone = fs::remove_file(record);
        }
    }
}

impl Trash {
    /// Makes the trash's folders if they aren't there, private to the user.
    fn prepare(&self) -> io::Result<()> {
        private_directory(&self.files)?;
        if let Some(info) = &self.info {
            private_directory(info)?;
        }
        Ok(())
    }

    /// Takes the first free name for `name`, writing its record first so
    /// two moves never take the same one.
    fn reserve(&self, name: &std::ffi::OsStr, origin: &str) -> io::Result<Reserved> {
        for attempt in 1..=MAX_NAMES {
            let candidate = numbered(name, attempt);
            let file = self.files.join(&candidate);
            if fs::symlink_metadata(&file).is_ok() {
                continue;
            }
            let Some(info) = &self.info else {
                return Ok(Reserved { file, record: None });
            };
            let mut record_name = candidate.clone();
            record_name.push(".trashinfo");
            let record = info.join(record_name);
            match OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(&record)
            {
                Ok(mut opened) => {
                    let written = opened.write_all(trash_info(origin).as_bytes());
                    if let Err(error) = written {
                        let _gone = fs::remove_file(&record);
                        return Err(error);
                    }
                    return Ok(Reserved {
                        file,
                        record: Some(record),
                    });
                }
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                Err(error) => return Err(error),
            }
        }
        Err(io::Error::other("the trash has no free name for it"))
    }
}

/// `name` for the `attempt`th try: itself, then `name.2`, `name.3`…
fn numbered(name: &std::ffi::OsStr, attempt: u32) -> std::ffi::OsString {
    let mut numbered = name.to_owned();
    if attempt > 1 {
        numbered.push(format!(".{attempt}"));
    }
    numbered
}

/// The record of a file that came from `origin`, deleted now.
fn trash_info(origin: &str) -> String {
    let deleted = chrono::Local::now().format("%Y-%m-%dT%H:%M:%S");
    format!("[Trash Info]\nPath={origin}\nDeletionDate={deleted}\n")
}

#[cfg(target_os = "linux")]
mod platform {
    use std::fs;
    use std::io;
    use std::os::unix::fs::{MetadataExt as _, PermissionsExt as _};
    use std::path::{Component, Path, PathBuf};

    use ensemblr_update::preflight::device_of_nearest;

    use super::Trash;

    /// The sticky bit a shared `$topdir/.Trash` must have.
    const STICKY: u32 = 0o1000;

    /// The trash for `path`, whose metadata is `metadata`: the home trash
    /// when they share a file system, else its own file system's. Returns it.
    ///
    /// A Task with Home access could have made the home one a link, and
    /// another user the other on a shared file system: then it isn't ours to
    /// write.
    ///
    /// # Errors
    ///
    /// When `path` has no folder, or the trash found isn't the user's.
    pub(super) fn trash_for(
        path: &Path,
        metadata: &fs::Metadata,
        home_trash: &Path,
    ) -> io::Result<Trash> {
        let device = metadata.dev();
        let trash = if device_of_nearest(home_trash) == Some(device) {
            Trash {
                files: home_trash.join("files"),
                info: Some(home_trash.join("info")),
                top: None,
            }
        } else {
            let parent = path
                .parent()
                .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "it has no folder"))?;
            let top = top_directory(parent, device);
            top_trash(&top, rustix::process::getuid().as_raw())
        };
        super::refuse_foreign(trash.files.ancestors().take(2).chain(trash.info.as_deref()))?;
        Ok(trash)
    }

    /// The highest folder above `directory` still on `device`: its file
    /// system's mount point.
    fn top_directory(directory: &Path, device: u64) -> PathBuf {
        let mut top = directory.to_owned();
        for ancestor in directory.ancestors().skip(1) {
            match fs::symlink_metadata(ancestor) {
                Ok(metadata) if metadata.dev() == device => ancestor.clone_into(&mut top),
                _ => break,
            }
        }
        top
    }

    /// The trash on the file system mounted at `top` for user `uid`: the
    /// shared `.Trash/<uid>` when the administrator made `.Trash` a sticky
    /// folder that isn't a link, else `.Trash-<uid>`.
    pub(super) fn top_trash(top: &Path, uid: u32) -> Trash {
        let shared = top.join(".Trash");
        let usable = fs::symlink_metadata(&shared)
            .is_ok_and(|metadata| metadata.is_dir() && metadata.permissions().mode() & STICKY != 0);
        let trash = if usable {
            shared.join(uid.to_string())
        } else {
            top.join(format!(".Trash-{uid}"))
        };
        Trash {
            files: trash.join("files"),
            info: Some(trash.join("info")),
            top: Some(top.to_owned()),
        }
    }

    /// Where `path` came from, as its record in `trash` says it: relative
    /// to the file system's top in a top trash, absolute in the home one.
    pub(super) fn origin(path: &Path, trash: &Trash) -> String {
        let relative = trash.top.as_deref().and_then(|top| relative_to(path, top));
        encode(relative.as_deref().unwrap_or(path))
    }

    /// `path` as a record's `Path=` value: percent-encoded, every byte but
    /// letters, digits, `/`, `-`, `_`, `.` and `~`.
    pub(super) fn encode(path: &Path) -> String {
        use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, percent_encode};
        use std::os::unix::ffi::OsStrExt as _;

        const KEPT: &AsciiSet = &NON_ALPHANUMERIC
            .remove(b'/')
            .remove(b'-')
            .remove(b'_')
            .remove(b'.')
            .remove(b'~');
        percent_encode(path.as_os_str().as_bytes(), KEPT).to_string()
    }

    /// `path` without its first `top`, when it is under `top`.
    fn relative_to(path: &Path, top: &Path) -> Option<PathBuf> {
        let relative = path.strip_prefix(top).ok()?;
        relative
            .components()
            .all(|component| matches!(component, Component::Normal(_)))
            .then(|| relative.to_owned())
    }
}

#[cfg(target_os = "macos")]
mod platform {
    use std::fs;
    use std::io;
    use std::os::unix::fs::MetadataExt as _;
    use std::path::Path;

    use super::Trash;

    /// The user's Trash, `home_trash`: `~/.Trash`, where Finder keeps no
    /// record of where a file came from. A file on another volume isn't
    /// moved: the volume's own Trash needs Finder.
    pub(super) fn trash_for(
        path: &Path,
        metadata: &fs::Metadata,
        home_trash: &Path,
    ) -> io::Result<Trash> {
        let same = home_trash
            .ancestors()
            .find_map(|ancestor| fs::metadata(ancestor).ok())
            .is_some_and(|trash| trash.dev() == metadata.dev());
        if !same {
            return Err(io::Error::other(format!(
                "{} is on another volume; move it to the Trash in Finder",
                path.display()
            )));
        }
        super::refuse_foreign([home_trash])?;
        Ok(Trash {
            files: home_trash.to_owned(),
            info: None,
        })
    }

    /// Finder records nothing.
    pub(super) fn origin(_path: &Path, _trash: &Trash) -> String {
        String::new()
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::symlink;
    use std::path::Path;

    use super::{move_to_trash, numbered};

    /// Where `trash` keeps the files moved to it.
    fn files(trash: &Path) -> std::path::PathBuf {
        if cfg!(target_os = "macos") {
            trash.to_owned()
        } else {
            trash.join("files")
        }
    }

    #[cfg(target_os = "linux")]
    fn trashed_record(trash: &Path, name: &str) -> String {
        fs::read_to_string(trash.join("info").join(format!("{name}.trashinfo"))).unwrap()
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_file_goes_to_the_home_trash_with_a_record_of_where_it_was() {
        use std::os::unix::fs::PermissionsExt as _;

        let home = tempfile::tempdir().unwrap();
        let trash = home.path().join(".local/share/Trash");
        let file = home.path().join("notes 2026.md");
        fs::write(&file, "draft").unwrap();

        let moved = move_to_trash(&file, &trash).unwrap();

        assert!(!file.exists());
        assert_eq!(moved, trash.join("files/notes 2026.md"));
        assert_eq!(fs::read_to_string(&moved).unwrap(), "draft");
        let record = trashed_record(&trash, "notes 2026.md");
        assert!(record.starts_with("[Trash Info]\nPath=/"), "{record}");
        assert!(record.contains("notes%202026.md\n"), "{record}");
        assert!(record.contains("\nDeletionDate=20"), "{record}");
        let mode = fs::metadata(trash.join("files"))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o700);
    }

    #[test]
    fn a_second_file_of_the_same_name_gets_the_next_number() {
        let home = tempfile::tempdir().unwrap();
        let trash = home.path().join("Trash");
        for text in ["one", "two"] {
            let file = home.path().join("out.txt");
            fs::write(&file, text).unwrap();
            move_to_trash(&file, &trash).unwrap();
        }

        assert_eq!(
            fs::read_to_string(files(&trash).join("out.txt")).unwrap(),
            "one"
        );
        assert_eq!(
            fs::read_to_string(files(&trash).join("out.txt.2")).unwrap(),
            "two"
        );
        assert_eq!(
            trash.join("info/out.txt.2.trashinfo").exists(),
            cfg!(target_os = "linux")
        );
    }

    #[test]
    fn a_name_is_numbered_from_the_second_try() {
        assert_eq!(numbered("a.md".as_ref(), 1), "a.md");
        assert_eq!(numbered("a.md".as_ref(), 3), "a.md.3");
    }

    #[test]
    fn a_folder_goes_whole() {
        let home = tempfile::tempdir().unwrap();
        let trash = home.path().join("Trash");
        let folder = home.path().join("scratch");
        fs::create_dir_all(folder.join("attachments")).unwrap();
        fs::write(folder.join("attachments/a.png"), [1_u8; 3]).unwrap();

        move_to_trash(&folder, &trash).unwrap();

        assert!(!folder.exists());
        assert!(files(&trash).join("scratch/attachments/a.png").exists());
    }

    #[test]
    fn a_symlink_goes_as_the_link_and_what_it_points_to_stays() {
        let home = tempfile::tempdir().unwrap();
        let trash = home.path().join("Trash");
        let target = home.path().join("precious.txt");
        fs::write(&target, "keep me").unwrap();
        let link = home.path().join("link.txt");
        symlink(&target, &link).unwrap();

        let moved = move_to_trash(&link, &trash).unwrap();

        assert_eq!(fs::read_to_string(&target).unwrap(), "keep me");
        assert!(
            fs::symlink_metadata(&moved)
                .unwrap()
                .file_type()
                .is_symlink()
        );
    }

    #[test]
    fn a_home_trash_folder_that_is_a_link_takes_nothing() {
        let home = tempfile::tempdir().unwrap();
        let elsewhere = tempfile::tempdir().unwrap();
        let whole = home.path().join("Linked");
        let inner = home.path().join("Inner");
        symlink(elsewhere.path(), &whole).unwrap();
        if files(&inner) != inner {
            fs::create_dir(&inner).unwrap();
        }
        symlink(elsewhere.path(), files(&inner)).unwrap();
        let file = home.path().join("out.txt");
        fs::write(&file, "draft").unwrap();

        for trash in [whole, inner] {
            assert!(move_to_trash(&file, &trash).is_err(), "{}", trash.display());
        }

        assert!(file.exists());
        assert_eq!(fs::read_dir(elsewhere.path()).unwrap().count(), 0);
    }

    #[test]
    fn what_is_not_there_is_an_error_and_takes_no_name() {
        let home = tempfile::tempdir().unwrap();
        let trash = home.path().join("Trash");

        let error = move_to_trash(&home.path().join("gone"), &trash).unwrap_err();

        assert_eq!(error.kind(), std::io::ErrorKind::NotFound);
        assert!(!trash.join("info/gone.trashinfo").exists());
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_record_path_keeps_slashes_and_encodes_the_rest() {
        use super::platform::encode;

        assert_eq!(
            encode(Path::new("/home/ada/My Notes/ü%.md")),
            "/home/ada/My%20Notes/%C3%BC%25.md"
        );
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn another_file_system_uses_a_sticky_shared_trash_or_its_own() {
        use std::os::unix::fs::PermissionsExt as _;

        use super::platform::top_trash;

        let top = tempfile::tempdir().unwrap();
        let own = top_trash(top.path(), 1000);
        assert_eq!(own.files, top.path().join(".Trash-1000/files"));

        let shared = top.path().join(".Trash");
        fs::create_dir(&shared).unwrap();
        assert_eq!(top_trash(top.path(), 1000).files, own.files);
        fs::set_permissions(&shared, fs::Permissions::from_mode(0o1777)).unwrap();
        let trash = top_trash(top.path(), 1000);
        assert_eq!(trash.files, shared.join("1000/files"));
        assert_eq!(trash.top.as_deref(), Some(top.path()));
    }
}
