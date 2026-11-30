//! Linux installation detection and identity for the running AppImage.

use std::fs::{self, Metadata};
use std::io;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

/// Whether `appdir` names an AppImage runtime extraction directory.
pub(super) fn is_extracted_appimage(appdir: Option<&Path>) -> bool {
    appdir
        .and_then(Path::file_name)
        .is_some_and(|name| name.as_encoded_bytes().starts_with(b"appimage_extracted_"))
}

/// The original outer file of a FUSE AppImage, and its identity at discovery.
#[derive(Debug)]
pub(super) struct AppImageOrigin {
    source: PathBuf,
    pub(super) install: PathBuf,
    stamp: Stamp,
}

/// A file identity that detects rename, replacement and an in-place overwrite.
#[derive(Debug, PartialEq, Eq)]
struct Stamp {
    device: u64,
    inode: u64,
    bytes: u64,
    modified: (i64, i64),
}

impl From<Metadata> for Stamp {
    /// Reads the file identity from `metadata`.
    fn from(metadata: Metadata) -> Self {
        Self {
            device: metadata.dev(),
            inode: metadata.ino(),
            bytes: metadata.len(),
            modified: (metadata.mtime(), metadata.mtime_nsec()),
        }
    }
}

impl AppImageOrigin {
    /// Resolves the original `$APPIMAGE` pathname and records the file it names.
    pub(super) fn open(source: PathBuf) -> io::Result<Self> {
        if !source.is_absolute() {
            return Err(changed_image());
        }
        let install = source.canonicalize()?;
        let metadata = fs::metadata(&install)?;
        if !metadata.is_file() {
            return Err(changed_image());
        }
        Ok(Self {
            source,
            install,
            stamp: metadata.into(),
        })
    }

    /// Returns the original launcher path if it still names the installed file.
    pub(super) fn verify(&self) -> io::Result<&Path> {
        let install = self.source.canonicalize()?;
        let metadata = fs::metadata(&install)?;
        if install != self.install || !metadata.is_file() || Stamp::from(metadata) != self.stamp {
            return Err(changed_image());
        }
        Ok(&self.source)
    }
}

/// The updater discovered a different file at the AppImage launcher path.
fn changed_image() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "the original AppImage moved or changed",
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_extracted_appdir_prefix_marks_an_unpacked_appimage() {
        assert!(is_extracted_appimage(Some(Path::new(
            "/tmp/appimage_extracted_37a6"
        ))));
        assert!(!is_extracted_appimage(Some(Path::new(
            "/tmp/.mount_EnsembUG3U"
        ))));
        assert!(!is_extracted_appimage(None));
    }

    #[test]
    fn a_fuse_source_must_still_resolve_to_its_original_file() {
        let scratch = tempfile::tempdir().unwrap();
        let path = scratch.path().join("installed.AppImage");
        std::fs::write(&path, b"original").unwrap();
        let source = AppImageOrigin::open(path.clone()).unwrap();
        assert!(source.verify().is_ok());

        std::fs::rename(&path, scratch.path().join("renamed.AppImage")).unwrap();
        assert!(source.verify().is_err());

        std::fs::write(&path, b"replacement").unwrap();
        assert!(source.verify().is_err());
    }
}
