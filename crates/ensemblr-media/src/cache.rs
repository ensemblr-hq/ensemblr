//! A chat's cache of what its answers link to: one file per address,
//! named by a hash of it, in a private directory.

use std::fmt::Write as _;
use std::io;
use std::os::unix::fs::DirBuilderExt as _;
use std::path::{Path, PathBuf};

use sha2::{Digest as _, Sha256};

/// The extensions a cached picture may have, by its content type.
const EXTENSIONS: [(&str, &str); 10] = [
    ("image/png", "png"),
    ("image/jpeg", "jpg"),
    ("image/gif", "gif"),
    ("image/webp", "webp"),
    ("image/svg+xml", "svg"),
    ("image/bmp", "bmp"),
    ("image/x-icon", "ico"),
    ("image/vnd.microsoft.icon", "ico"),
    ("image/tiff", "tiff"),
    ("image/avif", "avif"),
];

/// The extension of an image type not in [`EXTENSIONS`].
const OTHER: &str = "image";

/// The name every file cached for `url` starts with.
#[must_use]
pub fn key(url: &str) -> String {
    let digest = Sha256::digest(url.as_bytes());
    let mut key = String::with_capacity(32);
    for byte in digest.iter().take(16) {
        let _ = write!(key, "{byte:02x}");
    }
    key
}

/// The extension a picture of `content_type` is cached with.
#[must_use]
pub fn extension(content_type: &str) -> &'static str {
    let essence = content_type
        .split(';')
        .next()
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    EXTENSIONS
        .iter()
        .find(|(known, _)| *known == essence)
        .map_or(OTHER, |(_, extension)| extension)
}

/// The picture cached for `url` in `directory`, if there is one.
#[must_use]
pub fn picture(directory: &Path, url: &str) -> Option<PathBuf> {
    let key = key(url);
    EXTENSIONS
        .iter()
        .map(|(_, extension)| *extension)
        .chain([OTHER])
        .map(|extension| directory.join(format!("{key}.{extension}")))
        .find(|path| path.is_file())
}

/// Writes `bytes` under `key` with `extension` in `directory`, made private
/// if it isn't there, and returns the file. A reader never sees half a
/// file: it is written beside its place, then moved there.
///
/// # Errors
///
/// The directory or the file couldn't be written.
pub fn store(directory: &Path, key: &str, extension: &str, bytes: &[u8]) -> io::Result<PathBuf> {
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(directory)?;
    let file = directory.join(format!("{key}.{extension}"));
    let partial = directory.join(format!("{key}.{extension}.partial"));
    std::fs::write(&partial, bytes)?;
    std::fs::rename(&partial, &file)?;
    Ok(file)
}

#[cfg(test)]
mod tests {
    use super::{extension, picture, store};

    #[test]
    fn a_stored_picture_is_found_by_its_address_in_a_private_directory() {
        use std::os::unix::fs::PermissionsExt as _;
        let temp = tempfile::tempdir().expect("a directory");
        let directory = temp.path().join("cache");
        let url = "https://example.com/a.png";
        assert_eq!(picture(&directory, url), None);
        let kept = store(
            &directory,
            &super::key(url),
            extension("image/png; q=1"),
            b"x",
        )
        .expect("stored");
        assert_eq!(picture(&directory, url), Some(kept));
        let mode = std::fs::metadata(&directory)
            .expect("there")
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o700);
        assert_eq!(extension("text/html"), "image");
    }
}
