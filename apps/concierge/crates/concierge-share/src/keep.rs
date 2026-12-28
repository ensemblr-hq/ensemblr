//! Turning what has no lasting file of its own, such as a picture from Photos,
//! into a file the app can attach.
//!
//! macOS deletes the file it gives an extension for such an item as soon as
//! the extension has seen it, an app may export one to a folder it clears
//! itself, and macOS closes much of the user's Library to the daemon, which
//! reads Attachments ([`is_passing`]). So the copy goes where the app keeps
//! pasted pictures (ADR 0035), in the user's cache folder, which the
//! extension's entitlements open to it. The app clears that folder of files
//! older than a day that no draft holds, by the time they were written.

use std::ffi::OsStr;
use std::fs::{self, DirBuilder, File, OpenOptions};
use std::io::{self, Read};
use std::os::unix::fs::{DirBuilderExt as _, OpenOptionsExt as _};
use std::path::{Path, PathBuf};

/// The folder under the user's cache folder that the app keeps pasted
/// pictures in, `clipboard::pictures` there. The extension's entitlements,
/// `packaging/macos/share/share.entitlements`, name it too.
pub const KEPT_IN: &str = "concierge/pasted";

/// How many files of one name the folder holds at once.
const MAX_SAME_NAME: u32 = 1000;

/// Where every app may put files that are soon gone.
const TEMPORARY: [&str; 6] = [
    "/private/var/folders",
    "/var/folders",
    "/private/var/tmp",
    "/var/tmp",
    "/private/tmp",
    "/tmp",
];

/// The folders in the user's Library that hold their own documents: iCloud
/// Drive, and what other cloud drives keep on the Mac.
const CLOUD_DRIVES: [&str; 2] = ["Mobile Documents", "CloudStorage"];

/// Whether `file` may be gone, or closed to the daemon, by the time the
/// user's message goes: it is in a temporary folder, inside a Photos library,
/// or in the Library under `home`, where apps keep what is theirs, other than
/// on a cloud drive.
#[must_use]
pub fn is_passing(file: &Path, home: &Path) -> bool {
    let in_photos = || {
        file.ancestors()
            .skip(1)
            .any(|folder| folder.extension() == Some(OsStr::new("photoslibrary")))
    };
    let of_an_app = || {
        file.strip_prefix(home.join("Library"))
            .is_ok_and(|file| !CLOUD_DRIVES.iter().any(|drive| file.starts_with(drive)))
    };
    TEMPORARY.iter().any(|folder| file.starts_with(folder)) || of_an_app() || in_photos()
}

/// Copies the file at `file` into `directory` under its own name, or that name
/// with a number when it is taken, and returns the copy's path.
///
/// # Errors
///
/// What reading the file, making the folder or writing the copy failed with.
pub fn copy(file: &Path, directory: &Path) -> io::Result<PathBuf> {
    let name = file
        .file_name()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "the file has no name"))?;
    write(File::open(file)?, name, directory)
}

/// Writes what `contents` reads into `directory` as a new file named `name`,
/// readable by the user alone, and returns its path. The name gets a number
/// when it is taken. A file that couldn't be written whole is removed.
///
/// # Errors
///
/// What making the folder, reading `contents` or writing the file failed with.
pub fn write(mut contents: impl Read, name: &OsStr, directory: &Path) -> io::Result<PathBuf> {
    DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(directory)?;
    for count in 1..=MAX_SAME_NAME {
        let path = directory.join(numbered(name, count));
        let mut kept = match OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&path)
        {
            Ok(kept) => kept,
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        };
        return match io::copy(&mut contents, &mut kept) {
            Ok(_) => Ok(path),
            Err(error) => {
                fs::remove_file(&path)?;
                Err(error)
            }
        };
    }
    Err(io::Error::new(
        io::ErrorKind::AlreadyExists,
        "too many files of this name were shared",
    ))
}

/// `name` for the `count`th file called that: itself for the first, then
/// `name-2.ext`.
fn numbered(name: &OsStr, count: u32) -> PathBuf {
    let name = Path::new(name);
    if count == 1 {
        return name.to_path_buf();
    }
    let mut numbered = name.file_stem().unwrap_or_default().to_owned();
    numbered.push(format!("-{count}"));
    if let Some(extension) = name.extension() {
        numbered.push(".");
        numbered.push(extension);
    }
    PathBuf::from(numbered)
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::PermissionsExt as _;
    use std::time::{Duration, SystemTime};

    use super::*;

    #[test]
    fn a_copy_outlives_the_file_it_came_from_and_is_the_users_alone() {
        let folder = tempfile::tempdir().unwrap();
        let shared = folder.path().join("IMG 1.heic");
        fs::write(&shared, b"picture").unwrap();
        let kept_in = folder.path().join("concierge/pasted");

        let kept = copy(&shared, &kept_in).unwrap();
        fs::remove_file(&shared).unwrap();

        assert_eq!(kept, kept_in.join("IMG 1.heic"));
        assert_eq!(fs::read(&kept).unwrap(), b"picture");
        let mode = fs::metadata(&kept).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
    }

    #[test]
    fn a_copy_of_an_old_picture_is_as_new_as_the_share() {
        let folder = tempfile::tempdir().unwrap();
        let shared = folder.path().join("old.jpeg");
        fs::write(&shared, b"picture").unwrap();
        let year = Duration::from_hours(24 * 365);
        let taken = SystemTime::now() - year;
        File::options()
            .write(true)
            .open(&shared)
            .unwrap()
            .set_modified(taken)
            .unwrap();

        let kept = copy(&shared, &folder.path().join("pasted")).unwrap();

        let written = fs::metadata(kept).unwrap().modified().unwrap();
        assert!(written > taken + year / 2);
    }

    #[test]
    fn only_a_file_that_may_go_away_needs_a_copy() {
        let home = Path::new("/Users/me");
        for passing in [
            "/private/var/folders/w1/x/T/TemporaryItems/IMG_1.jpeg",
            "/tmp/shot.png",
            "/private/var/tmp/export.pdf",
            "/Users/me/Library/Containers/com.apple.Photos/Data/tmp/IMG_1.heic",
            "/Users/me/Library/Group Containers/group.chat/IMG_1.jpeg",
            "/Users/me/Library/Caches/app/preview.pdf",
            "/Users/me/Library/Messages/Attachments/0a/IMG_1.heic",
            "/Users/me/Pictures/Photos Library.photoslibrary/originals/1/1.heic",
        ] {
            assert!(is_passing(Path::new(passing), home), "{passing}");
        }
        for lasting in [
            "/Users/me/Documents/tmp/notes.md",
            "/Users/me/Library/Mobile Documents/com~apple~CloudDocs/a.pdf",
            "/Users/me/Pictures/Photos Library.photoslibrary",
            "/Volumes/tmp/a.txt",
            "/Users/me/Library/CloudStorage/Dropbox/a.txt",
            "/Users/me/Library2/a.txt",
        ] {
            assert!(!is_passing(Path::new(lasting), home), "{lasting}");
        }
    }

    #[test]
    fn files_of_one_name_dont_replace_each_other() {
        let folder = tempfile::tempdir().unwrap();
        let mut paths = Vec::new();
        for contents in ["first", "second", "third"] {
            paths.push(write(contents.as_bytes(), "image.png".as_ref(), folder.path()).unwrap());
        }

        assert_eq!(
            paths,
            ["image.png", "image-2.png", "image-3.png"].map(|name| folder.path().join(name))
        );
        assert_eq!(fs::read(&paths[0]).unwrap(), b"first");
        assert_eq!(fs::read(&paths[2]).unwrap(), b"third");
    }

    #[test]
    fn a_folder_cant_be_kept_and_leaves_nothing_behind() {
        let folder = tempfile::tempdir().unwrap();
        let shared = folder.path().join("Notes.pages");
        fs::create_dir(&shared).unwrap();
        let kept_in = folder.path().join("pasted");

        assert!(copy(&shared, &kept_in).is_err());
        assert_eq!(fs::read_dir(&kept_in).unwrap().count(), 0);
    }
}
