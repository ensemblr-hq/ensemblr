//! The folder browser's listing (ADR 0193): `Request::ListFolder` →
//! `Folder`. It lists anything the daemon's user can read, the same reach as
//! a terminal on this Environment (ADR 0190), and no more: the daemon runs as
//! that user, so the operating system refuses what the user may not read
//! (`Denied`); the path is made absolute and canonical before it is read, a
//! symbolic link inside a listing is shown as a link and never followed, and
//! a file is never opened.

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use ensemblr_protocol::{
    Failure, FolderEntry, FolderEntryKind, FolderFailure, FolderListing, Response,
};

/// The most entries one listing carries; a folder with more is cut, since
/// the browser has no paging.
const ENTRIES_MAX: usize = 5_000;

/// `Request::ListFolder`: `path` (`None`: the home folder), with its files
/// when `files`, else only its folders and links.
///
/// # Errors
///
/// `InvalidRequest` for a relative path, what reading the folder refused, and
/// `Internal` when the listing couldn't run.
pub(crate) async fn handle(path: Option<PathBuf>, files: bool) -> Result<Response, Failure> {
    let path = match path {
        Some(path) if path.is_absolute() => path,
        Some(_) => {
            return Err(Failure::InvalidRequest {
                field: "path".to_owned(),
            });
        }
        None => std::env::var_os("HOME").map_or_else(|| PathBuf::from("/"), PathBuf::from),
    };
    let listing = tokio::task::spawn_blocking(move || list(&path, files))
        .await
        .map_err(|error| {
            tracing::error!(%error, "listing a folder failed");
            Failure::Internal
        })?
        .map_err(Failure::Folder)?;
    Ok(Response::Folder(listing))
}

/// `path`'s listing, folders first, then by name.
fn list(path: &Path, files: bool) -> Result<FolderListing, FolderFailure> {
    let real = fs::canonicalize(path).map_err(|error| refusal(&error))?;
    if !fs::metadata(&real)
        .map_err(|error| refusal(&error))?
        .is_dir()
    {
        return Err(FolderFailure::NotAFolder);
    }
    let mut entries = Vec::new();
    for entry in fs::read_dir(&real)
        .map_err(|error| refusal(&error))?
        .flatten()
    {
        let name = entry.file_name().to_string_lossy().into_owned();
        // `file_type` doesn't follow links: a link is a link.
        let kind = match entry.file_type() {
            Ok(kind) if kind.is_symlink() => FolderEntryKind::Link,
            Ok(kind) if kind.is_dir() => FolderEntryKind::Folder,
            Ok(_) if files => FolderEntryKind::File,
            _ => continue,
        };
        entries.push(FolderEntry {
            hidden: name.starts_with('.'),
            name,
            kind,
        });
    }
    entries.sort_by(|one, two| {
        let rank = |entry: &FolderEntry| u8::from(entry.kind != FolderEntryKind::Folder);
        (rank(one), one.name.to_lowercase()).cmp(&(rank(two), two.name.to_lowercase()))
    });
    entries.truncate(ENTRIES_MAX);
    Ok(FolderListing {
        parent: real.parent().map(Path::to_path_buf),
        path: real,
        entries,
    })
}

fn refusal(error: &std::io::Error) -> FolderFailure {
    match error.kind() {
        ErrorKind::NotFound => FolderFailure::NotFound,
        ErrorKind::NotADirectory => FolderFailure::NotAFolder,
        _ => FolderFailure::Denied,
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_protocol::{FolderEntryKind, FolderFailure};

    use super::list;

    #[test]
    fn folders_come_first_then_files_by_name_with_links_marked() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::create_dir(root.join("zed")).unwrap();
        std::fs::create_dir(root.join(".git")).unwrap();
        std::fs::write(root.join("a.txt"), "x").unwrap();
        std::os::unix::fs::symlink(root.join("zed"), root.join("link")).unwrap();

        let listing = list(root, true).unwrap();

        let seen: Vec<(&str, FolderEntryKind, bool)> = listing
            .entries
            .iter()
            .map(|entry| (entry.name.as_str(), entry.kind, entry.hidden))
            .collect();
        assert_eq!(
            seen,
            [
                (".git", FolderEntryKind::Folder, true),
                ("zed", FolderEntryKind::Folder, false),
                ("a.txt", FolderEntryKind::File, false),
                ("link", FolderEntryKind::Link, false),
            ]
        );
        assert_eq!(listing.path, std::fs::canonicalize(root).unwrap());
        assert_eq!(
            listing.parent,
            root.canonicalize().unwrap().parent().map(Into::into)
        );
    }

    #[test]
    fn without_files_only_folders_and_links_are_listed() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("sub")).unwrap();
        std::fs::write(dir.path().join("a.txt"), "x").unwrap();

        let listing = list(dir.path(), false).unwrap();

        assert_eq!(listing.entries.len(), 1);
    }

    #[test]
    fn a_path_through_a_link_is_listed_as_its_target_never_as_the_link() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("real");
        std::fs::create_dir(&target).unwrap();
        std::fs::write(target.join("inside"), "x").unwrap();
        std::os::unix::fs::symlink(&target, dir.path().join("via")).unwrap();

        let listing = list(&dir.path().join("via"), true).unwrap();

        assert_eq!(listing.path, std::fs::canonicalize(&target).unwrap());
    }

    #[test]
    fn a_missing_path_and_a_file_are_told_apart() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("f"), "x").unwrap();

        assert_eq!(
            list(&dir.path().join("none"), true).unwrap_err(),
            FolderFailure::NotFound
        );
        assert_eq!(
            list(&dir.path().join("f"), true).unwrap_err(),
            FolderFailure::NotAFolder
        );
    }

    #[test]
    fn a_folder_the_user_may_not_read_is_denied() {
        use std::os::unix::fs::PermissionsExt as _;
        let dir = tempfile::tempdir().unwrap();
        let locked = dir.path().join("locked");
        std::fs::create_dir(&locked).unwrap();
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000)).unwrap();

        let result = list(&locked, true);

        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o700)).unwrap();
        // Running as root reads anything; the check is for a user's daemon.
        if rustix::process::getuid().is_root() {
            return;
        }
        assert_eq!(result.unwrap_err(), FolderFailure::Denied);
    }
}
